mod api;
mod consumer;
mod db;
mod ingestor;
mod state;

use crate::api::{build_router, run_full_sync};
use crate::consumer::opencode::dispatch_task_execution;
use crate::db::{Database, default_db_path};
use crate::ingestor::logseq::poll_logseq_into_db;
use crate::state::AppState;
use anyhow::Result;
use chrono::Utc;
use std::net::SocketAddr;
use std::time::Duration;
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;
use uw_shared::{DEFAULT_SERVER_ADDR, ServerEvent, TaskStatus};

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("unified_worker_server=info,tower_http=warn")),
        )
        .init();

    let bind_addr: SocketAddr = std::env::var("UNIFIED_WORKER_ADDR")
        .unwrap_or_else(|_| DEFAULT_SERVER_ADDR.to_string())
        .parse()?;
    let server_url = format!("http://{bind_addr}");

    let db_path = default_db_path();
    info!("Opening Unified Worker database at {}", db_path.display());
    let db = Database::open(&db_path)?;

    let state = AppState::new(db, server_url.clone()).await;

    // 1. Constant Slack + Logseq Background Ingestor Loop (default every 5 mins for Slack)
    spawn_slack_ingestor_loop(state.clone());

    // 2. Fast Logseq Daily Journal Watcher Loop (polls every 45s for quick journal pickup)
    spawn_logseq_loop(state.clone());

    // 3. OpenCode Tasks Consumer Dispatcher Loop
    spawn_consumer_loop(state.clone());

    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind(bind_addr).await?;
    info!("Unified Worker daemon listening on {}", server_url);
    axum::serve(listener, app).await?;
    Ok(())
}

fn spawn_slack_ingestor_loop(state: AppState) {
    tokio::spawn(async move {
        // Initial brief delay so server binds cleanly first
        tokio::time::sleep(Duration::from_secs(2)).await;
        loop {
            let cfg = state.db.get_config().unwrap_or_default();
            let interval_secs = cfg.slack_poll_interval_secs.max(30);

            if cfg.onboarding_completed && !cfg.slack_token_dir.trim().is_empty() {
                info!("Running scheduled Slack + Logseq ingestion cycle");
                let res = run_full_sync(&state).await;
                if let Some(err) = res.slack_error {
                    warn!("Slack ingestion warning: {err}");
                } else {
                    info!(
                        "Ingestion complete: {} Slack tasks, {} Logseq tasks",
                        res.slack_ingested, res.logseq_ingested
                    );
                }
            } else {
                let mut m = state.metrics.write().await;
                m.slack_next_sync_at =
                    Some(Utc::now() + chrono::Duration::seconds(interval_secs as i64));
            }

            // Wake up every 10s to refresh countdown & pick up config interval changes promptly
            let sleep_until = Utc::now() + chrono::Duration::seconds(interval_secs as i64);
            while Utc::now() < sleep_until {
                tokio::time::sleep(Duration::from_secs(10)).await;
                state.broadcast_status().await;
            }
        }
    });
}

fn spawn_logseq_loop(state: AppState) {
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(5)).await;
        loop {
            let cfg = state.db.get_config().unwrap_or_default();
            if cfg.onboarding_completed && !cfg.logseq_journal_dir.trim().is_empty() {
                match poll_logseq_into_db(&cfg, &state.db) {
                    Ok(tasks) => {
                        let mut m = state.metrics.write().await;
                        m.logseq_last_sync = Some(Utc::now());
                        m.logseq_connected = true;
                        m.logseq_last_error = None;
                        drop(m);
                        for t in tasks {
                            state.broadcast(ServerEvent::TaskUpdated { task: t });
                        }
                    }
                    Err(e) => {
                        let mut m = state.metrics.write().await;
                        m.logseq_last_sync = Some(Utc::now());
                        m.logseq_connected = false;
                        m.logseq_last_error = Some(e.to_string());
                    }
                }
            }
            tokio::time::sleep(Duration::from_secs(45)).await;
        }
    });
}

fn spawn_consumer_loop(state: AppState) {
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(4)).await;
        loop {
            let cfg = state.db.get_config().unwrap_or_default();
            if cfg.onboarding_completed && cfg.auto_start_consumer {
                let running = state.running_count().await;
                if running < cfg.max_concurrent_tasks {
                    if let Ok(new_tasks) = state.db.list_tasks_by_status(TaskStatus::New) {
                        let slots = cfg.max_concurrent_tasks.saturating_sub(running);
                        for task in new_tasks.into_iter().take(slots) {
                            if !state.is_task_running(&task.id).await {
                                info!("Consumer dispatching task {} ({})", task.id, task.title);
                                dispatch_task_execution(state.clone(), task.id, None);
                            }
                        }
                    }
                }
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    });
}
