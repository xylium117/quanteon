//! Multi-node cluster coordination for distributed simulation execution.
//!
//! Provides node registration, heartbeat health monitoring, capacity/GPU-weighted
//! shard scheduling, pluggable transport, and automatic failover across nodes.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

/// Health state of a cluster worker node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeStatus {
    /// Node is responsive and accepting shards.
    Healthy,
    /// Node experienced a recent dispatch error.
    Degraded,
    /// Node failed heartbeat check or was marked unreachable.
    Offline,
}

/// Metadata and live load state of a registered cluster node.
#[derive(Debug, Clone)]
pub struct ClusterNode {
    /// Unique node identifier.
    pub node_id: String,
    /// Network endpoint (e.g., `http://worker-1:8080`).
    pub endpoint: String,
    /// Logical CPU core count.
    pub cores: usize,
    /// Whether the node has hardware GPU compute enabled.
    pub has_gpu: bool,
    /// Current node health status.
    pub status: NodeStatus,
    /// Number of currently in-flight shards on this node.
    pub active_shards: usize,
    /// Epoch timestamp (ms) of the last observed heartbeat.
    pub last_heartbeat_ms: u64,
}

/// Unit of distributed simulation work routed to a cluster node.
#[derive(Debug, Clone)]
pub struct ClusterShard {
    /// Unique shard ID.
    pub shard_id: String,
    /// Parent job ID.
    pub job_id: String,
    /// Deterministic RNG seed for this shard.
    pub seed: u64,
    /// Number of simulation iterations in this shard.
    pub iterations: usize,
}

/// Output produced by executing a [`ClusterShard`] on a node.
#[derive(Debug, Clone, PartialEq)]
pub struct ClusterShardResult {
    /// Executed shard ID.
    pub shard_id: String,
    /// Node that executed the shard.
    pub node_id: String,
    /// Scalar result payload (e.g., shard partial mean).
    pub value: f64,
}

/// Error returned during cluster scheduling or transport dispatch.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ClusterError {
    /// No healthy node was available to execute the shard.
    #[error("no healthy node available for shard {0}")]
    NoHealthyNode(String),
    /// Transport dispatch failed.
    #[error("transport failure on node {node_id}: {reason}")]
    Transport {
        /// Target node identifier.
        node_id: String,
        /// Failure reason.
        reason: String,
    },
}

/// Transport abstraction for dispatching shards to remote or in-process nodes.
pub trait ClusterTransport: Send + Sync {
    /// Dispatches a shard to `node` and returns its result.
    fn dispatch(
        &self,
        node: &ClusterNode,
        shard: &ClusterShard,
    ) -> Result<ClusterShardResult, ClusterError>;
}

type NodeHandler = Arc<dyn Fn(&ClusterShard) -> f64 + Send + Sync>;

/// Deterministic in-memory transport for local multi-node cluster testing.
#[derive(Default)]
pub struct InMemoryTransport {
    handlers: Mutex<HashMap<String, NodeHandler>>,
    offline: Mutex<HashSet<String>>,
}

impl InMemoryTransport {
    /// Creates an empty in-memory transport.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an execution handler closure for `node_id`.
    pub fn register_handler<F>(&self, node_id: impl Into<String>, handler: F)
    where
        F: Fn(&ClusterShard) -> f64 + Send + Sync + 'static,
    {
        self.handlers
            .lock()
            .unwrap()
            .insert(node_id.into(), Arc::new(handler));
    }

    /// Marks `node_id` offline (`true`) or online (`false`) to test failover.
    pub fn set_offline(&self, node_id: &str, offline: bool) {
        let mut set = self.offline.lock().unwrap();
        if offline {
            set.insert(node_id.to_string());
        } else {
            set.remove(node_id);
        }
    }
}

impl ClusterTransport for InMemoryTransport {
    fn dispatch(
        &self,
        node: &ClusterNode,
        shard: &ClusterShard,
    ) -> Result<ClusterShardResult, ClusterError> {
        if self.offline.lock().unwrap().contains(&node.node_id) {
            return Err(ClusterError::Transport {
                node_id: node.node_id.clone(),
                reason: "node is unreachable".to_string(),
            });
        }
        let handler = self
            .handlers
            .lock()
            .unwrap()
            .get(&node.node_id)
            .cloned()
            .ok_or_else(|| ClusterError::Transport {
                node_id: node.node_id.clone(),
                reason: "missing handler".to_string(),
            })?;
        Ok(ClusterShardResult {
            shard_id: shard.shard_id.clone(),
            node_id: node.node_id.clone(),
            value: handler(shard),
        })
    }
}

/// Multi-node cluster coordinator handling registration, heartbeats,
/// capacity-weighted scheduling, and automatic failover.
pub struct ClusterCoordinator<T: ClusterTransport> {
    nodes: HashMap<String, ClusterNode>,
    transport: T,
    heartbeat_timeout_ms: u64,
    max_retries_per_shard: usize,
}

impl<T: ClusterTransport> ClusterCoordinator<T> {
    /// Creates a new [`ClusterCoordinator`] with the given transport and policy.
    pub fn new(transport: T, heartbeat_timeout_ms: u64, max_retries_per_shard: usize) -> Self {
        Self {
            nodes: HashMap::new(),
            transport,
            heartbeat_timeout_ms,
            max_retries_per_shard,
        }
    }

    /// Registers a healthy worker node at `now_ms`.
    pub fn register_node(
        &mut self,
        node_id: impl Into<String>,
        endpoint: impl Into<String>,
        cores: usize,
        has_gpu: bool,
        now_ms: u64,
    ) {
        let id = node_id.into();
        self.nodes.insert(
            id.clone(),
            ClusterNode {
                node_id: id,
                endpoint: endpoint.into(),
                cores: cores.max(1),
                has_gpu,
                status: NodeStatus::Healthy,
                active_shards: 0,
                last_heartbeat_ms: now_ms,
            },
        );
    }

    /// Records a fresh heartbeat for `node_id`.
    pub fn record_heartbeat(&mut self, node_id: &str, now_ms: u64) {
        if let Some(node) = self.nodes.get_mut(node_id) {
            node.last_heartbeat_ms = now_ms;
            node.status = NodeStatus::Healthy;
        }
    }

    /// Marks nodes whose heartbeat age exceeds `heartbeat_timeout_ms` as [`NodeStatus::Offline`].
    pub fn evict_stale_nodes(&mut self, now_ms: u64) -> Vec<String> {
        let mut stale = Vec::new();
        for node in self.nodes.values_mut() {
            if now_ms.saturating_sub(node.last_heartbeat_ms) > self.heartbeat_timeout_ms {
                node.status = NodeStatus::Offline;
                stale.push(node.node_id.clone());
            }
        }
        stale
    }

    /// Returns a snapshot of all registered nodes.
    pub fn nodes(&self) -> Vec<&ClusterNode> {
        self.nodes.values().collect()
    }

    fn select_node(&self, exclude: &HashSet<String>) -> Option<String> {
        let mut best_id: Option<String> = None;
        let mut best_score = f64::INFINITY;
        for node in self.nodes.values() {
            if node.status == NodeStatus::Offline || exclude.contains(&node.node_id) {
                continue;
            }
            let gpu_bonus = if node.has_gpu { 0.85 } else { 1.0 };
            let score = ((node.active_shards + 1) as f64 / node.cores as f64) * gpu_bonus;
            if score < best_score {
                best_score = score;
                best_id = Some(node.node_id.clone());
            }
        }
        best_id
    }

    /// Executes `shards` across healthy nodes with automatic failover on transport failure.
    pub fn execute_shards(
        &mut self,
        shards: &[ClusterShard],
        now_ms: u64,
    ) -> Result<Vec<ClusterShardResult>, ClusterError> {
        let mut results = Vec::with_capacity(shards.len());
        for shard in shards {
            let mut tried = HashSet::new();
            let mut completed = None;

            for _ in 0..=self.max_retries_per_shard {
                let Some(node_id) = self.select_node(&tried) else {
                    break;
                };
                tried.insert(node_id.clone());
                let snapshot = {
                    let n = self.nodes.get_mut(&node_id).unwrap();
                    n.active_shards += 1;
                    n.clone()
                };
                let dispatch_res = self.transport.dispatch(&snapshot, shard);
                if let Some(n) = self.nodes.get_mut(&node_id) {
                    n.active_shards = n.active_shards.saturating_sub(1);
                    match &dispatch_res {
                        Ok(_) => {
                            n.status = NodeStatus::Healthy;
                            n.last_heartbeat_ms = now_ms;
                        }
                        Err(_) => {
                            n.status = NodeStatus::Degraded;
                        }
                    }
                }
                if let Ok(res) = dispatch_res {
                    completed = Some(res);
                    break;
                }
            }

            results.push(
                completed.ok_or_else(|| ClusterError::NoHealthyNode(shard.shard_id.clone()))?,
            );
        }
        Ok(results)
    }
}
