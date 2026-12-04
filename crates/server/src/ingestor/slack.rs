use crate::consumer::classifier::classify_task;
use crate::db::{Database, expand_tilde};
use anyhow::{Context, Result, anyhow};
use chrono::Utc;
use reqwest::Client;
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use tracing::{info, warn};
use uuid::Uuid;
use uw_shared::*;

#[derive(Debug, Clone)]
pub struct SlackCredentials {
    pub xoxc_token: String,
    pub d_cookie: Option<String>,
    pub workspace_url: String,
    pub source_file: String,
}

/// Loads `xoxc-...` token (and optional `xoxd-...` `d` cookie) from a directory or file path.
/// Supports:
/// - JSON files (`slack.json`, `auth.json`, `credentials.json`, `config.json`, `tokens.json`)
/// - Raw token/cookie files (`xoxc`, `token`, `slack_token`, `cookie`, `xoxd`, `d_cookie`, `d`)
/// - `.env` / key=value files (`SLACK_TOKEN=xoxc-...`, `SLACK_COOKIE=xoxd-...`)
/// - Direct file path pointing straight to any of the above.
pub fn load_slack_credentials(dir_or_file: &str, workspace_fallback: &str) -> Result<SlackCredentials> {
    let path = expand_tilde(dir_or_file);
    if !path.exists() {
        return Err(anyhow!(
            "Slack token path does not exist: {}",
            path.display()
        ));
    }

    let mut xoxc: Option<String> = None;
    let mut xoxd: Option<String> = None;
    let mut workspace: Option<String> = None;
    let mut source_file = path.display().to_string();

    let candidates: Vec<std::path::PathBuf> = if path.is_file() {
        vec![path.clone()]
    } else {
        let mut files = Vec::new();
        let preferred = [
            "slack.json",
            "auth.json",
            "credentials.json",
            "tokens.json",
            "config.json",
            "xoxc",
            "xoxc.txt",
            "token",
            "token.txt",
            "slack_token",
            "cookie",
            "cookie.txt",
            "xoxd",
            "xoxd.txt",
            "d_cookie",
            "d",
            ".env",
        ];
        for name in preferred {
            let p = path.join(name);
            if p.is_file() {
                files.push(p);
            }
        }
        // Also scan any small text/json files in the top-level directory as fallback
        if let Ok(entries) = fs::read_dir(&path) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() && !files.contains(&p) {
                    if let Ok(meta) = p.metadata() {
                        if meta.len() < 64 * 1024 {
                            files.push(p);
                        }
                    }
                }
            }
        }
        files
    };

    for file in candidates {
        let Ok(content) = fs::read_to_string(&file) else {
            continue;
        };
        let trimmed = content.trim();
        if trimmed.is_empty() {
            continue;
        }

        // 1. Try JSON parsing
        if trimmed.starts_with('{') {
            if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
                if xoxc.is_none() {
                    if let Some(t) = find_json_token(&val, &["xoxc", "token", "slack_token", "xoxc_token", "api_token"]) {
                        xoxc = Some(t);
                        source_file = file.display().to_string();
                    }
                }
                if xoxd.is_none() {
                    if let Some(c) = find_json_token(&val, &["xoxd", "cookie", "d", "d_cookie", "slack_cookie"]) {
                        xoxd = Some(normalize_d_cookie(&c));
                    }
                }
                if workspace.is_none() {
                    if let Some(w) = find_json_string(&val, &["workspace", "workspace_url", "url", "team_url"]) {
                        workspace = Some(w);
                    }
                }
                continue;
            }
        }

        // 2. Scan lines for xoxc- / xoxd- tokens or key=value pairs
        for line in trimmed.lines() {
            let l = line.trim();
            if l.is_empty() || l.starts_with('#') {
                continue;
            }
            if xoxc.is_none() {
                if let Some(tok) = extract_prefixed_token(l, "xoxc-") {
                    xoxc = Some(tok);
                    source_file = file.display().to_string();
                }
            }
            if xoxd.is_none() {
                if let Some(tok) = extract_prefixed_token(l, "xoxd-") {
                    xoxd = Some(normalize_d_cookie(&tok));
                } else if l.starts_with("d=") || l.contains("SLACK_COOKIE=") {
                    if let Some((_, val)) = l.split_once('=') {
                        let cleaned = val.trim().trim_matches('"').trim_matches('\'');
                        if !cleaned.is_empty() {
                            xoxd = Some(normalize_d_cookie(cleaned));
                        }
                    }
                }
            }
            if workspace.is_none() && (l.starts_with("SLACK_WORKSPACE=") || l.starts_with("WORKSPACE_URL=")) {
                if let Some((_, val)) = l.split_once('=') {
                    let cleaned = val.trim().trim_matches('"').trim_matches('\'');
                    if !cleaned.is_empty() {
                        workspace = Some(cleaned.to_string());
                    }
                }
            }
        }
    }

    let xoxc_token = xoxc.ok_or_else(|| {
        anyhow!(
            "No xoxc-... token found in {}. Place an xoxc token (and optional xoxd cookie) in slack.json, xoxc/cookie files, or .env",
            path.display()
        )
    })?;

    let ws = workspace
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            if workspace_fallback.trim().is_empty() {
                None
            } else {
                Some(workspace_fallback.trim().to_string())
            }
        })
        .unwrap_or_else(|| "https://slack.com".to_string());

    Ok(SlackCredentials {
        xoxc_token,
        d_cookie: xoxd,
        workspace_url: ws.trim_end_matches('/').to_string(),
        source_file,
    })
}

fn find_json_token(val: &Value, keys: &[&str]) -> Option<String> {
    for key in keys {
        if let Some(s) = val.get(*key).and_then(|v| v.as_str()) {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn find_json_string(val: &Value, keys: &[&str]) -> Option<String> {
    find_json_token(val, keys)
}

fn extract_prefixed_token(line: &str, prefix: &str) -> Option<String> {
    let start = line.find(prefix)?;
    let rest = &line[start..];
    let token: String = rest
        .chars()
        .take_while(|c| !c.is_whitespace() && *c != '"' && *c != '\'' && *c != ';' && *c != ',')
        .collect();
    if token.len() > prefix.len() + 6 {
        Some(token)
    } else {
        None
    }
}

fn normalize_d_cookie(raw: &str) -> String {
    let s = raw.trim().trim_start_matches("d=").trim_end_matches(';');
    s.to_string()
}

pub struct SlackClient {
    http: Client,
    creds: SlackCredentials,
}

impl SlackClient {
    pub fn new(creds: SlackCredentials) -> Result<Self> {
        let http = Client::builder()
            .user_agent("unified-worker/0.1 (Mozilla/5.0)")
            .build()?;
        Ok(Self { http, creds })
    }

    fn api_url(&self, method: &str) -> String {
        let base = if self.creds.workspace_url.contains("slack.com") {
            self.creds.workspace_url.as_str()
        } else {
            "https://slack.com"
        };
        format!("{base}/api/{method}")
    }

    fn build_request(&self, builder: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        let mut req = builder.bearer_auth(&self.creds.xoxc_token);
        if let Some(ref d) = self.creds.d_cookie {
            req = req.header("Cookie", format!("d={d}"));
        }
        req
    }

    pub async fn auth_test(&self) -> Result<AuthTestResult> {
        let resp = self
            .build_request(self.http.post(self.api_url("auth.test")))
            .send()
            .await
            .context("failed to call Slack auth.test")?;
        let val: Value = resp.json().await?;
        let ok = val.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
        if !ok {
            let err = val
                .get("error")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown_error");
            return Err(anyhow!("Slack auth.test failed: {err}"));
        }
        Ok(AuthTestResult {
            team: val.get("team").and_then(|v| v.as_str()).map(str::to_string),
            user: val.get("user").and_then(|v| v.as_str()).map(str::to_string),
            user_id: val
                .get("user_id")
                .and_then(|v| v.as_str())
                .map(str::to_string),
        })
    }

    pub async fn post_thread_reply(
        &self,
        channel: &str,
        thread_ts: &str,
        text: &str,
    ) -> Result<String> {
        let payload = serde_json::json!({
            "channel": channel,
            "thread_ts": thread_ts,
            "text": text,
            "mrkdwn": true,
            "unfurl_links": false,
        });
        let resp = self
            .build_request(self.http.post(self.api_url("chat.postMessage")).json(&payload))
            .send()
            .await
            .context("failed to call Slack chat.postMessage")?;
        let val: Value = resp.json().await?;
        let ok = val.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
        if !ok {
            let err = val
                .get("error")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown_error");
            return Err(anyhow!("Slack chat.postMessage failed: {err}"));
        }
        Ok(val
            .get("ts")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string())
    }

    async fn list_channels(&self, filter_channels: &[String]) -> Result<Vec<SlackChannel>> {
        let resp = self
            .build_request(self.http.get(self.api_url("users.conversations")).query(&[
                ("types", "public_channel,private_channel,im,mpim"),
                ("exclude_archived", "true"),
                ("limit", "100"),
            ]))
            .send()
            .await?;
        let val: Value = resp.json().await?;
        let ok = val.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
        if !ok {
            let err = val
                .get("error")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown_error");
            return Err(anyhow!("Slack users.conversations failed: {err}"));
        }
        let channels: Vec<SlackChannel> = val
            .get("channels")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();

        if filter_channels.is_empty() {
            return Ok(channels);
        }
        let filters: Vec<String> = filter_channels
            .iter()
            .map(|c| c.trim().trim_start_matches('#').to_lowercase())
            .filter(|c| !c.is_empty())
            .collect();
        if filters.is_empty() {
            return Ok(channels);
        }
        Ok(channels
            .into_iter()
            .filter(|ch| {
                let id_l = ch.id.to_lowercase();
                let name_l = ch.name.clone().unwrap_or_default().to_lowercase();
                filters.iter().any(|f| f == &id_l || f == &name_l)
            })
            .collect())
    }

    async fn fetch_history(&self, channel_id: &str, oldest: &str) -> Result<Vec<SlackMessage>> {
        let resp = self
            .build_request(self.http.get(self.api_url("conversations.history")).query(&[
                ("channel", channel_id),
                ("oldest", oldest),
                ("limit", "25"),
            ]))
            .send()
            .await?;
        let val: Value = resp.json().await?;
        if !val.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
            return Ok(vec![]);
        }
        Ok(val
            .get("messages")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default())
    }

    async fn resolve_user_name(&self, user_id: &str, cache: &mut HashMap<String, String>) -> String {
        if let Some(name) = cache.get(user_id) {
            return name.clone();
        }
        let Ok(resp) = self
            .build_request(
                self.http
                    .get(self.api_url("users.info"))
                    .query(&[("user", user_id)]),
            )
            .send()
            .await
        else {
            return user_id.to_string();
        };
        if let Ok(val) = resp.json::<Value>().await {
            if let Some(name) = val
                .pointer("/user/profile/display_name")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    val.pointer("/user/real_name")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                })
                .or_else(|| val.pointer("/user/name").and_then(|v| v.as_str()))
            {
                cache.insert(user_id.to_string(), name.to_string());
                return name.to_string();
            }
        }
        user_id.to_string()
    }
}

#[derive(Debug, Clone)]
pub struct AuthTestResult {
    pub team: Option<String>,
    pub user: Option<String>,
    pub user_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SlackChannel {
    id: String,
    name: Option<String>,
    #[serde(default)]
    is_im: bool,
    user: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SlackMessage {
    ts: String,
    thread_ts: Option<String>,
    user: Option<String>,
    text: Option<String>,
    subtype: Option<String>,
    bot_id: Option<String>,
}

/// Polls Slack for new tasks (mentions, DMs, or watched channel requests) and inserts unseen tasks into SQLite.
pub async fn poll_slack_into_db(cfg: &AppConfig, db: &Database) -> Result<Vec<Task>> {
    let creds = load_slack_credentials(&cfg.slack_token_dir, &cfg.slack_workspace_url)?;
    let client = SlackClient::new(creds.clone())?;
    let auth = client.auth_test().await?;
    let my_user_id = auth.user_id.clone().unwrap_or_default();
    let mention_tag = format!("<@{my_user_id}>");

    let channels = client.list_channels(&cfg.slack_channels).await?;
    // Look back 24 hours so restarted daemons catch recent requests without flooding old history
    let oldest = (Utc::now().timestamp() - 86_400).to_string();
    let mut user_cache: HashMap<String, String> = HashMap::new();
    let mut created = Vec::new();

    for ch in channels.into_iter().take(30) {
        let messages = match client.fetch_history(&ch.id, &oldest).await {
            Ok(m) => m,
            Err(e) => {
                warn!("Slack history fetch failed for {}: {e}", ch.id);
                continue;
            }
        };

        let ch_name = if ch.is_im {
            if let Some(ref uid) = ch.user {
                format!("DM (@{})", client.resolve_user_name(uid, &mut user_cache).await)
            } else {
                "DM".to_string()
            }
        } else {
            ch.name.clone().unwrap_or_else(|| ch.id.clone())
        };

        for msg in messages {
            // Skip system subtypes, bots, and self messages
            if msg.subtype.is_some() || msg.bot_id.is_some() {
                continue;
            }
            let Some(ref author_id) = msg.user else {
                continue;
            };
            if author_id == &my_user_id {
                continue;
            }
            let text = msg.text.clone().unwrap_or_default().trim().to_string();
            if text.is_empty() {
                continue;
            }

            // Determine whether this message is an actionable task request for us:
            // - Direct message (IM), OR
            // - Explicitly mentions our user_id, OR
            // - Channel is explicitly in watched slack_channels and looks like a request/task
            let is_relevant = ch.is_im
                || (!my_user_id.is_empty() && text.contains(&mention_tag))
                || (!cfg.slack_channels.is_empty() && looks_like_actionable_request(&text));

            if !is_relevant {
                continue;
            }

            let external_id = format!("slack:{}:{}", ch.id, msg.ts);
            if db.task_exists_by_external_id(&external_id)? {
                continue;
            }

            let author_name = client.resolve_user_name(author_id, &mut user_cache).await;
            let cleaned = text.replace(&mention_tag, "").trim().to_string();
            let title = derive_title(&cleaned);
            let category = classify_task(&title, &cleaned);
            let thread_ts = msg.thread_ts.clone().unwrap_or_else(|| msg.ts.clone());
            let ts_compact = msg.ts.replace('.', "");
            let permalink = Some(format!(
                "{}/archives/{}/p{}",
                creds.workspace_url, ch.id, ts_compact
            ));

            let now = Utc::now();
            let task = Task {
                id: format!("tsk_{}", &Uuid::new_v4().simple().to_string()[..8]),
                external_id: Some(external_id),
                title,
                description: cleaned.clone(),
                source: TaskSource::Slack,
                slack_origin: Some(SlackOrigin {
                    channel_id: ch.id.clone(),
                    channel_name: ch_name.clone(),
                    thread_ts,
                    message_ts: msg.ts.clone(),
                    author_id: author_id.clone(),
                    author_name,
                    raw_text: text,
                    permalink,
                }),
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

            db.insert_task(&task)?;
            info!("Ingested Slack task {} from #{}", task.id, ch_name);
            created.push(task);
        }
    }

    Ok(created)
}

fn looks_like_actionable_request(text: &str) -> bool {
    let lower = text.to_lowercase();
    let triggers = [
        "can you",
        "could you",
        "please",
        "need to",
        "todo",
        "fix ",
        "check ",
        "investigate",
        "deploy",
        "review",
        "update",
        "create",
        "build",
        "help with",
        "?",
    ];
    text.len() >= 12 && triggers.iter().any(|t| lower.contains(t))
}

fn derive_title(text: &str) -> String {
    let first_line = text.lines().next().unwrap_or(text).trim();
    let trimmed: String = first_line.chars().take(84).collect();
    if first_line.chars().count() > 84 {
        format!("{trimmed}…")
    } else if trimmed.is_empty() {
        "Slack request".to_string()
    } else {
        trimmed
    }
}

pub async fn test_slack_connection(
    token_dir: &str,
    workspace_url: Option<&str>,
) -> TestSlackResponse {
    let ws = workspace_url.unwrap_or("https://slack.com");
    let creds = match load_slack_credentials(token_dir, ws) {
        Ok(c) => c,
        Err(e) => {
            return TestSlackResponse {
                ok: false,
                team: None,
                user: None,
                user_id: None,
                token_source: None,
                has_cookie: false,
                message: e.to_string(),
            };
        }
    };

    let has_cookie = creds.d_cookie.is_some();
    let token_source = Some(creds.source_file.clone());
    match SlackClient::new(creds) {
        Ok(client) => match client.auth_test().await {
            Ok(auth) => TestSlackResponse {
                ok: true,
                team: auth.team.clone(),
                user: auth.user.clone(),
                user_id: auth.user_id,
                token_source,
                has_cookie,
                message: format!(
                    "Connected to {} as @{}",
                    auth.team.as_deref().unwrap_or("Slack"),
                    auth.user.as_deref().unwrap_or("user")
                ),
            },
            Err(e) => TestSlackResponse {
                ok: false,
                team: None,
                user: None,
                user_id: None,
                token_source,
                has_cookie,
                message: if !has_cookie {
                    format!("{e} (hint: xoxc tokens usually also require a `d` xoxd-... cookie in the same directory)")
                } else {
                    e.to_string()
                },
            },
        },
        Err(e) => TestSlackResponse {
            ok: false,
            team: None,
            user: None,
            user_id: None,
            token_source,
            has_cookie,
            message: e.to_string(),
        },
    }
}

#[allow(dead_code)]
fn _path_helper(p: &Path) -> bool {
    p.exists()
}
