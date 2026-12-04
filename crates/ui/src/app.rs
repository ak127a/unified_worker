use crate::api_client::ApiClient;
use crate::components::text_input::{TextInput, TextInputEvent};
use crate::theme;
use crate::views;
use futures::StreamExt;
use gpui::{
    Context, Entity, FocusHandle, Focusable, KeyDownEvent, MouseButton, WeakEntity, Window, div,
    prelude::*, px,
};
use std::collections::HashSet;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};
use uw_shared::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActiveModal {
    None,
    Onboarding,
    TaskDetail { task_id: String },
    SessionInspector { task_id: String },
    SlackPreview { task_id: String },
    CreateTask,
}

#[derive(Debug, Clone)]
pub enum UiMsg {
    DaemonConnected(bool),
    InitialData {
        tasks: Vec<Task>,
        status: DaemonStatus,
        config: AppConfig,
        models: Vec<String>,
    },
    ServerEvent(ServerEvent),
    SessionLoaded(TaskSessionView),
    SlackTestResult(TestSlackResponse),
    LogseqTestResult(TestLogseqResponse),
    SlackReplyResult {
        result: SlackReplyResponse,
    },
    SyncFinished(SyncResponse),
    Toast {
        text: String,
        is_error: bool,
    },
}

pub struct UnifiedWorkerApp {
    pub focus_handle: FocusHandle,
    pub api: ApiClient,
    pub rt: Arc<tokio::runtime::Runtime>,
    pub tx: mpsc::Sender<UiMsg>,

    // Live synced state
    pub connected: bool,
    pub status: DaemonStatus,
    pub config: AppConfig,
    pub tasks: Vec<Task>,
    pub available_models: Vec<String>,

    // Navigation & active modal overlay
    pub modal: ActiveModal,
    pub syncing: bool,
    pub toast: Option<(String, bool, Instant)>,

    // Active Session Inspector state (defaults to OpenCode low verbosity!)
    pub inspected_session: Option<TaskSessionView>,
    pub session_verbose: bool,
    pub expanded_activity_groups: HashSet<usize>,
    pub session_followup_input: Entity<TextInput>,

    // Human intervention custom instructions input (in Task Detail Popup)
    pub custom_instructions_input: Entity<TextInput>,

    // Slack Update Preview & Composer state (with mandatory 2-step confirmation!)
    pub slack_composer_input: Entity<TextInput>,
    pub slack_preview_dark: bool,
    pub slack_confirm_pending: bool,
    pub slack_sending: bool,
    pub slack_reply_feedback: Option<(String, bool)>,

    // Onboarding / Settings form inputs
    pub cfg_slack_dir: Entity<TextInput>,
    pub cfg_slack_workspace: Entity<TextInput>,
    pub cfg_slack_channels: Entity<TextInput>,
    pub cfg_slack_poll_mins: Entity<TextInput>,
    pub cfg_slack_display_name: Entity<TextInput>,
    pub cfg_logseq_dir: Entity<TextInput>,
    pub cfg_logseq_tags: Entity<TextInput>,
    pub cfg_model: Entity<TextInput>,
    pub cfg_workspace_dir: Entity<TextInput>,
    pub cfg_auto_start: bool,
    pub slack_test_result: Option<TestSlackResponse>,
    pub logseq_test_result: Option<TestLogseqResponse>,
    pub testing_slack: bool,
    pub testing_logseq: bool,

    // Create Task modal inputs
    pub new_task_title: Entity<TextInput>,
    pub new_task_desc: Entity<TextInput>,
    pub new_task_auto_start: bool,
}

impl Focusable for UnifiedWorkerApp {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl UnifiedWorkerApp {
    pub fn new(cx: &mut Context<Self>, server_url: String) -> Self {
        let rt = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .worker_threads(2)
                .build()
                .expect("tokio runtime"),
        );
        let api = ApiClient::new(server_url);
        let (tx, rx) = mpsc::channel::<UiMsg>();

        let custom_instructions_input = cx.new(|cx| {
            TextInput::new(
                cx,
                "Or tell the worker what to do instead (e.g. 'Target staging only and skip prod')...",
                true,
            )
            .with_min_height(px(76.0))
        });

        let session_followup_input = cx.new(|cx| {
            TextInput::new(cx, "Send a direct message to this OpenCode session...", false)
                .with_min_height(px(36.0))
        });

        let slack_composer_input = cx.new(|cx| {
            TextInput::new(
                cx,
                "Write your Slack reply as you would send it...",
                true,
            )
            .with_monospace(true)
            .with_min_height(px(210.0))
        });
        cx.subscribe(&slack_composer_input, |this, _input, ev: &TextInputEvent, cx| {
            if matches!(ev, TextInputEvent::Changed(_)) {
                // Any edit clears confirmation so user always confirms the exact text sent
                this.slack_confirm_pending = false;
                cx.notify();
            }
        })
        .detach();

        let cfg_slack_dir = cx.new(|cx| {
            TextInput::new(cx, "~/.config/slack (folder with xoxc token & xoxd cookie)", false)
                .with_monospace(true)
        });
        let cfg_slack_workspace = cx.new(|cx| {
            TextInput::new(cx, "https://your-workspace.slack.com", false).with_monospace(true)
        });
        let cfg_slack_channels = cx.new(|cx| {
            TextInput::new(
                cx,
                "Optional comma-separated channels (blank = DMs & mentions)",
                false,
            )
        });
        let cfg_slack_poll_mins = cx.new(|cx| TextInput::new(cx, "5", false).with_monospace(true));
        let cfg_slack_display_name =
            cx.new(|cx| TextInput::new(cx, "Your display name for Slack preview", false));
        let cfg_logseq_dir = cx.new(|cx| {
            TextInput::new(cx, "~/logseq/journals", false).with_monospace(true)
        });
        let cfg_logseq_tags = cx.new(|cx| {
            TextInput::new(cx, "TODO, NOW, #worker", false).with_monospace(true)
        });
        let cfg_model = cx.new(|cx| {
            TextInput::new(cx, "opencode/claude-sonnet-5-5", false).with_monospace(true)
        });
        let cfg_workspace_dir = cx.new(|cx| {
            TextInput::new(cx, "~/projects", false).with_monospace(true)
        });

        let new_task_title = cx.new(|cx| TextInput::new(cx, "Concise task title...", false));
        let new_task_desc = cx.new(|cx| {
            TextInput::new(
                cx,
                "Context, links, or specific instructions for OpenCode...",
                true,
            )
            .with_min_height(px(110.0))
        });

        // Start background daemon check + initial load + live SSE stream on tokio
        {
            let api_bg = api.clone();
            let tx_bg = tx.clone();
            rt.spawn(async move {
                api_bg.ensure_daemon_running().await;
                let ok = api_bg.health().await;
                let _ = tx_bg.send(UiMsg::DaemonConnected(ok));

                if ok {
                    let tasks = api_bg.list_tasks().await.unwrap_or_default();
                    let status = api_bg.get_status().await.unwrap_or_default();
                    let config = api_bg.get_config().await.unwrap_or_default();
                    let models = api_bg.list_models().await.unwrap_or_default();
                    let _ = tx_bg.send(UiMsg::InitialData {
                        tasks,
                        status,
                        config,
                        models,
                    });
                }

                // Live SSE event loop with automatic reconnect
                let sse_http = reqwest::Client::new();
                loop {
                    let url = format!("{}/api/events", api_bg.base_url());
                    match sse_http.get(&url).send().await {
                        Ok(resp) if resp.status().is_success() => {
                            let _ = tx_bg.send(UiMsg::DaemonConnected(true));
                            let mut stream = resp.bytes_stream();
                            let mut buf = String::new();
                            while let Some(chunk) = stream.next().await {
                                match chunk {
                                    Ok(bytes) => {
                                        buf.push_str(&String::from_utf8_lossy(&bytes));
                                        while let Some(pos) = buf.find("\n\n") {
                                            let frame = buf[..pos].to_string();
                                            buf.drain(..pos + 2);
                                            for line in frame.lines() {
                                                if let Some(json) = line.strip_prefix("data:") {
                                                    if let Ok(ev) =
                                                        serde_json::from_str::<ServerEvent>(
                                                            json.trim(),
                                                        )
                                                    {
                                                        let _ = tx_bg.send(UiMsg::ServerEvent(ev));
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    Err(_) => break,
                                }
                            }
                        }
                        _ => {
                            let _ = tx_bg.send(UiMsg::DaemonConnected(false));
                            api_bg.ensure_daemon_running().await;
                        }
                    }
                    tokio::time::sleep(Duration::from_secs(2)).await;
                }
            });
        }

        // Poll mpsc channel & auto-expire non-error toasts inside GPUI foreground loop
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(80))
                    .await;
                let mut batch = Vec::new();
                while let Ok(msg) = rx.try_recv() {
                    batch.push(msg);
                }
                let updated = this.update(cx, |app, cx| {
                    let mut changed = !batch.is_empty();
                    for msg in batch {
                        app.handle_ui_msg(msg, cx);
                    }
                    if let Some((_, is_err, created)) = app.toast {
                        let ttl = if is_err { 10 } else { 5 };
                        if created.elapsed() >= Duration::from_secs(ttl) {
                            app.toast = None;
                            changed = true;
                        }
                    }
                    if changed {
                        cx.notify();
                    }
                });
                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();

        Self {
            focus_handle: cx.focus_handle(),
            api,
            rt,
            tx,
            connected: false,
            status: DaemonStatus::default(),
            config: AppConfig::default(),
            tasks: Vec::new(),
            available_models: Vec::new(),
            modal: ActiveModal::None,
            syncing: false,
            toast: None,
            inspected_session: None,
            session_verbose: false, // Default LOW verbosity (matches OpenCode TUI)
            expanded_activity_groups: HashSet::new(),
            session_followup_input,
            custom_instructions_input,
            slack_composer_input,
            slack_preview_dark: true,
            slack_confirm_pending: false,
            slack_sending: false,
            slack_reply_feedback: None,
            cfg_slack_dir,
            cfg_slack_workspace,
            cfg_slack_channels,
            cfg_slack_poll_mins,
            cfg_slack_display_name,
            cfg_logseq_dir,
            cfg_logseq_tags,
            cfg_model,
            cfg_workspace_dir,
            cfg_auto_start: true,
            slack_test_result: None,
            logseq_test_result: None,
            testing_slack: false,
            testing_logseq: false,
            new_task_title,
            new_task_desc,
            new_task_auto_start: true,
        }
    }

    pub fn show_toast(&mut self, text: impl Into<String>, is_error: bool) {
        self.toast = Some((text.into(), is_error, Instant::now()));
    }

    fn handle_ui_msg(&mut self, msg: UiMsg, cx: &mut Context<Self>) {
        match msg {
            UiMsg::DaemonConnected(ok) => {
                self.connected = ok;
            }
            UiMsg::InitialData {
                tasks,
                status,
                config,
                models,
            } => {
                self.tasks = tasks;
                self.status = status;
                self.available_models = models;
                self.sync_config_inputs(&config, cx);
                let show_onboarding = !config.onboarding_completed;
                self.config = config;
                if show_onboarding {
                    self.modal = ActiveModal::Onboarding;
                }
            }
            UiMsg::ServerEvent(ev) => match ev {
                ServerEvent::TaskUpdated { task } => {
                    if let Some(existing) = self.tasks.iter_mut().find(|t| t.id == task.id) {
                        *existing = task.clone();
                    } else {
                        self.tasks.insert(0, task.clone());
                    }
                    if let Some(ref mut sess) = self.inspected_session {
                        if sess.task.id == task.id {
                            sess.task = task;
                        }
                    }
                }
                ServerEvent::TaskDeleted { task_id } => {
                    self.tasks.retain(|t| t.id != task_id);
                    if matches!(
                        &self.modal,
                        ActiveModal::TaskDetail { task_id: id }
                            | ActiveModal::SessionInspector { task_id: id }
                            | ActiveModal::SlackPreview { task_id: id }
                            if id == &task_id
                    ) {
                        self.modal = ActiveModal::None;
                    }
                }
                ServerEvent::SessionEventAdded { event } => {
                    if let Some(ref mut sess) = self.inspected_session {
                        if sess.task.id == event.task_id
                            && !sess.events.iter().any(|e| e.id == event.id)
                        {
                            sess.events.push(event);
                        }
                    }
                }
                ServerEvent::InterSessionSent { message } => {
                    if let Some(ref mut sess) = self.inspected_session {
                        if (sess.task.id == message.from_task_id
                            || sess.task.id == message.to_task_id)
                            && !sess
                                .inter_session_messages
                                .iter()
                                .any(|m| m.id == message.id)
                        {
                            sess.inter_session_messages.push(message);
                        }
                    }
                }
                ServerEvent::StatusUpdated { status } => {
                    self.status = status;
                }
                ServerEvent::ConfigUpdated { config } => {
                    self.sync_config_inputs(&config, cx);
                    self.config = config;
                }
            },
            UiMsg::SessionLoaded(view) => {
                self.inspected_session = Some(view);
            }
            UiMsg::SlackTestResult(res) => {
                self.testing_slack = false;
                if let Some(ref u) = res.user {
                    if self.cfg_slack_display_name.read(cx).value().trim().is_empty()
                        || self.cfg_slack_display_name.read(cx).value() == "You"
                    {
                        self.cfg_slack_display_name
                            .update(cx, |i, cx| i.set_value(u.clone(), cx));
                    }
                }
                self.slack_test_result = Some(res);
            }
            UiMsg::LogseqTestResult(res) => {
                self.testing_logseq = false;
                self.logseq_test_result = Some(res);
            }
            UiMsg::SlackReplyResult { result } => {
                self.slack_sending = false;
                self.slack_confirm_pending = false;
                if result.ok {
                    self.slack_reply_feedback = Some((
                        format!("Posted to thread {} in {}", result.thread_ts, result.channel),
                        false,
                    ));
                    self.show_toast("Slack thread reply sent", false);
                    self.modal = ActiveModal::None;
                } else {
                    self.slack_reply_feedback = Some((
                        result
                            .error
                            .unwrap_or_else(|| "Failed to post Slack reply".into()),
                        true,
                    ));
                }
            }
            UiMsg::SyncFinished(res) => {
                self.syncing = false;
                let msg = format!(
                    "Sync complete · +{} Slack, +{} Logseq",
                    res.slack_ingested, res.logseq_ingested
                );
                let has_err = res.slack_error.is_some() && res.logseq_error.is_some();
                self.show_toast(msg, has_err);
            }
            UiMsg::Toast { text, is_error } => {
                self.show_toast(text, is_error);
            }
        }
    }

    pub fn sync_config_inputs(&self, cfg: &AppConfig, cx: &mut Context<Self>) {
        self.cfg_slack_dir
            .update(cx, |i, cx| i.set_value(cfg.slack_token_dir.clone(), cx));
        self.cfg_slack_workspace
            .update(cx, |i, cx| i.set_value(cfg.slack_workspace_url.clone(), cx));
        self.cfg_slack_channels
            .update(cx, |i, cx| i.set_value(cfg.slack_channels.join(", "), cx));
        self.cfg_slack_poll_mins.update(cx, |i, cx| {
            i.set_value((cfg.slack_poll_interval_secs / 60).max(1).to_string(), cx)
        });
        self.cfg_slack_display_name
            .update(cx, |i, cx| i.set_value(cfg.slack_display_name.clone(), cx));
        self.cfg_logseq_dir
            .update(cx, |i, cx| i.set_value(cfg.logseq_journal_dir.clone(), cx));
        self.cfg_logseq_tags
            .update(cx, |i, cx| i.set_value(cfg.logseq_filter_tags.join(", "), cx));
        self.cfg_model
            .update(cx, |i, cx| i.set_value(cfg.model.clone(), cx));
        self.cfg_workspace_dir
            .update(cx, |i, cx| i.set_value(cfg.workspace_dir.clone(), cx));
    }

    pub fn open_task_detail(&mut self, task_id: String, cx: &mut Context<Self>) {
        self.custom_instructions_input.update(cx, |i, cx| i.clear(cx));
        self.modal = ActiveModal::TaskDetail { task_id };
        cx.notify();
    }

    pub fn open_session_inspector(&mut self, task_id: String, cx: &mut Context<Self>) {
        self.modal = ActiveModal::SessionInspector {
            task_id: task_id.clone(),
        };
        self.inspected_session = None;
        self.expanded_activity_groups.clear();
        self.session_followup_input.update(cx, |i, cx| i.clear(cx));
        let api = self.api.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            if let Ok(view) = api.get_task_session(&task_id).await {
                let _ = tx.send(UiMsg::SessionLoaded(view));
            }
        });
        cx.notify();
    }

    pub fn open_slack_preview(&mut self, task_id: String, cx: &mut Context<Self>) {
        let draft = self
            .tasks
            .iter()
            .find(|t| t.id == task_id)
            .and_then(|t| t.draft_slack_reply.clone())
            .unwrap_or_default();
        self.slack_composer_input
            .update(cx, |i, cx| i.set_value(draft, cx));
        self.slack_reply_feedback = None;
        self.slack_sending = false;
        self.slack_confirm_pending = false;
        self.modal = ActiveModal::SlackPreview { task_id };
        cx.notify();
    }

    pub fn open_settings(&mut self, cx: &mut Context<Self>) {
        let cfg = self.config.clone();
        self.cfg_auto_start = cfg.auto_start_consumer;
        self.sync_config_inputs(&cfg, cx);
        self.slack_test_result = None;
        self.logseq_test_result = None;
        self.modal = ActiveModal::Onboarding;
        cx.notify();
    }

    pub fn trigger_sync(&mut self, cx: &mut Context<Self>) {
        if self.syncing {
            return;
        }
        self.syncing = true;
        let api = self.api.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            match api.trigger_sync().await {
                Ok(res) => {
                    let _ = tx.send(UiMsg::SyncFinished(res));
                }
                Err(e) => {
                    let _ = tx.send(UiMsg::Toast {
                        text: format!("Sync failed: {e}"),
                        is_error: true,
                    });
                }
            }
        });
        cx.notify();
    }

    pub fn seed_demo_tasks(&mut self, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            match api.seed_demo().await {
                Ok(_) => {
                    let _ = tx.send(UiMsg::Toast {
                        text: "Loaded sample tasks across board columns".into(),
                        is_error: false,
                    });
                }
                Err(e) => {
                    let _ = tx.send(UiMsg::Toast {
                        text: format!("Failed to seed demo tasks: {e}"),
                        is_error: true,
                    });
                }
            }
        });
        cx.notify();
    }

    pub fn dispatch_task(&mut self, task_id: String, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            if let Err(e) = api.start_task(&task_id).await {
                let _ = tx.send(UiMsg::Toast {
                    text: format!("Dispatch failed: {e}"),
                    is_error: true,
                });
            }
        });
        self.modal = ActiveModal::None;
        cx.notify();
    }

    pub fn respond_proceed(&mut self, task_id: String, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            match api.respond_task(&task_id, HumanAction::Proceed, None).await {
                Ok(_) => {
                    let _ = tx.send(UiMsg::Toast {
                        text: "Approved · OpenCode session resumed".into(),
                        is_error: false,
                    });
                }
                Err(e) => {
                    let _ = tx.send(UiMsg::Toast {
                        text: format!("Failed to resume: {e}"),
                        is_error: true,
                    });
                }
            }
        });
        self.modal = ActiveModal::None;
        cx.notify();
    }

    pub fn respond_custom(&mut self, task_id: String, cx: &mut Context<Self>) {
        let instructions = self
            .custom_instructions_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        if instructions.is_empty() {
            self.show_toast("Enter custom instructions first", true);
            cx.notify();
            return;
        }
        self.custom_instructions_input.update(cx, |i, cx| i.clear(cx));
        let api = self.api.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            match api
                .respond_task(&task_id, HumanAction::CustomInstructions, Some(instructions))
                .await
            {
                Ok(_) => {
                    let _ = tx.send(UiMsg::Toast {
                        text: "Custom instructions sent · OpenCode resumed".into(),
                        is_error: false,
                    });
                }
                Err(e) => {
                    let _ = tx.send(UiMsg::Toast {
                        text: format!("Failed to send instructions: {e}"),
                        is_error: true,
                    });
                }
            }
        });
        self.modal = ActiveModal::None;
        cx.notify();
    }

    pub fn abort_task(&mut self, task_id: String, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let _ = api.abort_task(&task_id).await;
            let _ = tx.send(UiMsg::Toast {
                text: "Sent abort signal to OpenCode session".into(),
                is_error: false,
            });
        });
        cx.notify();
    }

    pub fn mark_task_done(&mut self, task_id: String, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            if let Err(e) = api.mark_task_done(&task_id).await {
                let _ = tx.send(UiMsg::Toast {
                    text: format!("Failed to mark done: {e}"),
                    is_error: true,
                });
            } else {
                let _ = tx.send(UiMsg::Toast {
                    text: "Task moved to DONE".into(),
                    is_error: false,
                });
            }
        });
        self.modal = ActiveModal::None;
        cx.notify();
    }

    pub fn delete_task(&mut self, task_id: String, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let _ = api.delete_task(&task_id).await;
            let _ = tx.send(UiMsg::Toast {
                text: "Task removed".into(),
                is_error: false,
            });
        });
        self.modal = ActiveModal::None;
        cx.notify();
    }

    /// Step 1 of Slack send: validates draft & enters mandatory human confirmation state.
    pub fn request_slack_send_confirm(&mut self, cx: &mut Context<Self>) {
        let msg = self.slack_composer_input.read(cx).value().trim().to_string();
        if msg.is_empty() {
            self.slack_reply_feedback = Some(("Message cannot be empty".into(), true));
            self.slack_confirm_pending = false;
            cx.notify();
            return;
        }
        self.slack_reply_feedback = None;
        self.slack_confirm_pending = true;
        cx.notify();
    }

    /// Step 2 of Slack send: executes ONLY after explicit human confirmation click.
    pub fn confirm_and_send_slack_reply(&mut self, task_id: String, cx: &mut Context<Self>) {
        if !self.slack_confirm_pending || self.slack_sending {
            return;
        }
        let msg = self.slack_composer_input.read(cx).value().trim().to_string();
        if msg.is_empty() {
            self.slack_reply_feedback = Some(("Message cannot be empty".into(), true));
            self.slack_confirm_pending = false;
            cx.notify();
            return;
        }
        self.slack_sending = true;
        self.slack_reply_feedback = None;
        let api = self.api.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            match api.send_slack_reply(&task_id, msg, true).await {
                Ok(result) => {
                    let _ = tx.send(UiMsg::SlackReplyResult { result });
                }
                Err(e) => {
                    let _ = tx.send(UiMsg::SlackReplyResult {
                        result: SlackReplyResponse {
                            ok: false,
                            channel: String::new(),
                            thread_ts: String::new(),
                            posted_ts: None,
                            error: Some(e.to_string()),
                        },
                    });
                }
            }
        });
        cx.notify();
    }

    pub fn send_direct_session_message(&mut self, task_id: String, cx: &mut Context<Self>) {
        let msg = self.session_followup_input.read(cx).value().trim().to_string();
        if msg.is_empty() {
            return;
        }
        self.session_followup_input.update(cx, |i, cx| i.clear(cx));
        let api = self.api.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            if let Err(e) = api.send_session_message(&task_id, msg).await {
                let _ = tx.send(UiMsg::Toast {
                    text: format!("Failed to message session: {e}"),
                    is_error: true,
                });
            }
        });
        cx.notify();
    }

    pub fn test_slack_config(&mut self, cx: &mut Context<Self>) {
        self.testing_slack = true;
        self.slack_test_result = None;
        let dir = self.cfg_slack_dir.read(cx).value().trim().to_string();
        let ws = self.cfg_slack_workspace.read(cx).value().trim().to_string();
        let api = self.api.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            if let Ok(res) = api
                .test_slack(dir, if ws.is_empty() { None } else { Some(ws) })
                .await
            {
                let _ = tx.send(UiMsg::SlackTestResult(res));
            }
        });
        cx.notify();
    }

    pub fn test_logseq_config(&mut self, cx: &mut Context<Self>) {
        self.testing_logseq = true;
        self.logseq_test_result = None;
        let dir = self.cfg_logseq_dir.read(cx).value().trim().to_string();
        let api = self.api.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            if let Ok(res) = api.test_logseq(dir).await {
                let _ = tx.send(UiMsg::LogseqTestResult(res));
            }
        });
        cx.notify();
    }

    pub fn save_onboarding_config(&mut self, cx: &mut Context<Self>) {
        let poll_mins: u64 = self
            .cfg_slack_poll_mins
            .read(cx)
            .value()
            .trim()
            .parse()
            .unwrap_or(5)
            .max(1);
        let channels: Vec<String> = self
            .cfg_slack_channels
            .read(cx)
            .value()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let tags: Vec<String> = self
            .cfg_logseq_tags
            .read(cx)
            .value()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        let cfg = AppConfig {
            slack_token_dir: self.cfg_slack_dir.read(cx).value().trim().to_string(),
            slack_workspace_url: self.cfg_slack_workspace.read(cx).value().trim().to_string(),
            slack_channels: channels,
            slack_poll_interval_secs: poll_mins * 60,
            slack_display_name: {
                let v = self.cfg_slack_display_name.read(cx).value().trim().to_string();
                if v.is_empty() { "You".to_string() } else { v }
            },
            logseq_journal_dir: self.cfg_logseq_dir.read(cx).value().trim().to_string(),
            logseq_filter_tags: tags,
            model: self.cfg_model.read(cx).value().trim().to_string(),
            workspace_dir: self.cfg_workspace_dir.read(cx).value().trim().to_string(),
            opencode_server_url: self.config.opencode_server_url.clone(),
            max_concurrent_tasks: self.config.max_concurrent_tasks.max(1),
            auto_start_consumer: self.cfg_auto_start,
            onboarding_completed: true,
        };

        self.config = cfg.clone();
        self.modal = ActiveModal::None;
        let api = self.api.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            match api.save_config(&cfg).await {
                Ok(_) => {
                    let _ = tx.send(UiMsg::Toast {
                        text: "Configuration saved · Background ingestion active".into(),
                        is_error: false,
                    });
                }
                Err(e) => {
                    let _ = tx.send(UiMsg::Toast {
                        text: format!("Failed to save config: {e}"),
                        is_error: true,
                    });
                }
            }
        });
        cx.notify();
    }

    pub fn submit_create_task(&mut self, cx: &mut Context<Self>) {
        let title = self.new_task_title.read(cx).value().trim().to_string();
        if title.is_empty() {
            self.show_toast("Task title is required", true);
            cx.notify();
            return;
        }
        let description = self.new_task_desc.read(cx).value().trim().to_string();
        let auto_start = self.new_task_auto_start;
        self.new_task_title.update(cx, |i, cx| i.clear(cx));
        self.new_task_desc.update(cx, |i, cx| i.clear(cx));
        self.modal = ActiveModal::None;

        let api = self.api.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let req = CreateTaskRequest {
                title,
                description,
                source: Some(TaskSource::Manual),
                category: None,
                auto_start: Some(auto_start),
            };
            match api.create_task(&req).await {
                Ok(_) => {
                    let _ = tx.send(UiMsg::Toast {
                        text: if auto_start {
                            "Task created & dispatched to OpenCode".into()
                        } else {
                            "Task added to NEW".into()
                        },
                        is_error: false,
                    });
                }
                Err(e) => {
                    let _ = tx.send(UiMsg::Toast {
                        text: format!("Create task failed: {e}"),
                        is_error: true,
                    });
                }
            }
        });
        cx.notify();
    }

    fn on_root_key_down(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if ev.keystroke.key.as_str() == "escape" {
            if self.slack_confirm_pending {
                self.slack_confirm_pending = false;
                cx.notify();
            } else if self.modal != ActiveModal::None {
                self.modal = ActiveModal::None;
                cx.notify();
            }
        }
    }
}

impl Render for UnifiedWorkerApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(theme::bg_canvas())
            .text_color(theme::fg_primary())
            .font_family(theme::font_sans())
            .flex()
            .flex_col()
            .relative()
            .overflow_hidden()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_root_key_down))
            // Top bar
            .child(views::board::render_top_bar(self, cx))
            // Full-width Kanban board (task details open as a centered popup!)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .flex()
                    .flex_row()
                    .overflow_hidden()
                    .child(views::board::render_board(self, cx)),
            )
            // Active Modal Overlay (Task Detail Popup / Session Inspector / Slack Preview / Onboarding / Create Task)
            .when(self.modal != ActiveModal::None, |root| {
                root.child(views::modals::render_active_modal(self, cx))
            })
            // Notification Toast rendered LAST (always above modal scrim so X is always clickable!)
            .when_some(self.toast.clone(), |root, (text, is_err, _)| {
                root.child(
                    div()
                        .absolute()
                        .bottom(px(18.0))
                        .right(px(20.0))
                        .max_w(px(460.0))
                        .pl(px(14.0))
                        .pr(px(8.0))
                        .py(px(8.0))
                        .rounded(px(8.0))
                        .bg(theme::bg_overlay())
                        .border_1()
                        .border_color(if is_err {
                            theme::status_blocker()
                        } else {
                            theme::border_strong()
                        })
                        .shadow_lg()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(10.0))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        })
                        .child(
                            div()
                                .w(px(7.0))
                                .h(px(7.0))
                                .flex_shrink_0()
                                .rounded_full()
                                .bg(if is_err {
                                    theme::status_blocker()
                                } else {
                                    theme::status_progress()
                                }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .text_size(px(12.5))
                                .line_height(px(17.0))
                                .text_color(theme::fg_primary())
                                .child(text),
                        )
                        .child(
                            div()
                                .id("dismiss-toast")
                                .cursor_pointer()
                                .flex_shrink_0()
                                .w(px(24.0))
                                .h(px(24.0))
                                .rounded(px(5.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(12.0))
                                .text_color(theme::fg_secondary())
                                .hover(|s| {
                                    s.bg(theme::bg_card_hover())
                                        .text_color(theme::fg_primary())
                                })
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.toast = None;
                                        cx.notify();
                                    }),
                                )
                                .child("✕"),
                        ),
                )
            })
    }
}
