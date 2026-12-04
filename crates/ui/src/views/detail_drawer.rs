use crate::app::UnifiedWorkerApp;
use crate::theme;
use gpui::{AnyElement, Context, FontWeight, div, prelude::*, px};
use uw_shared::{AttentionKind, Task, TaskStatus};

pub fn render_detail_drawer(
    app: &UnifiedWorkerApp,
    task: &Task,
    cx: &mut Context<UnifiedWorkerApp>,
) -> AnyElement {
    let tid_dispatch = task.id.clone();
    let tid_proceed = task.id.clone();
    let tid_custom = task.id.clone();
    let tid_abort = task.id.clone();
    let tid_slack = task.id.clone();
    let tid_done = task.id.clone();
    let tid_session = task.id.clone();
    let tid_delete = task.id.clone();

    let (status_fg, status_bg) = match task.status {
        TaskStatus::New => (theme::status_new(), theme::status_new_soft()),
        TaskStatus::InProgress => (theme::status_progress(), theme::status_progress_soft()),
        TaskStatus::NeedsAttention => (theme::status_attention(), theme::status_attention_soft()),
        TaskStatus::Done => (theme::status_done(), theme::status_done_soft()),
    };

    let needs_decision = task.status == TaskStatus::NeedsAttention
        && matches!(
            task.attention_kind,
            Some(AttentionKind::Permission)
                | Some(AttentionKind::Clarification)
                | Some(AttentionKind::Blocker)
                | None
        );
    let is_completed_review = task.status == TaskStatus::NeedsAttention
        && task.attention_kind == Some(AttentionKind::CompletedReview);

    div()
        .w(px(470.0))
        .flex_shrink_0()
        .h_full()
        .bg(theme::bg_overlay())
        .border_l_1()
        .border_color(theme::border_subtle())
        .flex()
        .flex_col()
        .overflow_hidden()
        // Drawer Header
        .child(
            div()
                .px(px(20.0))
                .py(px(16.0))
                .border_b_1()
                .border_color(theme::border_subtle())
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .px(px(8.0))
                                        .py(px(3.0))
                                        .rounded(px(4.0))
                                        .bg(status_bg)
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(status_fg)
                                        .child(task.status.label()),
                                )
                                .child(
                                    div()
                                        .font_family(theme::font_mono())
                                        .text_size(px(11.5))
                                        .text_color(theme::fg_muted())
                                        .child(task.id.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(theme::fg_secondary())
                                        .child(format!("· {}", task.category.label())),
                                ),
                        )
                        .child(
                            div()
                                .id("drawer-close")
                                .cursor_pointer()
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(4.0))
                                .text_size(px(13.0))
                                .text_color(theme::fg_muted())
                                .hover(|s| {
                                    s.bg(theme::bg_card())
                                        .text_color(theme::fg_primary())
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.selected_task_id = None;
                                    cx.notify();
                                }))
                                .child("✕"),
                        ),
                )
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_height(px(22.0))
                        .text_color(theme::fg_primary())
                        .child(task.title.clone()),
                )
                // Quick action row: OpenCode Session Inspector button
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id("drawer-inspect-session")
                                .cursor_pointer()
                                .px(px(10.0))
                                .py(px(6.0))
                                .rounded(px(6.0))
                                .bg(theme::bg_card())
                                .border_1()
                                .border_color(theme::border_default())
                                .hover(|s| {
                                    s.bg(theme::bg_card_hover())
                                        .border_color(theme::accent())
                                })
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(6.0))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_session_inspector(tid_session.clone(), cx);
                                }))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme::fg_primary())
                                        .child("Inspect OpenCode Session ↗"),
                                )
                                .when_some(task.session_id.clone(), |b, sid| {
                                    b.child(
                                        div()
                                            .font_family(theme::font_mono())
                                            .text_size(px(10.5))
                                            .text_color(theme::fg_muted())
                                            .child(
                                                sid.chars().take(14).collect::<String>(),
                                            ),
                                    )
                                }),
                        ),
                ),
        )
        // Scrollable Drawer Body
        .child(
            div()
                .id("drawer-scroll-body")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(20.0))
                .py(px(16.0))
                .flex()
                .flex_col()
                .gap(px(18.0))
                // 1. PRIORITY ACTION SECTION: Human Intervention (Proceed vs Custom Instructions)
                .when(needs_decision, |body| {
                    let badge = task
                        .attention_kind
                        .map(|k| k.badge_label())
                        .unwrap_or("NEEDS ATTENTION");
                    body.child(
                        div()
                            .p(px(14.0))
                            .rounded(px(8.0))
                            .bg(theme::accent_soft())
                            .border_1()
                            .border_color(theme::accent_border())
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme::accent())
                                            .child(format!("HUMAN INTERVENTION · {badge}")),
                                    ),
                            )
                            .when_some(task.blocker.clone(), |b, blk| {
                                b.child(
                                    div()
                                        .font_family(theme::font_mono())
                                        .text_size(px(11.5))
                                        .text_color(theme::fg_primary())
                                        .child(format!("Blocker: {blk}")),
                                )
                            })
                            .when_some(task.attention_prompt.clone(), |b, prompt| {
                                b.child(
                                    div()
                                        .text_size(px(13.0))
                                        .line_height(px(19.0))
                                        .text_color(theme::fg_primary())
                                        .child(prompt),
                                )
                            })
                            // Primary Option A: One-click PROCEED button
                            .child(
                                div()
                                    .id("btn-human-proceed")
                                    .cursor_pointer()
                                    .w_full()
                                    .py(px(9.0))
                                    .px(px(14.0))
                                    .rounded(px(6.0))
                                    .bg(theme::accent())
                                    .hover(|s| s.bg(theme::accent_hover()))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::fg_on_accent())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.respond_proceed(tid_proceed.clone(), cx);
                                    }))
                                    .child("Proceed & Resume Session"),
                            )
                            // Divider
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(div().flex_1().h(px(1.0)).bg(theme::border_default()))
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(theme::fg_muted())
                                            .child("OR DO SOMETHING ELSE"),
                                    )
                                    .child(div().flex_1().h(px(1.0)).bg(theme::border_default())),
                            )
                            // Option B: Custom Instructions textbox + Send button
                            .child(app.custom_instructions_input.clone())
                            .child(
                                div()
                                    .id("btn-human-custom")
                                    .cursor_pointer()
                                    .w_full()
                                    .py(px(8.0))
                                    .px(px(12.0))
                                    .rounded(px(6.0))
                                    .bg(theme::bg_card())
                                    .border_1()
                                    .border_color(theme::border_strong())
                                    .hover(|s| s.bg(theme::bg_card_hover()))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::fg_primary())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.respond_custom(tid_custom.clone(), cx);
                                    }))
                                    .child("Do Not Proceed · Send Custom Instructions"),
                            ),
                    )
                })
                // 2. PRIORITY ACTION SECTION: Completed -> Preview & Send Slack Update!
                .when(is_completed_review, |body| {
                    let has_slack = task.slack_origin.is_some();
                    let tid_slack_btn = tid_slack.clone();
                    let tid_done_btn = tid_done.clone();
                    body.child(
                        div()
                            .p(px(14.0))
                            .rounded(px(8.0))
                            .bg(theme::status_ready_soft())
                            .border_1()
                            .border_color(theme::status_ready())
                            .flex()
                            .flex_col()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme::status_ready())
                                    .child("TASK COMPLETED · READY FOR REVIEW"),
                            )
                            .when_some(task.summary.clone(), |b, sum| {
                                b.child(
                                    div()
                                        .text_size(px(13.0))
                                        .line_height(px(19.0))
                                        .text_color(theme::fg_primary())
                                        .child(sum),
                                )
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.0))
                                    .pt(px(4.0))
                                    .when(has_slack, |col| {
                                        col.child(
                                            div()
                                                .id("btn-open-slack-preview")
                                                .cursor_pointer()
                                                .w_full()
                                                .py(px(9.0))
                                                .px(px(14.0))
                                                .rounded(px(6.0))
                                                .bg(theme::slack_dark().send_green)
                                                .hover(|s| s.bg(theme::slack_dark().send_green_hover))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_size(px(13.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(gpui::rgb(0xFFFFFF))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.open_slack_preview(
                                                        tid_slack_btn.clone(),
                                                        cx,
                                                    );
                                                }))
                                                .child("Preview & Send Slack Thread Update"),
                                        )
                                    })
                                    .child(
                                        div()
                                            .id("btn-mark-done")
                                            .cursor_pointer()
                                            .w_full()
                                            .py(px(8.0))
                                            .px(px(12.0))
                                            .rounded(px(6.0))
                                            .bg(theme::bg_card())
                                            .border_1()
                                            .border_color(theme::border_default())
                                            .hover(|s| s.bg(theme::bg_card_hover()))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(12.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::fg_primary())
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.mark_task_done(tid_done_btn.clone(), cx);
                                            }))
                                            .child(if has_slack {
                                                "Mark Done (Skip Slack Update)"
                                            } else {
                                                "Mark Done & Log Completion"
                                            }),
                                    ),
                            ),
                    )
                })
                // 3. Action block for NEW tasks
                .when(task.status == TaskStatus::New, |body| {
                    body.child(
                        div()
                            .id("btn-dispatch-now")
                            .cursor_pointer()
                            .w_full()
                            .py(px(9.0))
                            .px(px(14.0))
                            .rounded(px(6.0))
                            .bg(theme::accent())
                            .hover(|s| s.bg(theme::accent_hover()))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::fg_on_accent())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.dispatch_task(tid_dispatch.clone(), cx);
                            }))
                            .child("Start OpenCode Worker Session"),
                    )
                })
                // 4. Action block for IN PROGRESS tasks
                .when(task.status == TaskStatus::InProgress, |body| {
                    body.child(
                        div()
                            .p(px(12.0))
                            .rounded(px(8.0))
                            .bg(theme::status_progress_soft())
                            .border_1()
                            .border_color(theme::status_progress())
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme::status_progress())
                                            .child("OpenCode session running live"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(theme::fg_secondary())
                                            .child("Click Inspect Session above to watch live output."),
                                    ),
                            )
                            .child(
                                div()
                                    .id("btn-abort-run")
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(6.0))
                                    .rounded(px(6.0))
                                    .bg(theme::bg_card())
                                    .border_1()
                                    .border_color(theme::status_blocker())
                                    .text_size(px(12.0))
                                    .text_color(theme::status_blocker())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.abort_task(tid_abort.clone(), cx);
                                    }))
                                    .child("Pause / Abort"),
                            ),
                    )
                })
                // 5. Done summary + Slack reply status (if already DONE)
                .when(task.status == TaskStatus::Done, |body| {
                    let has_slack = task.slack_origin.is_some();
                    let tid_slack_done = tid_slack.clone();
                    body.child(
                        div()
                            .pb(px(14.0))
                            .border_b_1()
                            .border_color(theme::border_subtle())
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(section_label("OUTCOME SUMMARY"))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .line_height(px(19.0))
                                    .text_color(theme::fg_primary())
                                    .child(
                                        task.summary
                                            .clone()
                                            .unwrap_or_else(|| "Marked completed.".into()),
                                    ),
                            )
                            .when_some(task.slack_replied_at, |c, ts| {
                                c.child(
                                    div()
                                        .font_family(theme::font_mono())
                                        .text_size(px(11.5))
                                        .text_color(theme::status_ready())
                                        .child(format!(
                                            "✓ Slack thread reply posted at {}",
                                            ts.format("%H:%M UTC")
                                        )),
                                )
                            })
                            .when(has_slack && task.slack_replied_at.is_none(), |c| {
                                c.child(
                                    div()
                                        .id("btn-done-slack-preview")
                                        .cursor_pointer()
                                        .px(px(10.0))
                                        .py(px(6.0))
                                        .rounded(px(6.0))
                                        .bg(theme::bg_card())
                                        .border_1()
                                        .border_color(theme::border_default())
                                        .text_size(px(12.0))
                                        .text_color(theme::fg_primary())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.open_slack_preview(tid_slack_done.clone(), cx);
                                        }))
                                        .child("Send Slack Thread Update..."),
                                )
                            }),
                    )
                })
                // 6. Originating Context (Slack Thread or Logseq Journal or Manual Description)
                .child(
                    div()
                        .pb(px(14.0))
                        .border_b_1()
                        .border_color(theme::border_subtle())
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(section_label("TASK CONTEXT & ORIGIN"))
                        .when_some(task.slack_origin.clone(), |c, origin| {
                            c.child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap(px(8.0))
                                    .font_family(theme::font_mono())
                                    .text_size(px(11.5))
                                    .text_color(theme::fg_secondary())
                                    .child(format!("#{}", origin.channel_name))
                                    .child(format!("by @{}", origin.author_name))
                                    .child(format!("thread {}", origin.thread_ts)),
                            )
                        })
                        .when_some(task.logseq_origin.clone(), |c, origin| {
                            c.child(
                                div()
                                    .font_family(theme::font_mono())
                                    .text_size(px(11.5))
                                    .text_color(theme::fg_secondary())
                                    .child(format!(
                                        "Logseq {} · {}:L{}",
                                        origin.journal_date, origin.file_path, origin.line_number
                                    )),
                            )
                        })
                        .child(
                            div()
                                .text_size(px(13.0))
                                .line_height(px(19.5))
                                .text_color(theme::fg_secondary())
                                .child(task.description.clone()),
                        ),
                )
                // 7. Footer danger/cleanup row
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .pt(px(4.0))
                        .child(
                            div()
                                .font_family(theme::font_mono())
                                .text_size(px(11.0))
                                .text_color(theme::fg_muted())
                                .child(format!(
                                    "Created {}",
                                    task.created_at.format("%Y-%m-%d %H:%M UTC")
                                )),
                        )
                        .child(
                            div()
                                .id("btn-delete-task")
                                .cursor_pointer()
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(4.0))
                                .text_size(px(11.5))
                                .text_color(theme::fg_muted())
                                .hover(|s| {
                                    s.bg(theme::status_blocker_soft())
                                        .text_color(theme::status_blocker())
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.delete_task(tid_delete.clone(), cx);
                                }))
                                .child("Delete"),
                        ),
                ),
        )
        .into_any_element()
}

fn section_label(label: &'static str) -> AnyElement {
    div()
        .text_size(px(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::fg_muted())
        .child(label)
        .into_any_element()
}
