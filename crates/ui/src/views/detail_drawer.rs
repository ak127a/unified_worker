use crate::app::{ActiveModal, UnifiedWorkerApp};
use crate::theme;
use gpui::{AnyElement, Context, FontWeight, MouseButton, div, prelude::*, px};
use uw_shared::{AttentionKind, Task, TaskStatus};

/// Centered Task Detail Popup (used for NEEDS ATTENTION approvals/completions and inspecting any task).
pub fn render_task_detail_modal(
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
        .w(px(700.0))
        .max_w_full()
        .max_h(px(680.0))
        .rounded(px(12.0))
        .bg(theme::bg_overlay())
        .border_1()
        .border_color(if task.status == TaskStatus::NeedsAttention {
            theme::accent_border()
        } else {
            theme::border_strong()
        })
        .shadow_lg()
        .flex()
        .flex_col()
        .overflow_hidden()
        .on_mouse_down(MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        })
        // Modal Header
        .child(
            div()
                .w_full()
                .flex_shrink_0()
                .px(px(22.0))
                .py(px(16.0))
                .border_b_1()
                .border_color(theme::border_subtle())
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .flex_shrink_0()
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
                                        .flex_shrink_0()
                                        .font_family(theme::font_mono())
                                        .text_size(px(11.5))
                                        .text_color(theme::fg_muted())
                                        .child(task.id.clone()),
                                )
                                .child(
                                    div()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .text_size(px(11.5))
                                        .text_color(theme::fg_secondary())
                                        .child(format!("· {}", task.category.label())),
                                ),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .id("task-modal-inspect-session")
                                        .cursor_pointer()
                                        .h(px(28.0))
                                        .px(px(10.0))
                                        .rounded(px(6.0))
                                        .bg(theme::bg_card())
                                        .border_1()
                                        .border_color(theme::border_default())
                                        .hover(|s| {
                                            s.bg(theme::bg_card_hover())
                                                .border_color(theme::accent())
                                        })
                                        .flex()
                                        .items_center()
                                        .text_size(px(11.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme::fg_primary())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.open_session_inspector(tid_session.clone(), cx);
                                        }))
                                        .child("OpenCode Session ↗"),
                                )
                                .child(
                                    div()
                                        .id("task-modal-close")
                                        .cursor_pointer()
                                        .w(px(28.0))
                                        .h(px(28.0))
                                        .rounded(px(6.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(13.0))
                                        .text_color(theme::fg_muted())
                                        .hover(|s| {
                                            s.bg(theme::bg_card())
                                                .text_color(theme::fg_primary())
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.modal = ActiveModal::None;
                                            cx.notify();
                                        }))
                                        .child("✕"),
                                ),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .overflow_hidden()
                        .text_size(px(17.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_height(px(23.0))
                        .text_color(theme::fg_primary())
                        .child(task.title.clone()),
                ),
        )
        // Scrollable Modal Body
        .child(
            div()
                .id("task-modal-scroll-body")
                .flex_1()
                .min_h_0()
                .min_w_0()
                .overflow_y_scroll()
                .px(px(22.0))
                .py(px(18.0))
                .flex()
                .flex_col()
                .gap(px(18.0))
                // 1. PRIORITY ACTION: Human Intervention (Proceed vs Custom Instructions)
                .when(needs_decision, |body| {
                    let badge = task
                        .attention_kind
                        .map(|k| k.badge_label())
                        .unwrap_or("NEEDS ATTENTION");
                    body.child(
                        div()
                            .w_full()
                            .min_w_0()
                            .overflow_hidden()
                            .p(px(16.0))
                            .rounded(px(8.0))
                            .bg(theme::accent_soft())
                            .border_1()
                            .border_color(theme::accent_border())
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme::accent())
                                    .child(format!("NEEDS YOUR DECISION · {badge}")),
                            )
                            .when_some(task.blocker.clone(), |b, blk| {
                                b.child(
                                    div()
                                        .w_full()
                                        .min_w_0()
                                        .font_family(theme::font_mono())
                                        .text_size(px(11.5))
                                        .text_color(theme::fg_primary())
                                        .child(format!("Blocker: {blk}")),
                                )
                            })
                            .when_some(task.attention_prompt.clone(), |b, prompt| {
                                b.child(
                                    div()
                                        .w_full()
                                        .min_w_0()
                                        .text_size(px(13.5))
                                        .line_height(px(20.0))
                                        .text_color(theme::fg_primary())
                                        .child(prompt),
                                )
                            })
                            // Option A: One-click PROCEED button
                            .child(
                                div()
                                    .id("btn-human-proceed")
                                    .cursor_pointer()
                                    .w_full()
                                    .h(px(38.0))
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
                                            .flex_shrink_0()
                                            .text_size(px(10.5))
                                            .text_color(theme::fg_muted())
                                            .child("OR DO NOT PROCEED & SEND INSTRUCTIONS"),
                                    )
                                    .child(div().flex_1().h(px(1.0)).bg(theme::border_default())),
                            )
                            // Option B: Custom Instructions box + Send button
                            .child(app.custom_instructions_input.clone())
                            .child(
                                div()
                                    .id("btn-human-custom")
                                    .cursor_pointer()
                                    .w_full()
                                    .h(px(34.0))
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
                                    .child("Send Custom Instructions"),
                            ),
                    )
                })
                // 2. PRIORITY ACTION: Completed -> Preview & Confirm Slack Update
                .when(is_completed_review, |body| {
                    let has_slack = task.slack_origin.is_some();
                    let tid_slack_btn = tid_slack.clone();
                    let tid_done_btn = tid_done.clone();
                    body.child(
                        div()
                            .w_full()
                            .min_w_0()
                            .overflow_hidden()
                            .p(px(16.0))
                            .rounded(px(8.0))
                            .bg(theme::status_ready_soft())
                            .border_1()
                            .border_color(theme::status_ready())
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme::status_ready())
                                    .child("TASK COMPLETED · READY FOR YOUR REVIEW"),
                            )
                            .when_some(task.summary.clone(), |b, sum| {
                                b.child(
                                    div()
                                        .w_full()
                                        .min_w_0()
                                        .text_size(px(13.5))
                                        .line_height(px(20.0))
                                        .text_color(theme::fg_primary())
                                        .child(sum),
                                )
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(10.0))
                                    .pt(px(2.0))
                                    .when(has_slack, |row| {
                                        row.child(
                                            div()
                                                .id("btn-open-slack-preview")
                                                .cursor_pointer()
                                                .flex_1()
                                                .h(px(36.0))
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
                                                .child("Preview & Confirm Slack Reply"),
                                        )
                                    })
                                    .child(
                                        div()
                                            .id("btn-mark-done")
                                            .cursor_pointer()
                                            .h(px(36.0))
                                            .px(px(14.0))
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
                                                "Mark Done (Skip Slack)"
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
                            .h(px(38.0))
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
                            .w_full()
                            .min_w_0()
                            .p(px(14.0))
                            .rounded(px(8.0))
                            .bg(theme::status_progress_soft())
                            .border_1()
                            .border_color(theme::status_progress())
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme::status_progress())
                                            .child("OpenCode session running live"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(theme::fg_secondary())
                                            .child("Click OpenCode Session above to inspect live activity."),
                                    ),
                            )
                            .child(
                                div()
                                    .id("btn-abort-run")
                                    .cursor_pointer()
                                    .flex_shrink_0()
                                    .h(px(32.0))
                                    .px(px(12.0))
                                    .rounded(px(6.0))
                                    .bg(theme::bg_card())
                                    .border_1()
                                    .border_color(theme::status_blocker())
                                    .flex()
                                    .items_center()
                                    .text_size(px(12.0))
                                    .text_color(theme::status_blocker())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.abort_task(tid_abort.clone(), cx);
                                    }))
                                    .child("Pause / Abort"),
                            ),
                    )
                })
                // 5. Done summary
                .when(task.status == TaskStatus::Done, |body| {
                    let has_slack = task.slack_origin.is_some();
                    let tid_slack_done = tid_slack.clone();
                    body.child(
                        div()
                            .w_full()
                            .min_w_0()
                            .pb(px(14.0))
                            .border_b_1()
                            .border_color(theme::border_subtle())
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(section_label("OUTCOME SUMMARY"))
                            .child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .text_size(px(13.0))
                                    .line_height(px(19.5))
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
                                        .h(px(32.0))
                                        .px(px(12.0))
                                        .rounded(px(6.0))
                                        .bg(theme::bg_card())
                                        .border_1()
                                        .border_color(theme::border_default())
                                        .flex()
                                        .items_center()
                                        .text_size(px(12.0))
                                        .text_color(theme::fg_primary())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.open_slack_preview(tid_slack_done.clone(), cx);
                                        }))
                                        .child("Preview & Send Slack Update..."),
                                )
                            }),
                    )
                })
                // 6. Originating Context
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(section_label("ORIGINAL REQUEST"))
                        .when_some(task.slack_origin.clone(), |c, origin| {
                            c.child(
                                div()
                                    .w_full()
                                    .min_w_0()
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
                                    .w_full()
                                    .min_w_0()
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
                                .w_full()
                                .min_w_0()
                                .text_size(px(13.0))
                                .line_height(px(19.5))
                                .text_color(theme::fg_secondary())
                                .child(task.description.clone()),
                        ),
                ),
        )
        // Modal Footer
        .child(
            div()
                .w_full()
                .flex_shrink_0()
                .px(px(22.0))
                .py(px(12.0))
                .bg(theme::bg_chrome())
                .border_t_1()
                .border_color(theme::border_subtle())
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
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
                        .h(px(28.0))
                        .px(px(10.0))
                        .rounded(px(5.0))
                        .flex()
                        .items_center()
                        .text_size(px(11.5))
                        .text_color(theme::fg_muted())
                        .hover(|s| {
                            s.bg(theme::status_blocker_soft())
                                .text_color(theme::status_blocker())
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.delete_task(tid_delete.clone(), cx);
                        }))
                        .child("Delete Task"),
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
