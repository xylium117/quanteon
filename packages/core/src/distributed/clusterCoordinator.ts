/**
 * Multi-Node Networked Cluster Coordination for WorkerPool
 *
 * Provides node registration, heartbeats, health eviction, capacity-weighted
 * shard scheduling, automatic failover re-queuing, and pluggable transport
 * (HTTP JSON-RPC + InMemoryClusterTransport for deterministic testing).
 */

export type ClusterNodeStatus = "healthy" | "degraded" | "offline";

export interface ClusterNode {
  nodeId: string;
  endpoint: string;
  cores: number;
  hasWebGpu: boolean;
  status: ClusterNodeStatus;
  activeShards: number;
  lastHeartbeatMs: number;
}

export interface ClusterShard<TPayload = unknown> {
  shardId: string;
  jobId: string;
  seed: number;
  iterations: number;
  payload: TPayload;
}

export interface ClusterShardResult<TResult = unknown> {
  shardId: string;
  nodeId: string;
  elapsedMs: number;
  result: TResult;
}

export interface ClusterTransport<TPayload = unknown, TResult = unknown> {
  dispatch(node: ClusterNode, shard: ClusterShard<TPayload>): Promise<ClusterShardResult<TResult>>;
  ping(node: ClusterNode): Promise<boolean>;
}

/**
 * HTTP JSON-RPC transport for networked multi-node clusters.
 */
export class HttpClusterTransport<TPayload = unknown, TResult = unknown>
  implements ClusterTransport<TPayload, TResult>
{
  private readonly timeoutMs: number;

  constructor(timeoutMs = 30_000) {
    this.timeoutMs = timeoutMs;
  }

  async dispatch(
    node: ClusterNode,
    shard: ClusterShard<TPayload>
  ): Promise<ClusterShardResult<TResult>> {
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), this.timeoutMs);
    const start = performance.now();
    try {
      const res = await fetch(`${node.endpoint.replace(/\/$/, "")}/rpc/shard`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(shard),
        signal: controller.signal,
      });
      if (!res.ok) {
        throw new Error(`Node ${node.nodeId} returned HTTP ${res.status}`);
      }
      const result = (await res.json()) as TResult;
      return {
        shardId: shard.shardId,
        nodeId: node.nodeId,
        elapsedMs: performance.now() - start,
        result,
      };
    } finally {
      clearTimeout(timer);
    }
  }

  async ping(node: ClusterNode): Promise<boolean> {
    try {
      const res = await fetch(`${node.endpoint.replace(/\/$/, "")}/health`);
      return res.ok;
    } catch {
      return false;
    }
  }
}

/**
 * Deterministic in-memory transport for local multi-node simulation & testing.
 */
export class InMemoryClusterTransport<TPayload = unknown, TResult = unknown>
  implements ClusterTransport<TPayload, TResult>
{
  private readonly handlers = new Map<
    string,
    (shard: ClusterShard<TPayload>) => Promise<TResult> | TResult
  >();
  private readonly offlineNodes = new Set<string>();

  registerHandler(
    nodeId: string,
    handler: (shard: ClusterShard<TPayload>) => Promise<TResult> | TResult
  ): void {
    this.handlers.set(nodeId, handler);
  }

  setOffline(nodeId: string, offline: boolean): void {
    if (offline) this.offlineNodes.add(nodeId);
    else this.offlineNodes.delete(nodeId);
  }

  async dispatch(
    node: ClusterNode,
    shard: ClusterShard<TPayload>
  ): Promise<ClusterShardResult<TResult>> {
    if (this.offlineNodes.has(node.nodeId)) {
      throw new Error(`Node ${node.nodeId} is unreachable`);
    }
    const handler = this.handlers.get(node.nodeId);
    if (!handler) {
      throw new Error(`No handler registered for node ${node.nodeId}`);
    }
    const start = performance.now();
    const result = await handler(shard);
    return {
      shardId: shard.shardId,
      nodeId: node.nodeId,
      elapsedMs: performance.now() - start,
      result,
    };
  }

  async ping(node: ClusterNode): Promise<boolean> {
    return !this.offlineNodes.has(node.nodeId) && this.handlers.has(node.nodeId);
  }
}

export interface ClusterCoordinatorConfig {
  heartbeatTimeoutMs?: number;
  maxRetriesPerShard?: number;
}

/**
 * Multi-node cluster coordinator supporting capacity-weighted scheduling,
 * heartbeat health tracking, and automatic shard failover across nodes.
 */
export class ClusterCoordinator<TPayload = unknown, TResult = unknown> {
  private readonly nodes = new Map<string, ClusterNode>();
  private readonly transport: ClusterTransport<TPayload, TResult>;
  private readonly heartbeatTimeoutMs: number;
  private readonly maxRetriesPerShard: number;

  constructor(
    transport: ClusterTransport<TPayload, TResult>,
    config: ClusterCoordinatorConfig = {}
  ) {
    this.transport = transport;
    this.heartbeatTimeoutMs = config.heartbeatTimeoutMs ?? 15_000;
    this.maxRetriesPerShard = config.maxRetriesPerShard ?? 2;
  }

  registerNode(node: Omit<ClusterNode, "status" | "activeShards" | "lastHeartbeatMs">): ClusterNode {
    const full: ClusterNode = {
      ...node,
      status: "healthy",
      activeShards: 0,
      lastHeartbeatMs: Date.now(),
    };
    this.nodes.set(node.nodeId, full);
    return full;
  }

  unregisterNode(nodeId: string): boolean {
    return this.nodes.delete(nodeId);
  }

  recordHeartbeat(nodeId: string, nowMs = Date.now()): void {
    const node = this.nodes.get(nodeId);
    if (node) {
      node.lastHeartbeatMs = nowMs;
      node.status = "healthy";
    }
  }

  evictStaleNodes(nowMs = Date.now()): string[] {
    const stale: string[] = [];
    for (const node of this.nodes.values()) {
      if (nowMs - node.lastHeartbeatMs > this.heartbeatTimeoutMs) {
        node.status = "offline";
        stale.push(node.nodeId);
      }
    }
    return stale;
  }

  listNodes(): ClusterNode[] {
    return Array.from(this.nodes.values());
  }

  private selectNode(exclude: Set<string>): ClusterNode | undefined {
    let best: ClusterNode | undefined;
    let bestScore = Number.POSITIVE_INFINITY;
    for (const node of this.nodes.values()) {
      if (node.status === "offline" || exclude.has(node.nodeId)) continue;
      // Load-per-core score; prefer GPU-enabled nodes slightly when tied
      const gpuBonus = node.hasWebGpu ? 0.85 : 1.0;
      const score = ((node.activeShards + 1) / Math.max(1, node.cores)) * gpuBonus;
      if (score < bestScore) {
        bestScore = score;
        best = node;
      }
    }
    return best;
  }

  /**
   * Executes a batch of shards across healthy cluster nodes with automatic
   * failover to alternate nodes on transport failure.
   */
  async executeShards(
    shards: ClusterShard<TPayload>[]
  ): Promise<ClusterShardResult<TResult>[]> {
    const runOne = async (shard: ClusterShard<TPayload>): Promise<ClusterShardResult<TResult>> => {
      const tried = new Set<string>();
      let lastError: unknown;

      for (let attempt = 0; attempt <= this.maxRetriesPerShard; attempt++) {
        const node = this.selectNode(tried);
        if (!node) {
          throw new Error(
            `No healthy cluster node available for shard ${shard.shardId}` +
              (lastError ? ` (last error: ${String(lastError)})` : "")
          );
        }
        tried.add(node.nodeId);
        node.activeShards++;
        try {
          const res = await this.transport.dispatch(node, shard);
          node.lastHeartbeatMs = Date.now();
          node.status = "healthy";
          return res;
        } catch (err) {
          lastError = err;
          node.status = "degraded";
        } finally {
          node.activeShards = Math.max(0, node.activeShards - 1);
        }
      }
      throw new Error(`Shard ${shard.shardId} failed after retries: ${String(lastError)}`);
    };

    return Promise.all(shards.map(runOne));
  }
}
