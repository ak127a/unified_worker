use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    New,
    InProgress,
    NeedsAttention,
    Done,
}

impl TaskStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            TaskStatus::New => "new",
            TaskStatus::InProgress => "in_progress",
            TaskStatus::NeedsAttention => "needs_attention",
            TaskStatus::Done => "done",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "in_progress" => TaskStatus::InProgress,
            "needs_attention" => TaskStatus::NeedsAttention,
            "done" => TaskStatus::Done,
            _ => TaskStatus::New,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            TaskStatus::New => "NEW",
            TaskStatus::InProgress => "IN PROGRESS",
            TaskStatus::NeedsAttention => "NEEDS ATTENTION",
            TaskStatus::Done => "DONE",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttentionKind {
    Permission,
    Clarification,
    Blocker,
    CompletedReview,
}

impl AttentionKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            AttentionKind::Permission => "permission",
            AttentionKind::Clarification => "clarification",
            AttentionKind::Blocker => "blocker",
            AttentionKind::CompletedReview => "completed_review",
        }
    }

    pub fn from_str_opt(s: Option<&str>) -> Option<Self> {
        match s? {
            "permission" => Some(AttentionKind::Permission),
            "clarification" => Some(AttentionKind::Clarification),
            "blocker" => Some(AttentionKind::Blocker),
            "completed_review" => Some(AttentionKind::CompletedReview),
            _ => None,
        }
    }

    pub fn badge_label(&self) -> &'static str {
        match self {
            AttentionKind::Permission => "PERMISSION",
            AttentionKind::Clarification => "INPUT NEEDED",
            AttentionKind::Blocker => "BLOCKED",
            AttentionKind::CompletedReview => "READY TO NOTIFY",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskSource {
    Slack,
    Logseq,
    Manual,
}

impl TaskSource {
    pub fn as_str(&self) -> &'static str {
        match self {
            TaskSource::Slack => "slack",
            TaskSource::Logseq => "logseq",
            TaskSource::Manual => "manual",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "slack" => TaskSource::Slack,
            "logseq" => TaskSource::Logseq,
            _ => TaskSource::Manual,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskCategory {
    Engineering,
    Research,
    Ops,
    Comms,
    Data,
    General,
}

impl TaskCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            TaskCategory::Engineering => "engineering",
            TaskCategory::Research => "research",
            TaskCategory::Ops => "ops",
            TaskCategory::Comms => "comms",
            TaskCategory::Data => "data",
            TaskCategory::General => "general",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "engineering" => TaskCategory::Engineering,
            "research" => TaskCategory::Research,
            "ops" => TaskCategory::Ops,
            "comms" => TaskCategory::Comms,
            "data" => TaskCategory::Data,
            _ => TaskCategory::General,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            TaskCategory::Engineering => "Engineering",
            TaskCategory::Research => "Research",
            TaskCategory::Ops => "Ops & Infra",
            TaskCategory::Comms => "Comms",
            TaskCategory::Data => "Data",
            TaskCategory::General => "General",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SlackOrigin {
    pub channel_id: String,
    pub channel_name: String,
    pub thread_ts: String,
    pub message_ts: String,
    pub author_id: String,
    pub author_name: String,
    pub raw_text: String,
    pub permalink: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LogseqOrigin {
    pub file_path: String,
    pub journal_date: String,
    pub line_number: usize,
    pub raw_block: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub external_id: Option<String>,
    pub title: String,
    pub description: String,
    pub source: TaskSource,
    pub slack_origin: Option<SlackOrigin>,
    pub logseq_origin: Option<LogseqOrigin>,
    pub status: TaskStatus,
    pub attention_kind: Option<AttentionKind>,
    pub attention_prompt: Option<String>,
    pub blocker: Option<String>,
    pub category: TaskCategory,
    pub session_id: Option<String>,
    pub summary: Option<String>,
    pub draft_slack_reply: Option<String>,
    pub slack_replied_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionEventKind {
    Prompt,
    Assistant,
    Reasoning,
    ToolCall,
    ToolResult,
    InterSession,
    HumanIntervention,
    System,
    Error,
}

impl SessionEventKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            SessionEventKind::Prompt => "prompt",
            SessionEventKind::Assistant => "assistant",
            SessionEventKind::Reasoning => "reasoning",
            SessionEventKind::ToolCall => "tool_call",
            SessionEventKind::ToolResult => "tool_result",
            SessionEventKind::InterSession => "inter_session",
            SessionEventKind::HumanIntervention => "human_intervention",
            SessionEventKind::System => "system",
            SessionEventKind::Error => "error",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "prompt" => SessionEventKind::Prompt,
            "assistant" => SessionEventKind::Assistant,
            "reasoning" => SessionEventKind::Reasoning,
            "tool_call" => SessionEventKind::ToolCall,
            "tool_result" => SessionEventKind::ToolResult,
            "inter_session" => SessionEventKind::InterSession,
            "human_intervention" => SessionEventKind::HumanIntervention,
            "error" => SessionEventKind::Error,
            _ => SessionEventKind::System,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionEvent {
    pub id: i64,
    pub task_id: String,
    pub session_id: String,
    pub role: String,
    pub kind: SessionEventKind,
    pub content: String,
    pub tool_name: Option<String>,
    pub tool_input: Option<String>,
    pub tool_output: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterSessionMessage {
    pub id: i64,
    pub from_task_id: String,
    pub from_session_id: String,
    pub to_task_id: String,
    pub to_session_id: String,
    pub content: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskSessionView {
    pub task: Task,
    pub events: Vec<SessionEvent>,
    pub inter_session_messages: Vec<InterSessionMessage>,
    pub is_running: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub slack_token_dir: String,
    pub slack_workspace_url: String,
    pub slack_channels: Vec<String>,
    pub slack_poll_interval_secs: u64,
    pub slack_display_name: String,
    pub logseq_journal_dir: String,
    pub logseq_filter_tags: Vec<String>,
    pub model: String,
    pub workspace_dir: String,
    pub opencode_server_url: String,
    pub max_concurrent_tasks: usize,
    pub auto_start_consumer: bool,
    pub onboarding_completed: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            slack_token_dir: "~/.config/slack".to_string(),
            slack_workspace_url: "https://slack.com".to_string(),
            slack_channels: vec![],
            slack_poll_interval_secs: 300, // 5 minutes
            slack_display_name: "You".to_string(),
            logseq_journal_dir: "~/logseq/journals".to_string(),
            logseq_filter_tags: vec!["TODO".to_string(), "NOW".to_string(), "#worker".to_string()],
            model: "opencode/claude-sonnet-5-5".to_string(),
            workspace_dir: "~/projects".to_string(),
            opencode_server_url: String::new(),
            max_concurrent_tasks: 3,
            auto_start_consumer: true,
            onboarding_completed: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DaemonStatus {
    pub server_version: String,
    pub uptime_secs: u64,
    pub slack_last_sync: Option<DateTime<Utc>>,
    pub slack_next_sync_in_secs: u64,
    pub slack_connected: bool,
    pub slack_last_error: Option<String>,
    pub logseq_last_sync: Option<DateTime<Utc>>,
    pub logseq_connected: bool,
    pub logseq_last_error: Option<String>,
    pub active_sessions: usize,
    pub total_tasks: usize,
    pub opencode_available: bool,
    pub opencode_version: Option<String>,
    pub onboarding_completed: bool,
}

// --- API Request / Response DTOs ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateTaskRequest {
    pub title: String,
    pub description: String,
    pub source: Option<TaskSource>,
    pub category: Option<TaskCategory>,
    pub auto_start: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RespondTaskRequest {
    pub action: HumanAction,
    pub instructions: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HumanAction {
    Proceed,
    CustomInstructions,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlackReplyRequest {
    pub message: String,
    pub mark_done: Option<bool>,
    #[serde(default)]
    pub confirmed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlackReplyResponse {
    pub ok: bool,
    pub channel: String,
    pub thread_ts: String,
    pub posted_ts: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionMessageRequest {
    pub message: String,
    pub from_task_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkerSignalRequest {
    pub kind: WorkerSignalKind,
    pub prompt: Option<String>,
    pub blocker: Option<String>,
    pub summary: Option<String>,
    pub draft_slack_reply: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkerSignalKind {
    NeedsPermission,
    NeedsClarification,
    Blocked,
    Completed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestSlackRequest {
    pub slack_token_dir: String,
    pub slack_workspace_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestSlackResponse {
    pub ok: bool,
    pub team: Option<String>,
    pub user: Option<String>,
    pub user_id: Option<String>,
    pub token_source: Option<String>,
    pub has_cookie: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestLogseqRequest {
    pub logseq_journal_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestLogseqResponse {
    pub ok: bool,
    pub journal_count: usize,
    pub latest_journal: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncResponse {
    pub slack_ingested: usize,
    pub logseq_ingested: usize,
    pub slack_error: Option<String>,
    pub logseq_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveSessionSummary {
    pub task_id: String,
    pub task_title: String,
    pub session_id: String,
    pub category: TaskCategory,
    pub status: TaskStatus,
    pub is_running: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerEvent {
    TaskUpdated { task: Task },
    TaskDeleted { task_id: String },
    SessionEventAdded { event: SessionEvent },
    InterSessionSent { message: InterSessionMessage },
    StatusUpdated { status: DaemonStatus },
    ConfigUpdated { config: AppConfig },
}
