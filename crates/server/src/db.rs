use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, params};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use uw_shared::*;

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

pub fn expand_tilde(path: &str) -> PathBuf {
    let trimmed = path.trim();
    if let Some(rest) = trimmed.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    } else if trimmed == "~" {
        if let Some(home) = dirs::home_dir() {
            return home;
        }
    }
    PathBuf::from(trimmed)
}

pub fn default_db_path() -> PathBuf {
    if let Ok(env_path) = std::env::var("UNIFIED_WORKER_DB") {
        return expand_tilde(&env_path);
    }
    let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("unified_worker").join("unified_worker.db")
}

impl Database {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)
            .with_context(|| format!("failed to open sqlite db at {}", path.display()))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS config (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS tasks (
                id TEXT PRIMARY KEY,
                external_id TEXT UNIQUE,
                title TEXT NOT NULL,
                description TEXT NOT NULL,
                source TEXT NOT NULL,
                slack_origin_json TEXT,
                logseq_origin_json TEXT,
                status TEXT NOT NULL,
                attention_kind TEXT,
                attention_prompt TEXT,
                blocker TEXT,
                category TEXT NOT NULL,
                session_id TEXT,
                summary TEXT,
                draft_slack_reply TEXT,
                slack_replied_at TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_tasks_status ON tasks(status);
            CREATE INDEX IF NOT EXISTS idx_tasks_updated_at ON tasks(updated_at DESC);

            CREATE TABLE IF NOT EXISTS session_events (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
                session_id TEXT NOT NULL,
                role TEXT NOT NULL,
                kind TEXT NOT NULL,
                content TEXT NOT NULL,
                tool_name TEXT,
                tool_input TEXT,
                tool_output TEXT,
                created_at TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_session_events_task ON session_events(task_id, id ASC);

            CREATE TABLE IF NOT EXISTS inter_session_messages (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                from_task_id TEXT NOT NULL,
                from_session_id TEXT NOT NULL,
                to_task_id TEXT NOT NULL,
                to_session_id TEXT NOT NULL,
                content TEXT NOT NULL,
                created_at TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_inter_session_to ON inter_session_messages(to_task_id, id ASC);
            CREATE INDEX IF NOT EXISTS idx_inter_session_from ON inter_session_messages(from_task_id, id ASC);
            ",
        )?;
        Ok(())
    }

    pub fn get_config(&self) -> Result<AppConfig> {
        let conn = self.conn.lock().unwrap();
        let val: Option<String> = conn
            .query_row(
                "SELECT value FROM config WHERE key = 'app_config'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        match val {
            Some(json) => Ok(serde_json::from_str(&json).unwrap_or_default()),
            None => Ok(AppConfig::default()),
        }
    }

    pub fn save_config(&self, cfg: &AppConfig) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let json = serde_json::to_string(cfg)?;
        conn.execute(
            "INSERT INTO config (key, value) VALUES ('app_config', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )?;
        Ok(())
    }

    pub fn task_exists_by_external_id(&self, external_id: &str) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let found: Option<String> = conn
            .query_row(
                "SELECT id FROM tasks WHERE external_id = ?1",
                params![external_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(found.is_some())
    }

    pub fn insert_task(&self, task: &Task) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let slack_json = task
            .slack_origin
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;
        let logseq_json = task
            .logseq_origin
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;
        conn.execute(
            "INSERT INTO tasks (
                id, external_id, title, description, source, slack_origin_json, logseq_origin_json,
                status, attention_kind, attention_prompt, blocker, category, session_id,
                summary, draft_slack_reply, slack_replied_at, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
            params![
                task.id,
                task.external_id,
                task.title,
                task.description,
                task.source.as_str(),
                slack_json,
                logseq_json,
                task.status.as_str(),
                task.attention_kind.map(|k| k.as_str()),
                task.attention_prompt,
                task.blocker,
                task.category.as_str(),
                task.session_id,
                task.summary,
                task.draft_slack_reply,
                task.slack_replied_at.map(|dt| dt.to_rfc3339()),
                task.created_at.to_rfc3339(),
                task.updated_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    pub fn update_task(&self, task: &Task) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let slack_json = task
            .slack_origin
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;
        let logseq_json = task
            .logseq_origin
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;
        conn.execute(
            "UPDATE tasks SET
                title = ?2,
                description = ?3,
                source = ?4,
                slack_origin_json = ?5,
                logseq_origin_json = ?6,
                status = ?7,
                attention_kind = ?8,
                attention_prompt = ?9,
                blocker = ?10,
                category = ?11,
                session_id = ?12,
                summary = ?13,
                draft_slack_reply = ?14,
                slack_replied_at = ?15,
                updated_at = ?16
             WHERE id = ?1",
            params![
                task.id,
                task.title,
                task.description,
                task.source.as_str(),
                slack_json,
                logseq_json,
                task.status.as_str(),
                task.attention_kind.map(|k| k.as_str()),
                task.attention_prompt,
                task.blocker,
                task.category.as_str(),
                task.session_id,
                task.summary,
                task.draft_slack_reply,
                task.slack_replied_at.map(|dt| dt.to_rfc3339()),
                task.updated_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    pub fn delete_task(&self, id: &str) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let rows = conn.execute("DELETE FROM tasks WHERE id = ?1", params![id])?;
        Ok(rows > 0)
    }

    pub fn get_task(&self, id: &str) -> Result<Option<Task>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT id, external_id, title, description, source, slack_origin_json, logseq_origin_json,
                    status, attention_kind, attention_prompt, blocker, category, session_id,
                    summary, draft_slack_reply, slack_replied_at, created_at, updated_at
             FROM tasks WHERE id = ?1",
            params![id],
            row_to_task,
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn list_tasks(&self) -> Result<Vec<Task>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, external_id, title, description, source, slack_origin_json, logseq_origin_json,
                    status, attention_kind, attention_prompt, blocker, category, session_id,
                    summary, draft_slack_reply, slack_replied_at, created_at, updated_at
             FROM tasks
             ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map([], row_to_task)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn list_tasks_by_status(&self, status: TaskStatus) -> Result<Vec<Task>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, external_id, title, description, source, slack_origin_json, logseq_origin_json,
                    status, attention_kind, attention_prompt, blocker, category, session_id,
                    summary, draft_slack_reply, slack_replied_at, created_at, updated_at
             FROM tasks WHERE status = ?1
             ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map(params![status.as_str()], row_to_task)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn add_session_event(
        &self,
        task_id: &str,
        session_id: &str,
        role: &str,
        kind: SessionEventKind,
        content: &str,
        tool_name: Option<&str>,
        tool_input: Option<&str>,
        tool_output: Option<&str>,
    ) -> Result<SessionEvent> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now();
        conn.execute(
            "INSERT INTO session_events (
                task_id, session_id, role, kind, content, tool_name, tool_input, tool_output, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                task_id,
                session_id,
                role,
                kind.as_str(),
                content,
                tool_name,
                tool_input,
                tool_output,
                now.to_rfc3339(),
            ],
        )?;
        let id = conn.last_insert_rowid();
        Ok(SessionEvent {
            id,
            task_id: task_id.to_string(),
            session_id: session_id.to_string(),
            role: role.to_string(),
            kind,
            content: content.to_string(),
            tool_name: tool_name.map(str::to_string),
            tool_input: tool_input.map(str::to_string),
            tool_output: tool_output.map(str::to_string),
            created_at: now,
        })
    }

    pub fn list_session_events(&self, task_id: &str) -> Result<Vec<SessionEvent>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, task_id, session_id, role, kind, content, tool_name, tool_input, tool_output, created_at
             FROM session_events
             WHERE task_id = ?1
             ORDER BY id ASC",
        )?;
        let rows = stmt.query_map(params![task_id], |row| {
            let kind_str: String = row.get(4)?;
            let created_str: String = row.get(9)?;
            Ok(SessionEvent {
                id: row.get(0)?,
                task_id: row.get(1)?,
                session_id: row.get(2)?,
                role: row.get(3)?,
                kind: SessionEventKind::from_str_lossy(&kind_str),
                content: row.get(5)?,
                tool_name: row.get(6)?,
                tool_input: row.get(7)?,
                tool_output: row.get(8)?,
                created_at: parse_dt(&created_str),
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn add_inter_session_message(
        &self,
        from_task_id: &str,
        from_session_id: &str,
        to_task_id: &str,
        to_session_id: &str,
        content: &str,
    ) -> Result<InterSessionMessage> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now();
        conn.execute(
            "INSERT INTO inter_session_messages (
                from_task_id, from_session_id, to_task_id, to_session_id, content, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                from_task_id,
                from_session_id,
                to_task_id,
                to_session_id,
                content,
                now.to_rfc3339(),
            ],
        )?;
        let id = conn.last_insert_rowid();
        Ok(InterSessionMessage {
            id,
            from_task_id: from_task_id.to_string(),
            from_session_id: from_session_id.to_string(),
            to_task_id: to_task_id.to_string(),
            to_session_id: to_session_id.to_string(),
            content: content.to_string(),
            created_at: now,
        })
    }

    pub fn list_inter_session_messages(&self, task_id: &str) -> Result<Vec<InterSessionMessage>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, from_task_id, from_session_id, to_task_id, to_session_id, content, created_at
             FROM inter_session_messages
             WHERE from_task_id = ?1 OR to_task_id = ?1
             ORDER BY id ASC",
        )?;
        let rows = stmt.query_map(params![task_id], |row| {
            let created_str: String = row.get(6)?;
            Ok(InterSessionMessage {
                id: row.get(0)?,
                from_task_id: row.get(1)?,
                from_session_id: row.get(2)?,
                to_task_id: row.get(3)?,
                to_session_id: row.get(4)?,
                content: row.get(5)?,
                created_at: parse_dt(&created_str),
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }
}

fn parse_dt(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now())
}

fn row_to_task(row: &rusqlite::Row<'_>) -> rusqlite::Result<Task> {
    let source_str: String = row.get(4)?;
    let slack_json: Option<String> = row.get(5)?;
    let logseq_json: Option<String> = row.get(6)?;
    let status_str: String = row.get(7)?;
    let attention_str: Option<String> = row.get(8)?;
    let category_str: String = row.get(11)?;
    let slack_replied_str: Option<String> = row.get(15)?;
    let created_str: String = row.get(16)?;
    let updated_str: String = row.get(17)?;

    Ok(Task {
        id: row.get(0)?,
        external_id: row.get(1)?,
        title: row.get(2)?,
        description: row.get(3)?,
        source: TaskSource::from_str_lossy(&source_str),
        slack_origin: slack_json.and_then(|j| serde_json::from_str(&j).ok()),
        logseq_origin: logseq_json.and_then(|j| serde_json::from_str(&j).ok()),
        status: TaskStatus::from_str_lossy(&status_str),
        attention_kind: AttentionKind::from_str_opt(attention_str.as_deref()),
        attention_prompt: row.get(9)?,
        blocker: row.get(10)?,
        category: TaskCategory::from_str_lossy(&category_str),
        session_id: row.get(12)?,
        summary: row.get(13)?,
        draft_slack_reply: row.get(14)?,
        slack_replied_at: slack_replied_str.as_deref().map(parse_dt),
        created_at: parse_dt(&created_str),
        updated_at: parse_dt(&updated_str),
    })
}
