use crate::consumer::classifier::classify_task;
use crate::consumer::opencode::{
    apply_worker_signal_request, dispatch_task_execution, list_opencode_models,
};
use crate::ingestor::logseq::{
    append_logseq_completion_note, poll_logseq_into_db, test_logseq_dir,
};
use crate::ingestor::slack::{
    SlackClient, load_slack_credentials, poll_slack_into_db, test_slack_connection,
};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use futures::stream::Stream;
use std::convert::Infallible;
use tokio_stream::StreamExt;
use tokio_stream::wrappers::BroadcastStream;
use tower_http::cors::{Any, CorsLayer};
use uuid::Uuid;
use uw_shared::*;

pub fn build_router(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        .route("/api/health", get(health))
        .route("/api/status", get(get_status))
        .route("/api/config", get(get_config).put(put_config))
        .route("/api/config/test-slack", post(test_slack))
        .route("/api/config/test-logseq", post(test_logseq))
        .route("/api/models", get(get_models))
        .route("/api/tasks", get(list_tasks).post(create_task))
        .route(
            "/api/tasks/{id}",
            get(get_task).delete(delete_task),
        )
        .route("/api/tasks/{id}/start", post(start_task))
        .route("/api/tasks/{id}/respond", post(respond_task))
        .route("/api/tasks/{id}/abort", post(abort_task))
        .route("/api/tasks/{id}/slack-reply", post(send_slack_reply))
        .route("/api/tasks/{id}/mark-done", post(mark_task_done))
        .route("/api/tasks/{id}/worker-signal", post(worker_signal))
        .route("/api/tasks/{id}/session", get(get_task_session))
        .route("/api/tasks/{id}/session/message", post(send_session_message))
        .route("/api/sessions", get(list_sessions))
        .route(
            "/api/sessions/{target_task_id}/message",
            post(send_inter_session_message),
        )
        .route("/api/sync", post(trigger_sync))
        .route("/api/demo/seed", post(seed_demo_tasks))
        .route("/api/events", get(sse_events))
        .layer(cors)
        .with_state(state)
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "ok": true, "service": "unified-worker-server" }))
}

async fn get_status(State(state): State<AppState>) -> Json<DaemonStatus> {
    Json(state.snapshot_status().await)
}

async fn get_config(State(state): State<AppState>) -> Result<Json<AppConfig>, (StatusCode, String)> {
    state
        .db
        .get_config()
        .map(Json)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))
}

async fn put_config(
    State(state): State<AppState>,
    Json(mut cfg): Json<AppConfig>,
) -> Result<Json<AppConfig>, (StatusCode, String)> {
    if cfg.slack_poll_interval_secs < 30 {
        cfg.slack_poll_interval_secs = 30;
    }
    if cfg.max_concurrent_tasks == 0 {
        cfg.max_concurrent_tasks = 1;
    }
    state
        .db
        .save_config(&cfg)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    state.broadcast(ServerEvent::ConfigUpdated {
        config: cfg.clone(),
    });
    state.broadcast_status().await;

    // Trigger an async sync right after onboarding/config update
    let state_clone = state.clone();
    tokio::spawn(async move {
        let _ = run_full_sync(&state_clone).await;
    });

    Ok(Json(cfg))
}

async fn test_slack(Json(req): Json<TestSlackRequest>) -> Json<TestSlackResponse> {
    let resp = test_slack_connection(&req.slack_token_dir, req.slack_workspace_url.as_deref()).await;
    Json(resp)
}

async fn test_logseq(Json(req): Json<TestLogseqRequest>) -> Json<TestLogseqResponse> {
    Json(test_logseq_dir(&req.logseq_journal_dir))
}

async fn get_models() -> Json<Vec<String>> {
    Json(list_opencode_models().await)
}

async fn list_tasks(State(state): State<AppState>) -> Result<Json<Vec<Task>>, (StatusCode, String)> {
    state
        .db
        .list_tasks()
        .map(Json)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))
}

async fn create_task(
    State(state): State<AppState>,
    Json(req): Json<CreateTaskRequest>,
) -> Result<Json<Task>, (StatusCode, String)> {
    let title = req.title.trim();
    if title.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "title cannot be empty".into()));
    }
    let description = if req.description.trim().is_empty() {
        title.to_string()
    } else {
        req.description.trim().to_string()
    };
    let category = req
        .category
        .unwrap_or_else(|| classify_task(title, &description));
    let now = Utc::now();
    let task = Task {
        id: format!("tsk_{}", &Uuid::new_v4().simple().to_string()[..8]),
        external_id: None,
        title: title.to_string(),
        description,
        source: req.source.unwrap_or(TaskSource::Manual),
        slack_origin: None,
        logseq_origin: None,
        status: TaskStatus::New,
        attention_kind: None,
        attention_prompt: None,
        blocker: None,
        category,
        session_id: None,
        summary: None,
        draft_slack_reply: None,
        slack_replied_at: None,
        created_at: now,
        updated_at: now,
    };
    state
        .db
        .insert_task(&task)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    state.broadcast(ServerEvent::TaskUpdated { task: task.clone() });
    state.broadcast_status().await;

    if req.auto_start.unwrap_or(false) {
        dispatch_task_execution(state.clone(), task.id.clone(), None);
    }

    Ok(Json(task))
}

async fn get_task(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Task>, (StatusCode, String)> {
    state
        .db
        .get_task(&id)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .map(Json)
        .ok_or_else(|| (StatusCode::NOT_FOUND, "task not found".into()))
}

async fn delete_task(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    state.abort_task(&id).await;
    let deleted = state
        .db
        .delete_task(&id)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    if deleted {
        state.broadcast(ServerEvent::TaskDeleted { task_id: id });
        state.broadcast_status().await;
    }
    Ok(Json(serde_json::json!({ "deleted": deleted })))
}

async fn start_task(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Task>, (StatusCode, String)> {
    let task = state
        .db
        .get_task(&id)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "task not found".into()))?;
    if !state.is_task_running(&id).await {
        dispatch_task_execution(state.clone(), id.clone(), None);
    }
    Ok(Json(task))
}

async fn respond_task(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<RespondTaskRequest>,
) -> Result<Json<Task>, (StatusCode, String)> {
    let task = state
        .db
        .get_task(&id)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "task not found".into()))?;

    let followup = match req.action {
        HumanAction::Proceed => {
            "Human operator APPROVED your proposed plan/action. Proceed now and complete the task. Include the [WORKER_SIGNAL] completed block with a concise summary and Slack thread draft once done."
                .to_string()
        }
        HumanAction::CustomInstructions => {
            let custom = req.instructions.unwrap_or_default().trim().to_string();
            if custom.is_empty() {
                return Err((
                    StatusCode::BAD_REQUEST,
                    "custom instructions cannot be empty".into(),
                ));
            }
            format!(
                "Human operator instructed you NOT to proceed with the previous option, and instead follow these custom instructions:\n\n{custom}\n\nExecute these instructions now and emit the appropriate [WORKER_SIGNAL] block when finished or if another decision is required."
            )
        }
    };

    dispatch_task_execution(state.clone(), id.clone(), Some(followup));
    Ok(Json(task))
}

async fn abort_task(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Json<serde_json::Value> {
    let aborted = state.abort_task(&id).await;
    Json(serde_json::json!({ "aborted": aborted }))
}

async fn send_slack_reply(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<SlackReplyRequest>,
) -> Result<Json<SlackReplyResponse>, (StatusCode, String)> {
    let mut task = state
        .db
        .get_task(&id)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "task not found".into()))?;

    let Some(origin) = task.slack_origin.clone() else {
        return Err((
            StatusCode::BAD_REQUEST,
            "this task does not have an originating Slack thread".into(),
        ));
    };

    let cfg = state
        .db
        .get_config()
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let creds = match load_slack_credentials(&cfg.slack_token_dir, &cfg.slack_workspace_url) {
        Ok(c) => c,
        Err(e) => {
            return Ok(Json(SlackReplyResponse {
                ok: false,
                channel: origin.channel_id,
                thread_ts: origin.thread_ts,
                posted_ts: None,
                error: Some(e.to_string()),
            }));
        }
    };

    let client = SlackClient::new(creds)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    match client
        .post_thread_reply(&origin.channel_id, &origin.thread_ts, &req.message)
        .await
    {
        Ok(posted_ts) => {
            task.draft_slack_reply = Some(req.message.clone());
            task.slack_replied_at = Some(Utc::now());
            if req.mark_done.unwrap_or(true) {
                task.status = TaskStatus::Done;
                task.attention_kind = None;
                task.attention_prompt = None;
            }
            task.updated_at = Utc::now();
            let _ = state.db.update_task(&task);
            state.broadcast(ServerEvent::TaskUpdated { task });
            state.broadcast_status().await;

            Ok(Json(SlackReplyResponse {
                ok: true,
                channel: origin.channel_id,
                thread_ts: origin.thread_ts,
                posted_ts: Some(posted_ts),
                error: None,
            }))
        }
        Err(e) => Ok(Json(SlackReplyResponse {
            ok: false,
            channel: origin.channel_id,
            thread_ts: origin.thread_ts,
            posted_ts: None,
            error: Some(e.to_string()),
        })),
    }
}

async fn mark_task_done(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Task>, (StatusCode, String)> {
    let mut task = state
        .db
        .get_task(&id)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "task not found".into()))?;

    if let Some(ref origin) = task.logseq_origin {
        let note = task
            .summary
            .as_deref()
            .unwrap_or(task.title.as_str());
        let _ = append_logseq_completion_note(origin, note);
    }

    task.status = TaskStatus::Done;
    task.attention_kind = None;
    task.attention_prompt = None;
    task.blocker = None;
    task.updated_at = Utc::now();
    state
        .db
        .update_task(&task)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    state.broadcast(ServerEvent::TaskUpdated { task: task.clone() });
    state.broadcast_status().await;

    Ok(Json(task))
}

async fn worker_signal(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<WorkerSignalRequest>,
) -> Result<Json<Task>, (StatusCode, String)> {
    let mut task = state
        .db
        .get_task(&id)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "task not found".into()))?;

    apply_worker_signal_request(&mut task, req);
    task.updated_at = Utc::now();
    state
        .db
        .update_task(&task)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    state.broadcast(ServerEvent::TaskUpdated { task: task.clone() });
    state.broadcast_status().await;
    Ok(Json(task))
}

async fn get_task_session(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<TaskSessionView>, (StatusCode, String)> {
    let task = state
        .db
        .get_task(&id)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "task not found".into()))?;
    let events = state
        .db
        .list_session_events(&id)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let inter_session_messages = state
        .db
        .list_inter_session_messages(&id)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let is_running = state.is_task_running(&id).await;

    Ok(Json(TaskSessionView {
        task,
        events,
        inter_session_messages,
        is_running,
    }))
}

async fn send_session_message(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<SessionMessageRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let msg = req.message.trim().to_string();
    if msg.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "message cannot be empty".into()));
    }
    let Some(_) = state
        .db
        .get_task(&id)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    else {
        return Err((StatusCode::NOT_FOUND, "task not found".into()));
    };

    dispatch_task_execution(state.clone(), id, Some(msg));
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn list_sessions(
    State(state): State<AppState>,
) -> Result<Json<Vec<ActiveSessionSummary>>, (StatusCode, String)> {
    let tasks = state
        .db
        .list_tasks()
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let mut out = Vec::new();
    for t in tasks {
        if let Some(sid) = t.session_id.clone() {
            let is_running = state.is_task_running(&t.id).await;
            out.push(ActiveSessionSummary {
                task_id: t.id,
                task_title: t.title,
                session_id: sid,
                category: t.category,
                status: t.status,
                is_running,
            });
        }
    }
    Ok(Json(out))
}

async fn send_inter_session_message(
    State(state): State<AppState>,
    Path(target_task_id): Path<String>,
    Json(req): Json<SessionMessageRequest>,
) -> Result<Json<InterSessionMessage>, (StatusCode, String)> {
    let target = state
        .db
        .get_task(&target_task_id)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "target task not found".into()))?;

    let from_task_id = req.from_task_id.unwrap_or_else(|| "operator".to_string());
    let from_session_id = state
        .db
        .get_task(&from_task_id)
        .ok()
        .flatten()
        .and_then(|t| t.session_id)
        .unwrap_or_else(|| "external".to_string());
    let to_session_id = target
        .session_id
        .clone()
        .unwrap_or_else(|| format!("pending_{}", target.id));

    let msg = state
        .db
        .add_inter_session_message(
            &from_task_id,
            &from_session_id,
            &target_task_id,
            &to_session_id,
            &req.message,
        )
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    // Log into both transcripts
    let ev_target = state.db.add_session_event(
        &target_task_id,
        &to_session_id,
        "inter_session",
        SessionEventKind::InterSession,
        &format!("Message from session {} ({}): {}", from_task_id, from_session_id, req.message),
        None,
        None,
        None,
    );
    if let Ok(ev) = ev_target {
        state.broadcast(ServerEvent::SessionEventAdded { event: ev });
    }
    if from_task_id != "operator" {
        if let Ok(ev) = state.db.add_session_event(
            &from_task_id,
            &from_session_id,
            "inter_session",
            SessionEventKind::InterSession,
            &format!("Sent to session {} ({}): {}", target_task_id, to_session_id, req.message),
            None,
            None,
            None,
        ) {
            state.broadcast(ServerEvent::SessionEventAdded { event: ev });
        }
    }

    state.broadcast(ServerEvent::InterSessionSent {
        message: msg.clone(),
    });

    // If target task is not currently mid-turn, forward directly into its OpenCode session
    if !state.is_task_running(&target_task_id).await {
        dispatch_task_execution(
            state.clone(),
            target_task_id,
            Some(format!(
                "[Inter-session message from task `{from_task_id}`]:\n{}",
                req.message
            )),
        );
    }

    Ok(Json(msg))
}

async fn trigger_sync(State(state): State<AppState>) -> Json<SyncResponse> {
    Json(run_full_sync(&state).await)
}

pub async fn run_full_sync(state: &AppState) -> SyncResponse {
    let cfg = state.db.get_config().unwrap_or_default();
    let now = Utc::now();

    let (slack_ingested, slack_error) = match poll_slack_into_db(&cfg, &state.db).await {
        Ok(tasks) => {
            let count = tasks.len();
            for t in tasks {
                state.broadcast(ServerEvent::TaskUpdated { task: t });
            }
            let mut m = state.metrics.write().await;
            m.slack_last_sync = Some(now);
            m.slack_next_sync_at =
                Some(now + chrono::Duration::seconds(cfg.slack_poll_interval_secs as i64));
            m.slack_connected = true;
            m.slack_last_error = None;
            (count, None)
        }
        Err(e) => {
            let msg = e.to_string();
            let mut m = state.metrics.write().await;
            m.slack_last_sync = Some(now);
            m.slack_next_sync_at =
                Some(now + chrono::Duration::seconds(cfg.slack_poll_interval_secs as i64));
            m.slack_connected = false;
            m.slack_last_error = Some(msg.clone());
            (0, Some(msg))
        }
    };

    let (logseq_ingested, logseq_error) = match poll_logseq_into_db(&cfg, &state.db) {
        Ok(tasks) => {
            let count = tasks.len();
            for t in tasks {
                state.broadcast(ServerEvent::TaskUpdated { task: t });
            }
            let mut m = state.metrics.write().await;
            m.logseq_last_sync = Some(now);
            m.logseq_connected = true;
            m.logseq_last_error = None;
            (count, None)
        }
        Err(e) => {
            let msg = e.to_string();
            let mut m = state.metrics.write().await;
            m.logseq_last_sync = Some(now);
            m.logseq_connected = false;
            m.logseq_last_error = Some(msg.clone());
            (0, Some(msg))
        }
    };

    state.broadcast_status().await;

    SyncResponse {
        slack_ingested,
        logseq_ingested,
        slack_error,
        logseq_error,
    }
}

async fn sse_events(
    State(state): State<AppState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let rx = state.events_tx.subscribe();
    let stream = BroadcastStream::new(rx).filter_map(|msg| match msg {
        Ok(ev) => serde_json::to_string(&ev)
            .ok()
            .map(|data| Ok(Event::default().data(data))),
        Err(_) => None,
    });
    Sse::new(stream).keep_alive(KeepAlive::default())
}

/// Seeds realistic sample tasks across NEW, IN PROGRESS, NEEDS ATTENTION (permission + ready to notify),
/// and DONE so users can explore the full workflow & Slack preview immediately.
async fn seed_demo_tasks(State(state): State<AppState>) -> Result<Json<Vec<Task>>, (StatusCode, String)> {
    let now = Utc::now();
    let samples = vec![
        Task {
            id: format!("tsk_{}", &Uuid::new_v4().simple().to_string()[..8]),
            external_id: None,
            title: "Audit slow checkout webhook retries in staging".into(),
            description: "Hey @ak can you check why Stripe checkout webhooks are retrying 3x on staging? Started after Tuesday's deploy.".into(),
            source: TaskSource::Slack,
            slack_origin: Some(SlackOrigin {
                channel_id: "C04ENGOPS".into(),
                channel_name: "eng-payments".into(),
                thread_ts: "1733291040.001200".into(),
                message_ts: "1733291040.001200".into(),
                author_id: "U02PRIYA".into(),
                author_name: "priya".into(),
                raw_text: "Hey @ak can you check why Stripe checkout webhooks are retrying 3x on staging? Started after Tuesday's deploy.".into(),
                permalink: Some("https://workspace.slack.com/archives/C04ENGOPS/p1733291040001200".into()),
            }),
            logseq_origin: None,
            status: TaskStatus::NeedsAttention,
            attention_kind: Some(AttentionKind::CompletedReview),
            attention_prompt: Some("Investigation complete & staging fix verified. Preview and post the Slack thread update when ready.".into()),
            blocker: None,
            category: TaskCategory::Engineering,
            session_id: Some("ses_demo_webhook_81a".into()),
            summary: Some("Root cause identified: webhook handler waited on synchronous invoice PDF rendering (~11.4s), exceeding Stripe's 10s ACK timeout. Moved PDF generation to the async queue in PR #418 and verified 140ms p95 ACK latency on staging.".into()),
            draft_slack_reply: Some(":white_check_mark: <@U02PRIYA|priya> *Root cause found & fixed on staging*\n\nThe 3x retries were caused by synchronous invoice PDF rendering blocking the webhook ACK (~11.4s vs Stripe's 10s timeout).\n\n> Moved `render_invoice_pdf()` onto the background job queue in <https://github.com/org/payments/pull/418|PR #418>\n\n- Verified webhook ACK p95 dropped from `11.4s` → `140ms`\n- Zero duplicate retries across last 50 staging events\n\n```bash\nstripe trigger checkout.session.completed --override mode=payment\n# HTTP 200 OK in 138ms\n```\n\nReady to roll to <#C04ENGOPS|eng-payments> prod whenever you give the green light :rocket:".into()),
            slack_replied_at: None,
            created_at: now - chrono::Duration::minutes(38),
            updated_at: now - chrono::Duration::minutes(2),
        },
        Task {
            id: format!("tsk_{}", &Uuid::new_v4().simple().to_string()[..8]),
            external_id: None,
            title: "Run database index migration on analytics_events".into(),
            description: "Need composite index (org_id, created_at DESC) on analytics_events to speed up weekly retention queries.".into(),
            source: TaskSource::Slack,
            slack_origin: Some(SlackOrigin {
                channel_id: "C07DATA".into(),
                channel_name: "data-platform".into(),
                thread_ts: "1733293100.004400".into(),
                message_ts: "1733293100.004400".into(),
                author_id: "U09MARCUS".into(),
                author_name: "marcus".into(),
                raw_text: "Could we add the composite index (org_id, created_at DESC) on analytics_events before Monday's report?".into(),
                permalink: None,
            }),
            logseq_origin: None,
            status: TaskStatus::NeedsAttention,
            attention_kind: Some(AttentionKind::Permission),
            attention_prompt: Some("Prepared migration `20261204_idx_analytics_org_created.sql` using `CREATE INDEX CONCURRENTLY` (~18GB table, estimated 4m build, zero read/write locks).\n\nShould I proceed to apply this on staging and open the PR, or would you like to adjust the index definition?".into()),
            blocker: Some("Awaiting permission to apply index migration".into()),
            category: TaskCategory::Data,
            session_id: Some("ses_demo_mig_39f".into()),
            summary: None,
            draft_slack_reply: None,
            slack_replied_at: None,
            created_at: now - chrono::Duration::minutes(24),
            updated_at: now - chrono::Duration::minutes(4),
        },
        Task {
            id: format!("tsk_{}", &Uuid::new_v4().simple().to_string()[..8]),
            external_id: None,
            title: "Benchmark Rust tokio worker pool memory footprint".into(),
            description: "Compare jemalloc vs system allocator under 500 concurrent SSE connections and record findings in daily journal.".into(),
            source: TaskSource::Logseq,
            slack_origin: None,
            logseq_origin: Some(LogseqOrigin {
                file_path: "~/logseq/journals/2026_12_04.md".into(),
                journal_date: "2026-12-04".into(),
                line_number: 14,
                raw_block: "- TODO Benchmark Rust tokio worker pool memory footprint #worker\n  - Compare jemalloc vs system allocator under 500 concurrent SSE connections".into(),
            }),
            status: TaskStatus::InProgress,
            attention_kind: None,
            attention_prompt: None,
            blocker: None,
            category: TaskCategory::Research,
            session_id: Some("ses_demo_bench_52c".into()),
            summary: None,
            draft_slack_reply: None,
            slack_replied_at: None,
            created_at: now - chrono::Duration::minutes(12),
            updated_at: now - chrono::Duration::minutes(1),
        },
        Task {
            id: format!("tsk_{}", &Uuid::new_v4().simple().to_string()[..8]),
            external_id: None,
            title: "Draft v2.3 release notes from merged PRs".into(),
            description: "Collect merged PRs since tag v2.2.0 and draft customer-facing changelog highlights.".into(),
            source: TaskSource::Logseq,
            slack_origin: None,
            logseq_origin: Some(LogseqOrigin {
                file_path: "~/logseq/journals/2026_12_04.md".into(),
                journal_date: "2026-12-04".into(),
                line_number: 22,
                raw_block: "- NOW Draft v2.3 release notes from merged PRs #worker".into(),
            }),
            status: TaskStatus::New,
            attention_kind: None,
            attention_prompt: None,
            blocker: None,
            category: TaskCategory::Comms,
            session_id: None,
            summary: None,
            draft_slack_reply: None,
            slack_replied_at: None,
            created_at: now - chrono::Duration::minutes(5),
            updated_at: now - chrono::Duration::minutes(5),
        },
    ];

    let mut inserted = Vec::new();
    for task in samples {
        state
            .db
            .insert_task(&task)
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

        if let Some(ref sid) = task.session_id {
            let _ = state.db.add_session_event(
                &task.id,
                sid,
                "user",
                SessionEventKind::Prompt,
                &format!("Dispatched {} task: {}", task.category.label(), task.title),
                None,
                None,
                None,
            );
            let _ = state.db.add_session_event(
                &task.id,
                sid,
                "tool",
                SessionEventKind::ToolCall,
                "Inspecting workspace & logs",
                Some("bash"),
                Some("{\"command\":\"git log -n 5 --oneline\"}"),
                Some("4c81f2a move pdf renderer to worker queue\n19b0e11 add webhook timeout telemetry"),
            );
            let _ = state.db.add_session_event(
                &task.id,
                sid,
                "assistant",
                SessionEventKind::Assistant,
                task.summary
                    .as_deref()
                    .or(task.attention_prompt.as_deref())
                    .unwrap_or("Running benchmark harness and collecting RSS samples across 500 concurrent SSE clients..."),
                None,
                None,
                None,
            );
        }

        state.broadcast(ServerEvent::TaskUpdated { task: task.clone() });
        inserted.push(task);
    }

    // Add an example inter-session message between task 0 and task 1
    if inserted.len() >= 2 {
        if let Ok(msg) = state.db.add_inter_session_message(
            &inserted[0].id,
            inserted[0].session_id.as_deref().unwrap_or("ses_0"),
            &inserted[1].id,
            inserted[1].session_id.as_deref().unwrap_or("ses_1"),
            "FYI: staging webhook worker queue deploy is done; DB connection pool utilization is back under 18% so safe to build index concurrently.",
        ) {
            state.broadcast(ServerEvent::InterSessionSent { message: msg });
        }
    }

    state.broadcast_status().await;
    Ok(Json(inserted))
}
