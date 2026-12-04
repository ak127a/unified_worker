use crate::consumer::classifier::classify_task;
use crate::db::{Database, expand_tilde};
use anyhow::{Result, anyhow};
use chrono::{Duration, Local, Utc};
use std::fs;
use std::path::{Path, PathBuf};
use tracing::info;
use uuid::Uuid;
use uw_shared::*;

/// Resolves a Logseq journal directory. If the user passes the Logseq graph root
/// (which contains a `journals/` subfolder), automatically uses `<root>/journals`.
pub fn resolve_journals_dir(raw_dir: &str) -> PathBuf {
    let p = expand_tilde(raw_dir);
    let nested = p.join("journals");
    if nested.is_dir() {
        nested
    } else {
        p
    }
}

pub fn test_logseq_dir(raw_dir: &str) -> TestLogseqResponse {
    let dir = resolve_journals_dir(raw_dir);
    if !dir.is_dir() {
        return TestLogseqResponse {
            ok: false,
            journal_count: 0,
            latest_journal: None,
            message: format!("Directory not found: {}", dir.display()),
        };
    }

    let mut md_files: Vec<String> = fs::read_dir(&dir)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) == Some("md") {
                p.file_name().and_then(|n| n.to_str()).map(str::to_string)
            } else {
                None
            }
        })
        .collect();
    md_files.sort();
    let latest = md_files.last().cloned();
    let count = md_files.len();

    TestLogseqResponse {
        ok: true,
        journal_count: count,
        latest_journal: latest.clone(),
        message: match latest {
            Some(name) => format!("Found {count} journal files (latest: {name})"),
            None => format!("Directory exists ({}), no .md journal files yet", dir.display()),
        },
    }
}

/// Scans today's and recent (last 3 days) Logseq daily journal markdown files for tasks.
pub fn poll_logseq_into_db(cfg: &AppConfig, db: &Database) -> Result<Vec<Task>> {
    let dir = resolve_journals_dir(&cfg.logseq_journal_dir);
    if !dir.is_dir() {
        return Err(anyhow!(
            "Logseq journal directory not found: {}",
            dir.display()
        ));
    }

    let today = Local::now().date_naive();
    let mut candidate_files: Vec<(String, PathBuf)> = Vec::new();
    for offset in 0..=2 {
        let d = today - Duration::days(offset);
        let underscore = dir.join(format!("{}.md", d.format("%Y_%m_%d")));
        let hyphen = dir.join(format!("{}.md", d.format("%Y-%m-%d")));
        if underscore.is_file() {
            candidate_files.push((d.format("%Y-%m-%d").to_string(), underscore));
        } else if hyphen.is_file() {
            candidate_files.push((d.format("%Y-%m-%d").to_string(), hyphen));
        }
    }

    let mut created = Vec::new();
    for (journal_date, path) in candidate_files {
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        let blocks = parse_logseq_tasks(&content, &cfg.logseq_filter_tags);
        for blk in blocks {
            let external_id = format!(
                "logseq:{}:{:016x}",
                journal_date,
                fnv1a_64(&blk.title)
            );
            if db.task_exists_by_external_id(&external_id)? {
                continue;
            }
            let category = classify_task(&blk.title, &blk.description);
            let now = Utc::now();
            let task = Task {
                id: format!("tsk_{}", &Uuid::new_v4().simple().to_string()[..8]),
                external_id: Some(external_id),
                title: blk.title,
                description: blk.description,
                source: TaskSource::Logseq,
                slack_origin: None,
                logseq_origin: Some(LogseqOrigin {
                    file_path: path.display().to_string(),
                    journal_date: journal_date.clone(),
                    line_number: blk.line_number,
                    raw_block: blk.raw_block,
                }),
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
            info!(
                "Ingested Logseq task {} from {} (L{})",
                task.id,
                path.display(),
                blk.line_number
            );
            created.push(task);
        }
    }

    Ok(created)
}

#[derive(Debug)]
struct ParsedLogseqBlock {
    title: String,
    description: String,
    line_number: usize,
    raw_block: String,
}

fn parse_logseq_tasks(content: &str, filter_tags: &[String]) -> Vec<ParsedLogseqBlock> {
    let lines: Vec<&str> = content.lines().collect();
    let mut out = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];
        let indent = leading_indent(line);
        let trimmed = line.trim();

        if let Some(after_dash) = trimmed.strip_prefix("- ") {
            if is_done_marker(after_dash) {
                i += 1;
                continue;
            }
            if matches_logseq_filter(after_dash, filter_tags) {
                let start_line = i + 1;
                let mut raw_lines = vec![line.to_string()];
                let mut child_lines = Vec::new();
                let mut j = i + 1;
                while j < lines.len() {
                    let next = lines[j];
                    if next.trim().is_empty() {
                        j += 1;
                        continue;
                    }
                    let next_indent = leading_indent(next);
                    if next_indent > indent {
                        raw_lines.push(next.to_string());
                        let cleaned_child = next.trim().trim_start_matches("- ").trim();
                        if !cleaned_child.starts_with("id::")
                            && !cleaned_child.starts_with("collapsed::")
                        {
                            child_lines.push(cleaned_child.to_string());
                        }
                        j += 1;
                    } else {
                        break;
                    }
                }

                let title = strip_task_markers(after_dash);
                if !title.is_empty() {
                    let description = if child_lines.is_empty() {
                        title.clone()
                    } else {
                        format!("{title}\n\n{}", child_lines.join("\n"))
                    };
                    out.push(ParsedLogseqBlock {
                        title,
                        description,
                        line_number: start_line,
                        raw_block: raw_lines.join("\n"),
                    });
                }
                i = j;
                continue;
            }
        }
        i += 1;
    }

    out
}

fn leading_indent(s: &str) -> usize {
    s.chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .map(|c| if c == '\t' { 2 } else { 1 })
        .sum()
}

fn is_done_marker(s: &str) -> bool {
    let upper = s.trim_start();
    upper.starts_with("DONE ")
        || upper.starts_with("CANCELED ")
        || upper.starts_with("CANCELLED ")
        || upper.starts_with("[x] ")
        || upper.starts_with("[X] ")
}

fn matches_logseq_filter(text: &str, filter_tags: &[String]) -> bool {
    let trimmed = text.trim();
    if filter_tags.is_empty() {
        return trimmed.starts_with("TODO ")
            || trimmed.starts_with("NOW ")
            || trimmed.starts_with("LATER ")
            || trimmed.starts_with("[ ] ")
            || trimmed.contains("#worker")
            || trimmed.contains("#task");
    }

    for tag in filter_tags {
        let t = tag.trim();
        if t.is_empty() {
            continue;
        }
        if t.starts_with('#') {
            if trimmed.contains(t) {
                return true;
            }
        } else if trimmed.starts_with(&format!("{t} ")) || trimmed == t {
            return true;
        }
    }
    trimmed.starts_with("[ ] ")
}

fn strip_task_markers(text: &str) -> String {
    let mut s = text.trim();
    for prefix in ["TODO ", "NOW ", "LATER ", "DOING ", "WAITING ", "[ ] "] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.trim();
        }
    }
    // Strip priority markers like [#A]
    if s.starts_with("[#") && s.len() >= 5 && &s[3..4] == "]" {
        s = s[4..].trim();
    }
    s.to_string()
}

fn fnv1a_64(input: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in input.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

pub fn append_logseq_completion_note(origin: &LogseqOrigin, note: &str) -> Result<()> {
    let path = Path::new(&origin.file_path);
    if !path.is_file() {
        return Ok(());
    }
    let existing = fs::read_to_string(path)?;
    let appended = format!(
        "{existing}\n- DONE [unified_worker] {}\n",
        note.lines().next().unwrap_or(note).trim()
    );
    fs::write(path, appended)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_logseq_outline_tasks() {
        let md = "- TODO Investigate high memory usage in worker service #worker\n  - Check pprof heap snapshot\n  - Compare with last week's release\n- DONE Already finished item\n- NOW Draft Q4 infra roadmap\n- Regular journal note\n";
        let tasks = parse_logseq_tasks(
            md,
            &["TODO".into(), "NOW".into(), "#worker".into()],
        );
        assert_eq!(tasks.len(), 2);
        assert!(tasks[0].title.contains("Investigate high memory usage"));
        assert!(tasks[0].description.contains("Check pprof heap snapshot"));
        assert_eq!(tasks[1].title, "Draft Q4 infra roadmap");
    }
}
