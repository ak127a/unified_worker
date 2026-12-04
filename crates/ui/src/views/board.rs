use crate::app::{ActiveModal, UnifiedWorkerApp};
use crate::theme;
use chrono::Utc;
use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, px};
use uw_shared::{AttentionKind, Task, TaskSource, TaskStatus};

pub fn render_top_bar(app: &UnifiedWorkerApp, cx: &mut Context<UnifiedWorkerApp>) -> AnyElement {
    let next_sync_label = if !app.config.onboarding_completed {
        "Slack: setup".to_string()
    } else {
        let secs = app.status.slack_next_sync_in_secs;
        let mins = secs / 60;
        let rem = secs % 60;
        if app.status.slack_connected {
            format!("Slack {mins}m {rem:02}s")
        } else {
            format!("Slack retry {mins}m {rem:02}s")
        }
    };

    let active_sessions_count = app.status.active_sessions;
    let first_session_task_id = app
        .tasks
        .iter()
        .find(|t| t.status == TaskStatus::InProgress && t.session_id.is_some())
        .or_else(|| app.tasks.iter().find(|t| t.session_id.is_some()))
        .map(|t| t.id.clone());

    let needs_attention_count = app
        .tasks
        .iter()
        .filter(|t| t.status == TaskStatus::NeedsAttention)
        .count();

    div()
        .h(px(54.0))
        .w_full()
        .flex_shrink_0()
        .px(px(16.0))
        .bg(theme::bg_chrome())
        .border_b_1()
        .border_color(theme::border_subtle())
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .overflow_hidden()
        // Left: Brand + Daemon Telemetry (strictly bounded so it never collides with right buttons)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .w(px(26.0))
                                .h(px(26.0))
                                .rounded(px(6.0))
                                .bg(theme::accent())
                                .flex()
                                .items_center()
                                .justify_center()
                                .font_family(theme::font_mono())
                                .text_size(px(11.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme::fg_on_accent())
                                .child("UW"),
                        )
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::fg_primary())
                                .child("Unified Worker"),
                        ),
                )
                .child(
                    div()
                        .w(px(1.0))
                        .h(px(18.0))
                        .flex_shrink_0()
                        .bg(theme::border_subtle()),
                )
                // Daemon status pill
                .child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .px(px(8.0))
                        .py(px(4.0))
                        .rounded(px(999.0))
                        .bg(theme::bg_card())
                        .border_1()
                        .border_color(theme::border_subtle())
                        .child(
                            div()
                                .w(px(7.0))
                                .h(px(7.0))
                                .rounded_full()
                                .bg(if app.connected {
                                    theme::status_progress()
                                } else {
                                    theme::status_blocker()
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_family(theme::font_mono())
                                .text_color(theme::fg_secondary())
                                .child(if app.connected { "live" } else { "offline" }),
                        ),
                )
                // Slack poll telemetry
                .child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .text_size(px(11.5))
                        .font_family(theme::font_mono())
                        .text_color(theme::fg_muted())
                        .child(
                            div()
                                .w(px(6.0))
                                .h(px(6.0))
                                .rounded_full()
                                .bg(if app.status.slack_connected {
                                    theme::status_progress()
                                } else {
                                    theme::fg_muted()
                                }),
                        )
                        .child(next_sync_label),
                )
                // Active OpenCode sessions pill
                .child(
                    div()
                        .id("top-sessions-pill")
                        .cursor_pointer()
                        .flex_shrink_0()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .px(px(8.0))
                        .py(px(4.0))
                        .rounded(px(6.0))
                        .bg(if active_sessions_count > 0 {
                            theme::status_progress_soft()
                        } else {
                            theme::bg_card()
                        })
                        .border_1()
                        .border_color(if active_sessions_count > 0 {
                            theme::status_progress()
                        } else {
                            theme::border_subtle()
                        })
                        .hover(|s| s.border_color(theme::border_strong()))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(ref tid) = first_session_task_id {
                                this.open_session_inspector(tid.clone(), cx);
                            } else {
                                this.show_toast("No OpenCode sessions yet — start a task first", false);
                                cx.notify();
                            }
                        }))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_family(theme::font_mono())
                                .text_color(if active_sessions_count > 0 {
                                    theme::status_progress()
                                } else {
                                    theme::fg_secondary()
                                })
                                .child(format!("OpenCode · {active_sessions_count}")),
                        ),
                )
                .when(needs_attention_count > 0, |row| {
                    row.child(
                        div()
                            .flex_shrink_0()
                            .px(px(8.0))
                            .py(px(3.0))
                            .rounded(px(999.0))
                            .bg(theme::accent_soft())
                            .border_1()
                            .border_color(theme::accent_border())
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::accent())
                            .child(format!("{needs_attention_count} needs you")),
                    )
                }),
        )
        // Right: Consistent 32px action buttons
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .when(app.tasks.is_empty(), |row| {
                    row.child(
                        div()
                            .id("btn-seed-demo")
                            .cursor_pointer()
                            .h(px(32.0))
                            .px(px(10.0))
                            .rounded(px(6.0))
                            .bg(theme::bg_card())
                            .border_1()
                            .border_color(theme::border_default())
                            .hover(|s| s.bg(theme::bg_card_hover()))
                            .flex()
                            .items_center()
                            .text_size(px(12.0))
                            .text_color(theme::fg_secondary())
                            .on_click(cx.listener(|this, _, _, cx| this.seed_demo_tasks(cx)))
                            .child("Load Samples"),
                    )
                })
                .child(
                    div()
                        .id("btn-sync-now")
                        .cursor_pointer()
                        .h(px(32.0))
                        .px(px(11.0))
                        .rounded(px(6.0))
                        .bg(theme::bg_card())
                        .border_1()
                        .border_color(theme::border_default())
                        .hover(|s| s.bg(theme::bg_card_hover()))
                        .flex()
                        .items_center()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::fg_primary())
                        .on_click(cx.listener(|this, _, _, cx| this.trigger_sync(cx)))
                        .child(if app.syncing { "Syncing..." } else { "Sync Now" }),
                )
                .child(
                    div()
                        .id("btn-settings")
                        .cursor_pointer()
                        .h(px(32.0))
                        .px(px(11.0))
                        .rounded(px(6.0))
                        .bg(theme::bg_card())
                        .border_1()
                        .border_color(theme::border_default())
                        .hover(|s| s.bg(theme::bg_card_hover()))
                        .flex()
                        .items_center()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::fg_secondary())
                        .on_click(cx.listener(|this, _, _, cx| this.open_settings(cx)))
                        .child("Settings"),
                )
                .child(
                    div()
                        .id("btn-new-task")
                        .cursor_pointer()
                        .h(px(32.0))
                        .px(px(12.0))
                        .rounded(px(6.0))
                        .bg(theme::accent())
                        .hover(|s| s.bg(theme::accent_hover()))
                        .flex()
                        .items_center()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::fg_on_accent())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.modal = ActiveModal::CreateTask;
                            cx.notify();
                        }))
                        .child("+ New Task"),
                ),
        )
        .into_any_element()
}

pub fn render_board(app: &UnifiedWorkerApp, cx: &mut Context<UnifiedWorkerApp>) -> AnyElement {
    let columns = [
        (
            TaskStatus::New,
            "NEW",
            "Ingested & queued",
            theme::status_new(),
            "col-new",
        ),
        (
            TaskStatus::InProgress,
            "IN PROGRESS",
            "Active OpenCode sessions",
            theme::status_progress(),
            "col-progress",
        ),
        (
            TaskStatus::NeedsAttention,
            "NEEDS ATTENTION",
            "Approvals, blockers & ready updates",
            theme::status_attention(),
            "col-attention",
        ),
        (
            TaskStatus::Done,
            "DONE",
            "Completed & notified",
            theme::status_done(),
            "col-done",
        ),
    ];

    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .p(px(14.0))
        .flex()
        .flex_row()
        .gap(px(12.0))
        .overflow_hidden()
        .children(columns.into_iter().map(|(status, title, subtitle, dot_col, col_id)| {
            let col_tasks: Vec<Task> = app
                .tasks
                .iter()
                .filter(|t| t.status == status)
                .cloned()
                .collect();
            let count = col_tasks.len();
            let is_attention_hot = status == TaskStatus::NeedsAttention && count > 0;

            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .rounded(px(10.0))
                .bg(theme::bg_column())
                .border_1()
                .border_color(if is_attention_hot {
                    theme::accent_border()
                } else {
                    theme::border_subtle()
                })
                .flex()
                .flex_col()
                .overflow_hidden()
                // Column Header
                .child(
                    div()
                        .w_full()
                        .flex_shrink_0()
                        .px(px(14.0))
                        .py(px(12.0))
                        .border_b_1()
                        .border_color(theme::border_subtle())
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .w(px(8.0))
                                                .h(px(8.0))
                                                .flex_shrink_0()
                                                .rounded_full()
                                                .bg(dot_col),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme::fg_primary())
                                                .child(title),
                                        ),
                                )
                                .child(
                                    div()
                                        .pl(px(16.0))
                                        .text_size(px(11.0))
                                        .text_color(theme::fg_muted())
                                        .child(subtitle),
                                ),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .px(px(8.0))
                                .py(px(2.0))
                                .rounded(px(999.0))
                                .bg(theme::bg_card())
                                .font_family(theme::font_mono())
                                .text_size(px(11.0))
                                .text_color(theme::fg_secondary())
                                .child(count.to_string()),
                        ),
                )
                // Scrollable cards area
                .child(
                    div()
                        .id(SharedString::from(col_id))
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .overflow_y_scroll()
                        .p(px(10.0))
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .when(col_tasks.is_empty(), |col| {
                            col.child(
                                div()
                                    .py(px(28.0))
                                    .px(px(12.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(12.0))
                                    .text_color(theme::fg_muted())
                                    .child(match status {
                                        TaskStatus::New => "Waiting for Slack or Logseq tasks",
                                        TaskStatus::InProgress => "No active OpenCode runs",
                                        TaskStatus::NeedsAttention => "All clear — nothing blocked",
                                        TaskStatus::Done => "Completed tasks appear here",
                                    }),
                            )
                        })
                        .children(
                            col_tasks
                                .into_iter()
                                .map(|task| render_task_card(app, task, cx)),
                        ),
                )
        }))
        .into_any_element()
}

fn render_task_card(
    app: &UnifiedWorkerApp,
    task: Task,
    cx: &mut Context<UnifiedWorkerApp>,
) -> AnyElement {
    let is_open = matches!(
        &app.modal,
        ActiveModal::TaskDetail { task_id }
            | ActiveModal::SessionInspector { task_id }
            | ActiveModal::SlackPreview { task_id }
            if task_id == &task.id
    );
    let task_id = task.id.clone();
    let task_id_session = task.id.clone();

    let source_label = match task.source {
        TaskSource::Slack => task
            .slack_origin
            .as_ref()
            .map(|s| truncate_chars(&format!("#{}", s.channel_name), 18))
            .unwrap_or_else(|| "Slack".into()),
        TaskSource::Logseq => task
            .logseq_origin
            .as_ref()
            .map(|l| format!("Logseq {}", &l.journal_date[l.journal_date.len().saturating_sub(5)..]))
            .unwrap_or_else(|| "Logseq".into()),
        TaskSource::Manual => "Manual".into(),
    };

    let rel_time = format_relative_time(task.updated_at);
    let snippet_src = task
        .blocker
        .as_deref()
        .or(task.attention_prompt.as_deref())
        .unwrap_or(&task.description);
    let snippet_short = truncate_chars(snippet_src.lines().next().unwrap_or(""), 92);

    let attention_badge = task.attention_kind.map(|kind| {
        let (fg, bg) = match kind {
            AttentionKind::Permission => (theme::status_attention(), theme::status_attention_soft()),
            AttentionKind::Clarification => (theme::status_attention(), theme::status_attention_soft()),
            AttentionKind::Blocker => (theme::status_blocker(), theme::status_blocker_soft()),
            AttentionKind::CompletedReview => (theme::status_ready(), theme::status_ready_soft()),
        };
        (kind.badge_label(), fg, bg)
    });

    div()
        .id(SharedString::from(format!("card-{}", task.id)))
        .cursor_pointer()
        .w_full()
        .min_w_0()
        .overflow_hidden()
        .p(px(12.0))
        .rounded(px(8.0))
        .bg(if is_open {
            theme::bg_card_selected()
        } else {
            theme::bg_card()
        })
        .border_1()
        .border_color(if is_open {
            theme::accent()
        } else {
            theme::border_subtle()
        })
        .hover(|s| {
            s.bg(theme::bg_card_hover())
                .border_color(if is_open {
                    theme::accent()
                } else {
                    theme::border_strong()
                })
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            this.open_task_detail(task_id.clone(), cx);
        }))
        .flex()
        .flex_col()
        .gap(px(8.0))
        // Row 1: Source + Category + Time (all strictly bounded)
        .child(
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .flex_shrink_0()
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(4.0))
                                .bg(theme::bg_input())
                                .border_1()
                                .border_color(theme::border_subtle())
                                .font_family(theme::font_mono())
                                .text_size(px(10.5))
                                .text_color(theme::fg_secondary())
                                .child(source_label),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .text_size(px(11.0))
                                .text_color(theme::fg_muted())
                                .child(task.category.label()),
                        ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .font_family(theme::font_mono())
                        .text_size(px(10.5))
                        .text_color(theme::fg_muted())
                        .child(rel_time),
                ),
        )
        // Row 2: Attention badge (when in NEEDS ATTENTION)
        .when_some(attention_badge, |card, (label, fg, bg)| {
            card.child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .child(
                        div()
                            .px(px(7.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .bg(bg)
                            .text_size(px(10.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(fg)
                            .child(label),
                    ),
            )
        })
        // Row 3: Title (wraps cleanly inside card)
        .child(
            div()
                .w_full()
                .min_w_0()
                .overflow_hidden()
                .text_size(px(13.5))
                .font_weight(FontWeight::MEDIUM)
                .line_height(px(19.0))
                .text_color(theme::fg_primary())
                .child(task.title.clone()),
        )
        // Row 4: Snippet / Blocker preview
        .when(!snippet_short.is_empty(), |card| {
            card.child(
                div()
                    .w_full()
                    .min_w_0()
                    .overflow_hidden()
                    .text_size(px(12.0))
                    .line_height(px(17.0))
                    .text_color(if task.blocker.is_some() {
                        theme::status_attention()
                    } else {
                        theme::fg_secondary()
                    })
                    .child(snippet_short),
            )
        })
        // Row 5: Footer (task_id + OpenCode Session popup chip / Slack sent badge)
        .child(
            div()
                .w_full()
                .min_w_0()
                .pt(px(6.0))
                .border_t_1()
                .border_color(theme::border_subtle())
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .font_family(theme::font_mono())
                        .text_size(px(10.5))
                        .text_color(theme::fg_muted())
                        .child(task.id.clone()),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .when(task.slack_replied_at.is_some(), |r| {
                            r.child(
                                div()
                                    .text_size(px(10.5))
                                    .font_family(theme::font_mono())
                                    .text_color(theme::status_ready())
                                    .child("Slack ✓"),
                            )
                        })
                        .when(task.session_id.is_some(), |r| {
                            r.child(
                                div()
                                    .id(SharedString::from(format!("open-sess-{}", task.id)))
                                    .cursor_pointer()
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .bg(theme::bg_input())
                                    .border_1()
                                    .border_color(theme::border_default())
                                    .hover(|s| {
                                        s.border_color(theme::accent())
                                            .text_color(theme::accent())
                                    })
                                    .font_family(theme::font_mono())
                                    .text_size(px(10.5))
                                    .text_color(theme::fg_secondary())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.open_session_inspector(task_id_session.clone(), cx);
                                    }))
                                    .child("Session ↗"),
                            )
                        }),
                ),
        )
        .into_any_element()
}

pub fn format_relative_time(dt: chrono::DateTime<Utc>) -> String {
    let diff = (Utc::now() - dt).num_seconds().max(0);
    if diff < 60 {
        "just now".into()
    } else if diff < 3600 {
        format!("{}m ago", diff / 60)
    } else if diff < 86400 {
        format!("{}h ago", diff / 3600)
    } else {
        format!("{}d ago", diff / 86400)
    }
}

fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max).collect();
        out.push('…');
        out
    }
}
