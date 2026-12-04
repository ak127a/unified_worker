use crate::consumer::opencode::detect_opencode;
use crate::db::Database;
use chrono::{DateTime, Utc};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{RwLock, broadcast, oneshot};
use uw_shared::*;

pub struct RunningTaskHandle {
    pub _pid: Option<u32>,
    pub abort_tx: Option<oneshot::Sender<()>>,
}

#[derive(Default)]
pub struct RuntimeMetrics {
    pub slack_last_sync: Option<DateTime<Utc>>,
    pub slack_next_sync_at: Option<DateTime<Utc>>,
    pub slack_connected: bool,
    pub slack_last_error: Option<String>,
    pub logseq_last_sync: Option<DateTime<Utc>>,
    pub logseq_connected: bool,
    pub logseq_last_error: Option<String>,
    pub opencode_available: bool,
    pub opencode_version: Option<String>,
}

#[derive(Clone)]
pub struct AppState {
    pub db: Database,
    pub server_url: String,
    pub started_at: DateTime<Utc>,
    pub events_tx: broadcast::Sender<ServerEvent>,
    pub running: Arc<RwLock<HashMap<String, RunningTaskHandle>>>,
    pub metrics: Arc<RwLock<RuntimeMetrics>>,
}

impl AppState {
    pub async fn new(db: Database, server_url: String) -> Self {
        let (events_tx, _) = broadcast::channel(512);
        let (opencode_available, opencode_version) = detect_opencode().await;
        let metrics = RuntimeMetrics {
            opencode_available,
            opencode_version,
            ..Default::default()
        };
        Self {
            db,
            server_url,
            started_at: Utc::now(),
            events_tx,
            running: Arc::new(RwLock::new(HashMap::new())),
            metrics: Arc::new(RwLock::new(metrics)),
        }
    }

    pub fn broadcast(&self, event: ServerEvent) {
        let _ = self.events_tx.send(event);
    }

    pub async fn mark_task_running(
        &self,
        task_id: &str,
        pid: Option<u32>,
        abort_tx: oneshot::Sender<()>,
    ) {
        let mut map = self.running.write().await;
        map.insert(
            task_id.to_string(),
            RunningTaskHandle {
                _pid: pid,
                abort_tx: Some(abort_tx),
            },
        );
    }

    pub async fn mark_task_stopped(&self, task_id: &str) {
        let mut map = self.running.write().await;
        map.remove(task_id);
    }

    pub async fn is_task_running(&self, task_id: &str) -> bool {
        self.running.read().await.contains_key(task_id)
    }

    pub async fn running_count(&self) -> usize {
        self.running.read().await.len()
    }

    pub async fn abort_task(&self, task_id: &str) -> bool {
        let mut map = self.running.write().await;
        if let Some(handle) = map.get_mut(task_id) {
            if let Some(tx) = handle.abort_tx.take() {
                let _ = tx.send(());
                return true;
            }
        }
        false
    }

    pub async fn snapshot_status(&self) -> DaemonStatus {
        let cfg = self.db.get_config().unwrap_or_default();
        let total_tasks = self.db.list_tasks().map(|t| t.len()).unwrap_or(0);
        let active_sessions = self.running_count().await;
        let m = self.metrics.read().await;
        let now = Utc::now();
        let next_in = m
            .slack_next_sync_at
            .map(|t| (t - now).num_seconds().max(0) as u64)
            .unwrap_or(cfg.slack_poll_interval_secs);

        DaemonStatus {
            server_version: env!("CARGO_PKG_VERSION").to_string(),
            uptime_secs: (now - self.started_at).num_seconds().max(0) as u64,
            slack_last_sync: m.slack_last_sync,
            slack_next_sync_in_secs: next_in,
            slack_connected: m.slack_connected,
            slack_last_error: m.slack_last_error.clone(),
            logseq_last_sync: m.logseq_last_sync,
            logseq_connected: m.logseq_connected,
            logseq_last_error: m.logseq_last_error.clone(),
            active_sessions,
            total_tasks,
            opencode_available: m.opencode_available,
            opencode_version: m.opencode_version.clone(),
            onboarding_completed: cfg.onboarding_completed,
        }
    }

    pub async fn broadcast_status(&self) {
        let status = self.snapshot_status().await;
        self.broadcast(ServerEvent::StatusUpdated { status });
    }
}
