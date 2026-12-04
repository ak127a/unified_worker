use crate::consumer::classifier::category_playbook;
use crate::db::expand_tilde;
use crate::state::AppState;
use anyhow::Result;
use chrono::Utc;
use serde::Deserialize;
use serde_json::Value;
use std::path::PathBuf;
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tracing::{error, info, warn};
use uw_shared::*;

/// Resolves the `opencode` executable across Linux and macOS (including non-login `launchd` shells
/// where `~/.opencode/bin` or `/opt/homebrew/bin` may not be in PATH).
pub fn resolve_opencode_bin() -> PathBuf {
    if let Ok(explicit) = std::env::var("OPENCODE_BIN") {
        let p = expand_tilde(&explicit);
        if p.is_file() {
            return p;
        }
    }

    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(home) = dirs::home_dir() {
        candidates.push(home.join(".opencode").join("bin").join("opencode"));
        candidates.push(home.join(".local").join("bin").join("opencode"));
        candidates.push(home.join(".cargo").join("bin").join("opencode"));
    }
    candidates.push(PathBuf::from("/opt/homebrew/bin/opencode"));
    candidates.push(PathBuf::from("/usr/local/bin/opencode"));
    candidates.push(PathBuf::from("/usr/bin/opencode"));

    for c in candidates {
        if c.is_file() {
            return c;
        }
    }
    PathBuf::from("opencode")
}

/// Builds an augmented PATH string so OpenCode and internal CLIs (brew, cargo, uv, node, etc.)
/// remain discoverable when the server runs under macOS `launchd` or Linux `systemd`.
fn augmented_path_env() -> String {
    let mut entries: Vec<String> = Vec::new();
    if let Some(home) = dirs::home_dir() {
        for sub in [".opencode/bin", ".local/bin", ".cargo/bin", ".bun/bin"] {
            let p = home.join(sub);
            if p.is_dir() {
                entries.push(p.display().to_string());
            }
        }
    }
    for sys in ["/opt/homebrew/bin", "/opt/homebrew/sbin", "/usr/local/bin", "/usr/bin", "/bin"] {
        if std::path::Path::new(sys).is_dir() {
            entries.push(sys.to_string());
        }
    }
    if let Ok(existing) = std::env::var("PATH") {
        for part in existing.split(':') {
            if !part.is_empty() && !entries.iter().any(|e| e == part) {
                entries.push(part.to_string());
            }
        }
    }
    entries.join(":")
}

pub async fn detect_opencode() -> (bool, Option<String>) {
    let bin = resolve_opencode_bin();
    match Command::new(&bin)
        .env("PATH", augmented_path_env())
        .arg("--version")
        .output()
        .await
    {
        Ok(out) if out.status.success() => {
            let ver = String::from_utf8_lossy(&out.stdout).trim().to_string();
            (true, if ver.is_empty() { None } else { Some(ver) })
        }
        _ => (false, None),
    }
}

pub async fn list_opencode_models() -> Vec<String> {
    let bin = resolve_opencode_bin();
    if let Ok(out) = Command::new(&bin)
        .env("PATH", augmented_path_env())
        .arg("models")
        .output()
        .await
    {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            let models: Vec<String> = text
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && l.contains('/'))
                .map(str::to_string)
                .collect();
            if !models.is_empty() {
                return models;
            }
        }
    }
    vec![
        "opencode/claude-sonnet-5-5".into(),
        "opencode/claude-opus-5-5".into(),
        "opencode/gemini-4-neon".into(),
        "opencode/gpt-5.5".into(),
        "opencode/deepseek-v4-pro".into(),
    ]
}

/// Builds the full structured prompt for an OpenCode session, including category instructions,
/// inter-session communication tools, and human-intervention signaling rules.
fn build_initial_prompt(task: &Task, server_url: &str) -> String {
    let source_ctx = match (&task.slack_origin, &task.logseq_origin) {
        (Some(s), _) => format!(
            "Source: Slack channel #{} (requested by @{}, thread_ts: {})",
            s.channel_name, s.author_name, s.thread_ts
        ),
        (_, Some(l)) => format!(
            "Source: Logseq daily journal {} ({} line {})",
            l.journal_date, l.file_path, l.line_number
        ),
        _ => "Source: Manual task".to_string(),
    };

    let playbook = category_playbook(task.category);

    format!(
        r#"You are an autonomous Unified Worker agent running inside a dedicated OpenCode session for task `{task_id}`.

{playbook}

## Task Details
- **Title**: {title}
- **{source_ctx}**
- **Description**:
{description}

## Inter-Session Communication (Talk to Other Task Sessions)
You can inspect and communicate with other active task sessions via the local Unified Worker daemon:
- List active sessions: `curl -s {server_url}/api/sessions`
- Send a message to another task session:
  `curl -s -X POST {server_url}/api/sessions/<target_task_id>/message -H "Content-Type: application/json" -d '{{"from_task_id":"{task_id}","message":"..."}}'`

## Human Intervention & Completion Protocol
Whenever you need human permission (before modifying sensitive files, deploying, making irreversible changes, or choosing between approaches), OR hit a blocker, OR finish the task, include a single JSON block at the end of your final response wrapped in `[WORKER_SIGNAL]` and `[/WORKER_SIGNAL]`:

1. If you need permission or confirmation (e.g. Proceed vs Custom instructions):
[WORKER_SIGNAL]
{{"kind":"needs_permission","prompt":"Clear concise explanation of the proposed change or decision needed from the human","blocker":"Short label of what is waiting"}}
[/WORKER_SIGNAL]

2. If you need clarification or hit a blocker:
[WORKER_SIGNAL]
{{"kind":"needs_clarification","prompt":"Specific question for the human","blocker":"What is blocking progress"}}
[/WORKER_SIGNAL]

3. When the task is complete:
[WORKER_SIGNAL]
{{"kind":"completed","summary":"Concise summary of what was accomplished and verified","draft_slack_reply":"Short, natural reply written in first person as if the user personally typed it in Slack (no AI boilerplate, no emojis unless truly natural, no bulleted executive summary, no sign-offs like 'Handled via...'). Keep it casual, direct, and 1-3 sentences."}}
[/WORKER_SIGNAL]

IMPORTANT RULES FOR `draft_slack_reply`:
- Write as the human user themselves replying casually to a coworker in a Slack thread ("hey @name, checked this — ...", "just pushed a fix for ...", "looked into this and ...").
- NEVER sound like a bot or assistant. Do NOT use checkmarks/rocket emojis, formal headers like "*Root cause found*", or any "Handled via..." / "Automated by..." footer.
- Keep it concise, specific, and natural (1-3 short sentences, using inline `code` only for real filenames/PRs/numbers).

Begin working on the task now using any local tools/CLIs required."#,
        task_id = task.id,
        playbook = playbook,
        title = task.title,
        source_ctx = source_ctx,
        description = task.description,
        server_url = server_url,
    )
}

/// Spawns a background tokio task to execute or resume an OpenCode session for `task_id`.
pub fn dispatch_task_execution(
    state: AppState,
    task_id: String,
    followup_prompt: Option<String>,
) {
    tokio::spawn(async move {
        if let Err(e) = run_task_session(state.clone(), &task_id, followup_prompt).await {
            error!("Task execution error for {}: {e}", task_id);
            if let Ok(Some(mut task)) = state.db.get_task(&task_id) {
                task.status = TaskStatus::NeedsAttention;
                task.attention_kind = Some(AttentionKind::Blocker);
                task.blocker = Some(format!("OpenCode execution error: {e}"));
                task.attention_prompt = Some(format!(
                    "The OpenCode session encountered an error:\n\n{e}\n\nClick Proceed to retry, or provide custom instructions."
                ));
                task.updated_at = Utc::now();
                let _ = state.db.update_task(&task);
                state.broadcast(ServerEvent::TaskUpdated { task });
            }
        }
        state.mark_task_stopped(&task_id).await;
        state.broadcast_status().await;
    });
}

async fn run_task_session(
    state: AppState,
    task_id: &str,
    followup_prompt: Option<String>,
) -> Result<()> {
    let Some(mut task) = state.db.get_task(task_id)? else {
        return Ok(());
    };
    let cfg = state.db.get_config()?;

    // Transition task to InProgress
    task.status = TaskStatus::InProgress;
    task.attention_kind = None;
    task.attention_prompt = None;
    task.blocker = None;
    task.updated_at = Utc::now();
    state.db.update_task(&task)?;
    state.broadcast(ServerEvent::TaskUpdated { task: task.clone() });

    let session_label = task
        .session_id
        .clone()
        .unwrap_or_else(|| format!("pending_{}", task.id));

    let prompt_text = match &followup_prompt {
        Some(f) => f.clone(),
        None => build_initial_prompt(&task, &state.server_url),
    };

    // Record prompt event in transcript
    let prompt_kind = if followup_prompt.is_some() {
        SessionEventKind::HumanIntervention
    } else {
        SessionEventKind::Prompt
    };
    let ev = state.db.add_session_event(
        task_id,
        &session_label,
        "user",
        prompt_kind,
        followup_prompt
            .as_deref()
            .unwrap_or(&format!("Started {} task: {}", task.category.label(), task.title)),
        None,
        None,
        None,
    )?;
    state.broadcast(ServerEvent::SessionEventAdded { event: ev });

    let workspace = expand_tilde(&cfg.workspace_dir);
    let mut cmd = Command::new(resolve_opencode_bin());
    cmd.env("PATH", augmented_path_env())
        .arg("run")
        .arg("--format")
        .arg("json")
        .arg("--title")
        .arg(format!("{}: {}", task.id, task.title));

    if !cfg.model.trim().is_empty() {
        cmd.arg("--model").arg(cfg.model.trim());
    }
    if !cfg.opencode_server_url.trim().is_empty() {
        cmd.arg("--server").arg(cfg.opencode_server_url.trim());
    }
    if let Some(ref existing_sid) = task.session_id {
        if existing_sid.starts_with("ses_") {
            cmd.arg("--session").arg(existing_sid);
        }
    }
    cmd.arg(&prompt_text);

    if workspace.is_dir() {
        cmd.current_dir(&workspace);
    }

    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let err_ev = state.db.add_session_event(
                task_id,
                &session_label,
                "system",
                SessionEventKind::Error,
                &format!("Failed to launch `opencode`: {e}"),
                None,
                None,
                None,
            )?;
            state.broadcast(ServerEvent::SessionEventAdded { event: err_ev });
            return Err(e.into());
        }
    };

    let pid = child.id();
    let (abort_tx, mut abort_rx) = tokio::sync::oneshot::channel::<()>();
    state.mark_task_running(task_id, pid, abort_tx).await;
    state.broadcast_status().await;

    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");

    let mut stdout_reader = BufReader::new(stdout).lines();
    let mut stderr_reader = BufReader::new(stderr).lines();

    let mut accumulated_text = String::new();
    let mut captured_session_id = task.session_id.clone();
    let mut detected_permission_prompt: Option<String> = None;
    let mut was_aborted = false;

    let state_err = state.clone();
    let task_id_err = task_id.to_string();
    let sid_err = session_label.clone();
    let stderr_handle = tokio::spawn(async move {
        let mut errs = Vec::new();
        while let Ok(Some(line)) = stderr_reader.next_line().await {
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                errs.push(trimmed.to_string());
                if trimmed.to_lowercase().contains("error") || trimmed.to_lowercase().contains("fatal") {
                    if let Ok(ev) = state_err.db.add_session_event(
                        &task_id_err,
                        &sid_err,
                        "system",
                        SessionEventKind::Error,
                        trimmed,
                        None,
                        None,
                        None,
                    ) {
                        state_err.broadcast(ServerEvent::SessionEventAdded { event: ev });
                    }
                }
            }
        }
        errs.join("\n")
    });

    loop {
        tokio::select! {
            _ = &mut abort_rx => {
                was_aborted = true;
                let _ = child.kill().await;
                break;
            }
            line_res = stdout_reader.next_line() => {
                match line_res {
                    Ok(Some(line)) => {
                        let trimmed = line.trim();
                        if trimmed.is_empty() {
                            continue;
                        }
                        process_opencode_json_line(
                            &state,
                            task_id,
                            trimmed,
                            &mut captured_session_id,
                            &mut accumulated_text,
                            &mut detected_permission_prompt,
                        );
                    }
                    Ok(None) => break,
                    Err(e) => {
                        warn!("Error reading opencode stdout: {e}");
                        break;
                    }
                }
            }
        }
    }

    let exit_status = child.wait().await;
    let stderr_output = stderr_handle.await.unwrap_or_default();

    // Reload task in case worker already signaled via HTTP API
    let Some(mut latest) = state.db.get_task(task_id)? else {
        return Ok(());
    };
    if let Some(ref sid) = captured_session_id {
        latest.session_id = Some(sid.clone());
    }

    if was_aborted {
        latest.status = TaskStatus::NeedsAttention;
        latest.attention_kind = Some(AttentionKind::Blocker);
        latest.blocker = Some("Session paused by operator".to_string());
        latest.attention_prompt = Some(
            "You aborted the active run. Click Proceed to resume, or provide new instructions."
                .to_string(),
        );
        latest.updated_at = Utc::now();
        state.db.update_task(&latest)?;
        state.broadcast(ServerEvent::TaskUpdated { task: latest });
        return Ok(());
    }

    // If the task is still InProgress (i.e. worker didn't already call /worker-signal), inspect output!
    if latest.status == TaskStatus::InProgress {
        if let Some(signal) = parse_worker_signal(&accumulated_text) {
            apply_worker_signal(&mut latest, signal);
        } else if let Some(perm) = detected_permission_prompt {
            latest.status = TaskStatus::NeedsAttention;
            latest.attention_kind = Some(AttentionKind::Permission);
            latest.blocker = Some("Permission required by OpenCode".to_string());
            latest.attention_prompt = Some(perm);
        } else {
            let success = exit_status.as_ref().map(|s| s.success()).unwrap_or(false);
            if !success && accumulated_text.trim().is_empty() {
                latest.status = TaskStatus::NeedsAttention;
                latest.attention_kind = Some(AttentionKind::Blocker);
                latest.blocker = Some("OpenCode exited with an error".to_string());
                latest.attention_prompt = Some(format!(
                    "OpenCode process exited unsuccessfully.\n\n{}",
                    if stderr_output.is_empty() {
                        "No stderr output captured.".to_string()
                    } else {
                        stderr_output
                    }
                ));
            } else {
                // Completed! Route to NEEDS ATTENTION -> CompletedReview as shown in architecture diagram
                let clean_summary = strip_signal_block(&accumulated_text);
                let summary = if clean_summary.is_empty() {
                    "Task completed by OpenCode session.".to_string()
                } else {
                    truncate_str(&clean_summary, 900)
                };
                latest.status = TaskStatus::NeedsAttention;
                latest.attention_kind = Some(AttentionKind::CompletedReview);
                latest.summary = Some(summary.clone());
                latest.attention_prompt = Some(
                    "Worker completed this task. Review the summary and send the Slack thread update when ready."
                        .to_string(),
                );
                if latest.draft_slack_reply.is_none() {
                    latest.draft_slack_reply = Some(build_default_slack_reply(&latest, &summary));
                }
            }
        }
        latest.updated_at = Utc::now();
        state.db.update_task(&latest)?;
        state.broadcast(ServerEvent::TaskUpdated { task: latest });
    }

    info!("OpenCode session finished for task {}", task_id);
    Ok(())
}

fn process_opencode_json_line(
    state: &AppState,
    task_id: &str,
    line: &str,
    captured_session_id: &mut Option<String>,
    accumulated_text: &mut String,
    detected_permission_prompt: &mut Option<String>,
) {
    let Ok(val) = serde_json::from_str::<Value>(line) else {
        // Non-JSON plain text fallback
        accumulated_text.push_str(line);
        accumulated_text.push('\n');
        let sid = captured_session_id
            .clone()
            .unwrap_or_else(|| format!("pending_{task_id}"));
        if let Ok(ev) = state.db.add_session_event(
            task_id,
            &sid,
            "assistant",
            SessionEventKind::Assistant,
            line,
            None,
            None,
            None,
        ) {
            state.broadcast(ServerEvent::SessionEventAdded { event: ev });
        }
        return;
    };

    // Capture sessionID from any OpenCode NDJSON frame
    if let Some(sid) = val
        .get("sessionID")
        .or_else(|| val.get("sessionId"))
        .or_else(|| val.pointer("/part/sessionID"))
        .and_then(|v| v.as_str())
    {
        if captured_session_id.as_deref() != Some(sid) {
            *captured_session_id = Some(sid.to_string());
            if let Ok(Some(mut task)) = state.db.get_task(task_id) {
                task.session_id = Some(sid.to_string());
                task.updated_at = Utc::now();
                let _ = state.db.update_task(&task);
                state.broadcast(ServerEvent::TaskUpdated { task });
            }
        }
    }

    let sid = captured_session_id
        .clone()
        .unwrap_or_else(|| format!("pending_{task_id}"));
    let ev_type = val.get("type").and_then(|v| v.as_str()).unwrap_or("");

    match ev_type {
        "text" => {
            if let Some(text) = val
                .pointer("/part/text")
                .or_else(|| val.get("text"))
                .and_then(|v| v.as_str())
            {
                if !text.trim().is_empty() {
                    accumulated_text.push_str(text);
                    accumulated_text.push('\n');
                    if let Ok(ev) = state.db.add_session_event(
                        task_id,
                        &sid,
                        "assistant",
                        SessionEventKind::Assistant,
                        text,
                        None,
                        None,
                        None,
                    ) {
                        state.broadcast(ServerEvent::SessionEventAdded { event: ev });
                    }
                }
            }
        }
        "reasoning" | "thinking" => {
            if let Some(text) = val
                .pointer("/part/text")
                .or_else(|| val.get("text"))
                .and_then(|v| v.as_str())
            {
                if !text.trim().is_empty() {
                    if let Ok(ev) = state.db.add_session_event(
                        task_id,
                        &sid,
                        "assistant",
                        SessionEventKind::Reasoning,
                        text,
                        None,
                        None,
                        None,
                    ) {
                        state.broadcast(ServerEvent::SessionEventAdded { event: ev });
                    }
                }
            }
        }
        "tool_use" | "tool" => {
            let tool_name = val
                .pointer("/part/tool")
                .or_else(|| val.get("tool"))
                .and_then(|v| v.as_str())
                .unwrap_or("tool");
            let tool_input = val
                .pointer("/part/state/input")
                .or_else(|| val.pointer("/part/input"))
                .map(|v| serde_json::to_string_pretty(v).unwrap_or_default());
            let tool_output = val
                .pointer("/part/state/output")
                .or_else(|| val.pointer("/part/output"))
                .and_then(|v| v.as_str())
                .map(|s| truncate_str(s, 1200));
            let title = val
                .pointer("/part/state/title")
                .and_then(|v| v.as_str())
                .unwrap_or(tool_name);

            let kind = if tool_output.is_some() {
                SessionEventKind::ToolResult
            } else {
                SessionEventKind::ToolCall
            };
            if let Ok(ev) = state.db.add_session_event(
                task_id,
                &sid,
                "tool",
                kind,
                title,
                Some(tool_name),
                tool_input.as_deref(),
                tool_output.as_deref(),
            ) {
                state.broadcast(ServerEvent::SessionEventAdded { event: ev });
            }
        }
        "permission" | "question" => {
            let msg = val
                .pointer("/part/text")
                .or_else(|| val.get("message"))
                .or_else(|| val.get("question"))
                .and_then(|v| v.as_str())
                .unwrap_or("OpenCode requested human confirmation to continue.");
            *detected_permission_prompt = Some(msg.to_string());
            if let Ok(ev) = state.db.add_session_event(
                task_id,
                &sid,
                "system",
                SessionEventKind::System,
                msg,
                None,
                None,
                None,
            ) {
                state.broadcast(ServerEvent::SessionEventAdded { event: ev });
            }
        }
        "error" => {
            let msg = val
                .pointer("/error/message")
                .or_else(|| val.get("message"))
                .and_then(|v| v.as_str())
                .unwrap_or(line);
            if let Ok(ev) = state.db.add_session_event(
                task_id,
                &sid,
                "system",
                SessionEventKind::Error,
                msg,
                None,
                None,
                None,
            ) {
                state.broadcast(ServerEvent::SessionEventAdded { event: ev });
            }
        }
        _ => {}
    }
}

#[derive(Debug, Deserialize)]
struct ParsedSignal {
    kind: WorkerSignalKind,
    prompt: Option<String>,
    blocker: Option<String>,
    summary: Option<String>,
    draft_slack_reply: Option<String>,
}

fn parse_worker_signal(text: &str) -> Option<ParsedSignal> {
    let start_tag = "[WORKER_SIGNAL]";
    let end_tag = "[/WORKER_SIGNAL]";
    let start = text.rfind(start_tag)? + start_tag.len();
    let end = text[start..].find(end_tag)? + start;
    let json_str = text[start..end].trim();
    serde_json::from_str::<ParsedSignal>(json_str).ok()
}

fn strip_signal_block(text: &str) -> String {
    if let Some(start) = text.find("[WORKER_SIGNAL]") {
        text[..start].trim().to_string()
    } else {
        text.trim().to_string()
    }
}

pub fn apply_worker_signal_request(task: &mut Task, req: WorkerSignalRequest) {
    apply_worker_signal(
        task,
        ParsedSignal {
            kind: req.kind,
            prompt: req.prompt,
            blocker: req.blocker,
            summary: req.summary,
            draft_slack_reply: req.draft_slack_reply,
        },
    );
}

fn apply_worker_signal(task: &mut Task, signal: ParsedSignal) {
    task.status = TaskStatus::NeedsAttention;
    match signal.kind {
        WorkerSignalKind::NeedsPermission => {
            task.attention_kind = Some(AttentionKind::Permission);
            task.attention_prompt = signal.prompt.or_else(|| {
                Some("Worker requested permission to proceed with changes.".to_string())
            });
            task.blocker = signal.blocker.or_else(|| Some("Awaiting approval".to_string()));
        }
        WorkerSignalKind::NeedsClarification => {
            task.attention_kind = Some(AttentionKind::Clarification);
            task.attention_prompt = signal
                .prompt
                .or_else(|| Some("Worker needs additional details to continue.".to_string()));
            task.blocker = signal
                .blocker
                .or_else(|| Some("Awaiting clarification".to_string()));
        }
        WorkerSignalKind::Blocked => {
            task.attention_kind = Some(AttentionKind::Blocker);
            task.attention_prompt = signal
                .prompt
                .or_else(|| Some("Worker hit a blocker and needs human guidance.".to_string()));
            task.blocker = signal.blocker.or_else(|| Some("Blocked".to_string()));
        }
        WorkerSignalKind::Completed => {
            task.attention_kind = Some(AttentionKind::CompletedReview);
            let summary = signal
                .summary
                .unwrap_or_else(|| "Task completed successfully.".to_string());
            task.summary = Some(summary.clone());
            task.blocker = None;
            task.attention_prompt = Some(
                "Task finished. Review results and send the Slack thread update.".to_string(),
            );
            task.draft_slack_reply = signal
                .draft_slack_reply
                .or_else(|| Some(build_default_slack_reply(task, &summary)));
        }
    }
}

pub fn build_default_slack_reply(task: &Task, summary: &str) -> String {
    let greeting = task
        .slack_origin
        .as_ref()
        .map(|s| format!("hey @{}, ", s.author_name))
        .unwrap_or_default();
    let short_summary = truncate_str(summary.trim(), 360);
    format!("{greeting}{short_summary}")
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let cut: String = s.chars().take(max_chars).collect();
        format!("{cut}…")
    }
}
