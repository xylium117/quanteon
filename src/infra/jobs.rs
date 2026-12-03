//! Bounded background job manager for CPU-intensive and async domain workloads.

use chrono::{DateTime, Utc};
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{broadcast, Semaphore};
use tokio_util::sync::CancellationToken;
use utoipa::ToSchema;
use uuid::Uuid;

pub type JobId = String;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct JobInfo {
    pub id: JobId,
    pub kind: String,
    pub status: JobStatus,
    pub progress: f64,
    pub message: Option<String>,
    pub result: Option<serde_json::Value>,
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobEvent {
    pub job_id: JobId,
    pub status: JobStatus,
    pub progress: f64,
    pub message: Option<String>,
    pub timestamp: DateTime<Utc>,
}

/// Bounded job manager with semaphore concurrency limits, timeouts, cancellation,
/// and broadcast progress events for WebSockets/SSE.
#[derive(Clone)]
pub struct JobManager {
    jobs: Arc<DashMap<JobId, JobInfo>>,
    tokens: Arc<DashMap<JobId, CancellationToken>>,
    semaphore: Arc<Semaphore>,
    events: broadcast::Sender<JobEvent>,
    default_timeout: Duration,
    retention_limit: usize,
}

impl JobManager {
    pub fn new(max_concurrent: usize, default_timeout: Duration, retention_limit: usize) -> Self {
        let (events, _) = broadcast::channel(512);
        Self {
            jobs: Arc::new(DashMap::new()),
            tokens: Arc::new(DashMap::new()),
            semaphore: Arc::new(Semaphore::new(max_concurrent.max(1))),
            events,
            default_timeout,
            retention_limit: retention_limit.max(10),
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<JobEvent> {
        self.events.subscribe()
    }

    /// Submit a background job with bounded concurrency, timeout, and cancellation.
    pub fn submit<F, Fut>(&self, kind: impl Into<String>, task_fn: F) -> JobId
    where
        F: FnOnce(JobContext) -> Fut + Send + 'static,
        Fut: Future<Output = Result<serde_json::Value, String>> + Send + 'static,
    {
        let job_id = Uuid::now_v7().to_string();
        let now = Utc::now();
        let kind = kind.into();

        if self.jobs.len() >= self.retention_limit {
            self.evict_oldest_finished();
        }

        let info = JobInfo {
            id: job_id.clone(),
            kind: kind.clone(),
            status: JobStatus::Pending,
            progress: 0.0,
            message: Some("Queued".to_string()),
            result: None,
            error: None,
            created_at: now,
            updated_at: now,
        };
        self.jobs.insert(job_id.clone(), info);

        let token = CancellationToken::new();
        self.tokens.insert(job_id.clone(), token.clone());

        let manager = self.clone();
        let id = job_id.clone();

        tokio::spawn(async move {
            let permit = match manager.semaphore.clone().acquire_owned().await {
                Ok(p) => p,
                Err(_) => return,
            };

            if token.is_cancelled() {
                manager.mark_cancelled(&id);
                return;
            }

            manager.update_progress(&id, JobStatus::Running, 0.05, Some("Started".to_string()));
            let ctx = JobContext {
                job_id: id.clone(),
                token: token.clone(),
                manager: manager.clone(),
            };

            let outcome = tokio::select! {
                _ = token.cancelled() => Err("Cancelled".to_string()),
                res = tokio::time::timeout(manager.default_timeout, task_fn(ctx)) => match res {
                    Ok(inner) => inner,
                    Err(_) => Err("Job timed out".to_string()),
                }
            };

            drop(permit);

            match outcome {
                Ok(val) => {
                    if let Some(mut entry) = manager.jobs.get_mut(&id) {
                        entry.status = JobStatus::Completed;
                        entry.progress = 1.0;
                        entry.message = Some("Completed".to_string());
                        entry.result = Some(val);
                        entry.updated_at = Utc::now();
                    }
                    let _ = manager.events.send(JobEvent {
                        job_id: id.clone(),
                        status: JobStatus::Completed,
                        progress: 1.0,
                        message: Some("Completed".to_string()),
                        timestamp: Utc::now(),
                    });
                }
                Err(err) if token.is_cancelled() || err == "Cancelled" => {
                    manager.mark_cancelled(&id);
                }
                Err(err) => {
                    if let Some(mut entry) = manager.jobs.get_mut(&id) {
                        entry.status = JobStatus::Failed;
                        entry.error = Some(err.clone());
                        entry.message = Some("Failed".to_string());
                        entry.updated_at = Utc::now();
                    }
                    let _ = manager.events.send(JobEvent {
                        job_id: id.clone(),
                        status: JobStatus::Failed,
                        progress: 1.0,
                        message: Some(err),
                        timestamp: Utc::now(),
                    });
                }
            }
            manager.tokens.remove(&id);
        });

        job_id
    }

    pub fn get(&self, job_id: &str) -> Option<JobInfo> {
        self.jobs.get(job_id).map(|j| j.clone())
    }

    pub fn list(
        &self,
        kind: Option<&str>,
        status: Option<JobStatus>,
        limit: usize,
    ) -> Vec<JobInfo> {
        let mut items: Vec<JobInfo> = self
            .jobs
            .iter()
            .filter(|e| kind.map_or(true, |k| e.kind == k))
            .filter(|e| status.map_or(true, |s| e.status == s))
            .map(|e| e.value().clone())
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        items.truncate(limit);
        items
    }

    pub fn cancel(&self, job_id: &str) -> bool {
        if let Some(token) = self.tokens.get(job_id) {
            token.cancel();
            self.mark_cancelled(job_id);
            true
        } else {
            false
        }
    }

    fn mark_cancelled(&self, job_id: &str) {
        if let Some(mut entry) = self.jobs.get_mut(job_id) {
            entry.status = JobStatus::Cancelled;
            entry.message = Some("Cancelled".to_string());
            entry.updated_at = Utc::now();
        }
        let _ = self.events.send(JobEvent {
            job_id: job_id.to_string(),
            status: JobStatus::Cancelled,
            progress: 1.0,
            message: Some("Cancelled".to_string()),
            timestamp: Utc::now(),
        });
    }

    fn update_progress(
        &self,
        job_id: &str,
        status: JobStatus,
        progress: f64,
        message: Option<String>,
    ) {
        let progress = progress.clamp(0.0, 1.0);
        if let Some(mut entry) = self.jobs.get_mut(job_id) {
            entry.status = status;
            entry.progress = progress;
            entry.message = message.clone();
            entry.updated_at = Utc::now();
        }
        let _ = self.events.send(JobEvent {
            job_id: job_id.to_string(),
            status,
            progress,
            message,
            timestamp: Utc::now(),
        });
    }

    fn evict_oldest_finished(&self) {
        let mut finished: Vec<(JobId, DateTime<Utc>)> = self
            .jobs
            .iter()
            .filter(|e| {
                matches!(
                    e.status,
                    JobStatus::Completed | JobStatus::Failed | JobStatus::Cancelled
                )
            })
            .map(|e| (e.id.clone(), e.updated_at))
            .collect();
        finished.sort_by_key(|(_, ts)| *ts);
        let to_remove = (finished.len() / 4).max(1);
        for (id, _) in finished.into_iter().take(to_remove) {
            self.jobs.remove(&id);
        }
    }
}

/// Context passed to background tasks for reporting progress and checking cancellation.
#[derive(Clone)]
pub struct JobContext {
    pub job_id: JobId,
    token: CancellationToken,
    manager: JobManager,
}

impl JobContext {
    pub fn report_progress(&self, progress: f64, message: impl Into<String>) {
        self.manager.update_progress(
            &self.job_id,
            JobStatus::Running,
            progress,
            Some(message.into()),
        );
    }

    pub fn is_cancelled(&self) -> bool {
        self.token.is_cancelled()
    }
}
