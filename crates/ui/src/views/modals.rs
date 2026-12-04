use crate::app::{ActiveModal, UnifiedWorkerApp};
use crate::components::slack_preview::render_slack_preview;
use crate::theme;
use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, px};
use uw_shared::{SessionEvent, SessionEventKind};

pub fn render_active_modal(
    app: &UnifiedWorkerApp,
    cx: &mut Context<UnifiedWorkerApp>,
) -> AnyElement {
    let modal_content = match &app.modal {
        ActiveModal::None => return div().into_any_element(),
        ActiveModal::Onboarding => render_onboarding_modal(app, cx),
        ActiveModal::SessionInspector { task_id } => {
            render_session_inspector_modal(app, task_id, cx)
        }
        ActiveModal::SlackPreview { task_id } => render_slack_preview_modal(app, task_id, cx),
        ActiveModal::CreateTask => render_create_task_modal(app, cx),
    };

    div()
        .absolute()
        .inset_0()
        .bg(theme::bg_scrim())
        .flex()
        .items_center()
        .justify_center()
        .p(px(24.0))
        .child(modal_content)
        .into_any_element()
}

/// 1. OpenCode Session Inspector Popup
fn render_session_inspector_modal(
    app: &UnifiedWorkerApp,
    task_id: &str,
    cx: &mut Context<UnifiedWorkerApp>,
) -> AnyElement {
    let tid = task_id.to_string();
    let tid_send = tid.clone();
    let tid_abort = tid.clone();

    let session_view = app.inspected_session.as_ref();
    let task_ref = session_view
        .map(|v| &v.task)
        .or_else(|| app.tasks.iter().find(|t| t.id == task_id));

    let title = task_ref
        .map(|t| t.title.clone())
        .unwrap_or_else(|| "OpenCode Session".into());
    let session_id_str = task_ref
        .and_then(|t| t.session_id.clone())
        .unwrap_or_else(|| "initializing...".into());
    let is_running = session_view.map(|v| v.is_running).unwrap_or(false);

    // Other tasks with sessions for quick sibling session switching
    let sibling_sessions: Vec<(String, String)> = app
        .tasks
        .iter()
        .filter(|t| t.session_id.is_some())
        .take(6)
        .map(|t| (t.id.clone(), t.title.chars().take(24).collect()))
        .collect();

    div()
        .w(px(900.0))
        .h(px(660.0))
        .max_w_full()
        .max_h_full()
        .rounded(px(12.0))
        .bg(theme::bg_overlay())
        .border_1()
        .border_color(theme::border_strong())
        .shadow_lg()
        .flex()
        .flex_col()
        .overflow_hidden()
        // Header
        .child(
            div()
                .px(px(20.0))
                .py(px(14.0))
                .border_b_1()
                .border_color(theme::border_subtle())
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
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
                                        .rounded_full()
                                        .bg(if is_running {
                                            theme::status_progress()
                                        } else {
                                            theme::fg_muted()
                                        }),
                                )
                                .child(
                                    div()
                                        .text_size(px(15.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme::fg_primary())
                                        .child(title),
                                ),
                        )
                        .child(
                            div()
                                .font_family(theme::font_mono())
                                .text_size(px(11.5))
                                .text_color(theme::fg_muted())
                                .child(format!(
                                    "OpenCode Session · {session_id_str} · model: {} · {}",
                                    app.config.model,
                                    if is_running { "RUNNING LIVE" } else { "IDLE" }
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .when(is_running, |r| {
                            r.child(
                                div()
                                    .id("modal-sess-abort")
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(6.0))
                                    .bg(theme::status_blocker_soft())
                                    .border_1()
                                    .border_color(theme::status_blocker())
                                    .text_size(px(12.0))
                                    .text_color(theme::status_blocker())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.abort_task(tid_abort.clone(), cx);
                                    }))
                                    .child("Abort"),
                            )
                        })
                        .child(close_modal_btn(cx)),
                ),
        )
        // Sibling session switcher strip
        .when(sibling_sessions.len() > 1, |m| {
            m.child(
                div()
                    .px(px(20.0))
                    .py(px(8.0))
                    .bg(theme::bg_chrome())
                    .border_b_1()
                    .border_color(theme::border_subtle())
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .overflow_hidden()
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(theme::fg_muted())
                            .mr(px(4.0))
                            .child("Sessions:"),
                    )
                    .children(sibling_sessions.into_iter().map(|(sid_tid, label)| {
                        let active = sid_tid == task_id;
                        let target_tid = sid_tid.clone();
                        div()
                            .id(SharedString::from(format!("switch-sess-{sid_tid}")))
                            .cursor_pointer()
                            .px(px(8.0))
                            .py(px(3.0))
                            .rounded(px(4.0))
                            .bg(if active {
                                theme::accent_soft()
                            } else {
                                theme::bg_card()
                            })
                            .border_1()
                            .border_color(if active {
                                theme::accent_border()
                            } else {
                                theme::border_subtle()
                            })
                            .text_size(px(11.0))
                            .text_color(if active {
                                theme::accent()
                            } else {
                                theme::fg_secondary()
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_session_inspector(target_tid.clone(), cx);
                            }))
                            .child(label)
                    })),
            )
        })
        // Scrollable live transcript + inter-session messages
        .child(
            div()
                .id("session-transcript-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(20.0))
                .py(px(16.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(match session_view {
                    None => div()
                        .py(px(40.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(13.0))
                        .text_color(theme::fg_muted())
                        .child("Loading OpenCode session transcript...")
                        .into_any_element(),
                    Some(view) => {
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(10.0))
                            .when(!view.inter_session_messages.is_empty(), |col| {
                                col.child(
                                    div()
                                        .p(px(12.0))
                                        .rounded(px(8.0))
                                        .bg(theme::status_new_soft())
                                        .border_1()
                                        .border_color(theme::status_new())
                                        .flex()
                                        .flex_col()
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .text_size(px(10.5))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(theme::status_new())
                                                .child("INTER-SESSION COMMUNICATIONS"),
                                        )
                                        .children(view.inter_session_messages.iter().map(|m| {
                                            div()
                                                .text_size(px(12.0))
                                                .line_height(px(17.0))
                                                .text_color(theme::fg_primary())
                                                .child(format!(
                                                    "{} → {}: {}",
                                                    m.from_task_id, m.to_task_id, m.content
                                                ))
                                        })),
                                )
                            })
                            .when(view.events.is_empty(), |col| {
                                col.child(
                                    div()
                                        .py(px(28.0))
                                        .text_size(px(13.0))
                                        .text_color(theme::fg_muted())
                                        .child("No transcript events recorded yet. Dispatch the task or send a message below."),
                                )
                            })
                            .children(view.events.iter().map(render_session_event))
                            .into_any_element()
                    }
                }),
        )
        // Footer: direct follow-up message bar
        .child(
            div()
                .px(px(20.0))
                .py(px(12.0))
                .bg(theme::bg_chrome())
                .border_t_1()
                .border_color(theme::border_subtle())
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .child(div().flex_1().child(app.session_followup_input.clone()))
                .child(
                    div()
                        .id("btn-send-session-msg")
                        .cursor_pointer()
                        .px(px(14.0))
                        .py(px(8.0))
                        .rounded(px(6.0))
                        .bg(theme::accent())
                        .hover(|s| s.bg(theme::accent_hover()))
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::fg_on_accent())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.send_direct_session_message(tid_send.clone(), cx);
                        }))
                        .child("Send to Session"),
                ),
        )
        .into_any_element()
}

fn render_session_event(ev: &SessionEvent) -> AnyElement {
    let ts = ev.created_at.format("%H:%M:%S").to_string();
    match ev.kind {
        SessionEventKind::ToolCall | SessionEventKind::ToolResult => {
            let tool = ev.tool_name.as_deref().unwrap_or("tool");
            div()
                .p(px(11.0))
                .rounded(px(6.0))
                .bg(theme::bg_input())
                .border_1()
                .border_color(theme::border_subtle())
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .font_family(theme::font_mono())
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::status_progress())
                                .child(format!("tool · {tool} · {}", ev.content)),
                        )
                        .child(
                            div()
                                .font_family(theme::font_mono())
                                .text_size(px(10.5))
                                .text_color(theme::fg_muted())
                                .child(ts),
                        ),
                )
                .when_some(ev.tool_input.clone(), |b, inp| {
                    b.child(
                        div()
                            .font_family(theme::font_mono())
                            .text_size(px(11.5))
                            .text_color(theme::fg_secondary())
                            .child(inp),
                    )
                })
                .when_some(ev.tool_output.clone(), |b, out| {
                    b.child(
                        div()
                            .pt(px(6.0))
                            .border_t_1()
                            .border_color(theme::border_subtle())
                            .font_family(theme::font_mono())
                            .text_size(px(11.5))
                            .text_color(theme::fg_muted())
                            .child(out),
                    )
                })
                .into_any_element()
        }
        SessionEventKind::Prompt | SessionEventKind::HumanIntervention => div()
            .p(px(11.0))
            .rounded(px(6.0))
            .bg(theme::bg_card())
            .border_l_2()
            .border_color(theme::accent())
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(10.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::accent())
                            .child(if ev.kind == SessionEventKind::HumanIntervention {
                                "HUMAN INTERVENTION"
                            } else {
                                "TASK DISPATCH"
                            }),
                    )
                    .child(
                        div()
                            .font_family(theme::font_mono())
                            .text_size(px(10.5))
                            .text_color(theme::fg_muted())
                            .child(ts),
                    ),
            )
            .child(
                div()
                    .text_size(px(13.0))
                    .line_height(px(19.0))
                    .text_color(theme::fg_primary())
                    .child(ev.content.clone()),
            )
            .into_any_element(),
        SessionEventKind::Reasoning => div()
            .px(px(11.0))
            .py(px(8.0))
            .border_l_2()
            .border_color(theme::border_strong())
            .italic()
            .text_size(px(12.0))
            .line_height(px(17.0))
            .text_color(theme::fg_muted())
            .child(ev.content.clone())
            .into_any_element(),
        SessionEventKind::Error => div()
            .p(px(11.0))
            .rounded(px(6.0))
            .bg(theme::status_blocker_soft())
            .border_1()
            .border_color(theme::status_blocker())
            .font_family(theme::font_mono())
            .text_size(px(12.0))
            .text_color(theme::status_blocker())
            .child(ev.content.clone())
            .into_any_element(),
        SessionEventKind::InterSession => div()
            .p(px(11.0))
            .rounded(px(6.0))
            .bg(theme::status_new_soft())
            .border_1()
            .border_color(theme::status_new())
            .text_size(px(12.5))
            .text_color(theme::fg_primary())
            .child(ev.content.clone())
            .into_any_element(),
        _ => div()
            .p(px(11.0))
            .rounded(px(6.0))
            .bg(theme::bg_card())
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(10.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::fg_secondary())
                            .child("OPENCODE ASSISTANT"),
                    )
                    .child(
                        div()
                            .font_family(theme::font_mono())
                            .text_size(px(10.5))
                            .text_color(theme::fg_muted())
                            .child(ts),
                    ),
            )
            .child(
                div()
                    .text_size(px(13.0))
                    .line_height(px(19.5))
                    .text_color(theme::fg_primary())
                    .child(ev.content.clone()),
            )
            .into_any_element(),
    }
}

/// 2. Authentic Slack Thread Update Preview & Composer Modal
fn render_slack_preview_modal(
    app: &UnifiedWorkerApp,
    task_id: &str,
    cx: &mut Context<UnifiedWorkerApp>,
) -> AnyElement {
    let task = app.tasks.iter().find(|t| t.id == task_id);
    let origin = task.and_then(|t| t.slack_origin.as_ref());
    let draft_text = app.slack_composer_input.read(cx).value().to_string();
    let tid_send = task_id.to_string();
    let dark_mode = app.slack_preview_dark;

    div()
        .w(px(960.0))
        .h(px(650.0))
        .max_w_full()
        .max_h_full()
        .rounded(px(12.0))
        .bg(theme::bg_overlay())
        .border_1()
        .border_color(theme::border_strong())
        .shadow_lg()
        .flex()
        .flex_col()
        .overflow_hidden()
        // Header
        .child(
            div()
                .px(px(20.0))
                .py(px(14.0))
                .border_b_1()
                .border_color(theme::border_subtle())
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
                                .text_size(px(15.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::fg_primary())
                                .child("Slack Thread Update Preview"),
                        )
                        .child(
                            div()
                                .font_family(theme::font_mono())
                                .text_size(px(11.5))
                                .text_color(theme::fg_muted())
                                .child(match origin {
                                    Some(o) => format!(
                                        "Target: #{} · replying on thread {} (requested by @{})",
                                        o.channel_name, o.thread_ts, o.author_name
                                    ),
                                    None => "No Slack thread attached".into(),
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id("toggle-slack-theme")
                                .cursor_pointer()
                                .px(px(10.0))
                                .py(px(5.0))
                                .rounded(px(6.0))
                                .bg(theme::bg_card())
                                .border_1()
                                .border_color(theme::border_default())
                                .text_size(px(11.5))
                                .text_color(theme::fg_secondary())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.slack_preview_dark = !this.slack_preview_dark;
                                    cx.notify();
                                }))
                                .child(if dark_mode {
                                    "Preview: Slack Dark"
                                } else {
                                    "Preview: Slack Light"
                                }),
                        )
                        .child(close_modal_btn(cx)),
                ),
        )
        // Body: Split Composer (left) + Exact Slack Preview (right)
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_row()
                .overflow_hidden()
                // Left: Slack mrkdwn editor
                .child(
                    div()
                        .w(px(410.0))
                        .flex_shrink_0()
                        .p(px(18.0))
                        .border_r_1()
                        .border_color(theme::border_subtle())
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::fg_muted())
                                .child("EDIT MESSAGE (SLACK MRKDWN)"),
                        )
                        .child(
                            div()
                                .id("slack-composer-scroll")
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .child(app.slack_composer_input.clone()),
                        )
                        .child(
                            div()
                                .font_family(theme::font_mono())
                                .text_size(px(10.5))
                                .text_color(theme::fg_muted())
                                .child("*bold*  _italic_  ~strike~  `code`  ```block```  > quote  - list"),
                        ),
                )
                // Right: Exact Slack rendering preview
                .child(
                    div()
                        .id("slack-preview-scroll")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .p(px(18.0))
                        .bg(theme::bg_canvas())
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::fg_muted())
                                .child("LIVE SLACK PREVIEW (EXACT STYLING)"),
                        )
                        .child(render_slack_preview(
                            &draft_text,
                            &app.config.slack_display_name,
                            origin,
                            dark_mode,
                        )),
                ),
        )
        // Footer
        .child(
            div()
                .px(px(20.0))
                .py(px(14.0))
                .bg(theme::bg_chrome())
                .border_t_1()
                .border_color(theme::border_subtle())
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(match &app.slack_reply_feedback {
                            Some((_, true)) => theme::status_blocker(),
                            Some((_, false)) => theme::status_ready(),
                            None => theme::fg_muted(),
                        })
                        .child(match &app.slack_reply_feedback {
                            Some((msg, _)) => msg.clone(),
                            None => "Posts directly into the originating thread and moves task to DONE.".into(),
                        }),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .id("btn-cancel-slack")
                                .cursor_pointer()
                                .px(px(12.0))
                                .py(px(8.0))
                                .rounded(px(6.0))
                                .bg(theme::bg_card())
                                .border_1()
                                .border_color(theme::border_default())
                                .text_size(px(12.5))
                                .text_color(theme::fg_secondary())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.modal = ActiveModal::None;
                                    cx.notify();
                                }))
                                .child("Cancel"),
                        )
                        .child(
                            div()
                                .id("btn-post-slack-thread")
                                .cursor_pointer()
                                .px(px(16.0))
                                .py(px(8.0))
                                .rounded(px(6.0))
                                .bg(theme::slack_dark().send_green)
                                .hover(|s| s.bg(theme::slack_dark().send_green_hover))
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(gpui::rgb(0xFFFFFF))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if !this.slack_sending {
                                        this.submit_slack_reply(tid_send.clone(), cx);
                                    }
                                }))
                                .child(if app.slack_sending {
                                    "Posting to Slack..."
                                } else {
                                    "Send to Slack Thread"
                                }),
                        ),
                ),
        )
        .into_any_element()
}

/// 3. Onboarding & Settings Modal (Slack xoxc dir, Logseq journal dir, OpenCode model)
fn render_onboarding_modal(
    app: &UnifiedWorkerApp,
    cx: &mut Context<UnifiedWorkerApp>,
) -> AnyElement {
    let is_first_run = !app.config.onboarding_completed;
    let current_model = app.cfg_model.read(cx).value().to_string();
    let quick_models: Vec<String> = app.available_models.iter().take(8).cloned().collect();

    div()
        .w(px(740.0))
        .h(px(650.0))
        .max_w_full()
        .max_h_full()
        .rounded(px(12.0))
        .bg(theme::bg_overlay())
        .border_1()
        .border_color(theme::border_strong())
        .shadow_lg()
        .flex()
        .flex_col()
        .overflow_hidden()
        // Header
        .child(
            div()
                .px(px(24.0))
                .py(px(18.0))
                .border_b_1()
                .border_color(theme::border_subtle())
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .text_size(px(18.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::fg_primary())
                                .child(if is_first_run {
                                    "Welcome to Unified Worker"
                                } else {
                                    "Worker Configuration"
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(theme::fg_secondary())
                                .child("Configure Slack xoxc auth, Logseq daily journals, and the OpenCode model."),
                        ),
                )
                .when(!is_first_run, |h| h.child(close_modal_btn(cx))),
        )
        // Scrollable form body
        .child(
            div()
                .id("onboarding-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(24.0))
                .py(px(18.0))
                .flex()
                .flex_col()
                .gap(px(20.0))
                // Section 1: Slack xoxc auth
                .child(
                    div()
                        .pb(px(18.0))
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
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme::accent())
                                        .child("1 · SLACK INGESTION (XOXC TOKEN)"),
                                )
                                .child(
                                    div()
                                        .id("btn-test-slack")
                                        .cursor_pointer()
                                        .px(px(10.0))
                                        .py(px(4.0))
                                        .rounded(px(5.0))
                                        .bg(theme::bg_card())
                                        .border_1()
                                        .border_color(theme::border_default())
                                        .hover(|s| s.border_color(theme::accent()))
                                        .text_size(px(11.5))
                                        .text_color(theme::fg_primary())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.test_slack_config(cx);
                                        }))
                                        .child(if app.testing_slack {
                                            "Testing..."
                                        } else {
                                            "Test Slack Auth"
                                        }),
                                ),
                        )
                        .child(field_row(
                            "Token Directory (reads xoxc + optional xoxd cookie from slack.json, xoxc/cookie, or .env)",
                            app.cfg_slack_dir.clone().into_any_element(),
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(12.0))
                                .child(div().flex_1().child(field_row(
                                    "Workspace URL",
                                    app.cfg_slack_workspace.clone().into_any_element(),
                                )))
                                .child(div().w(px(140.0)).child(field_row(
                                    "Poll Interval (min)",
                                    app.cfg_slack_poll_mins.clone().into_any_element(),
                                ))),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(12.0))
                                .child(div().flex_1().child(field_row(
                                    "Watched Channels (optional, comma-separated)",
                                    app.cfg_slack_channels.clone().into_any_element(),
                                )))
                                .child(div().w(px(180.0)).child(field_row(
                                    "Your Slack Name",
                                    app.cfg_slack_display_name.clone().into_any_element(),
                                ))),
                        )
                        .when_some(app.slack_test_result.clone(), |sec, res| {
                            sec.child(
                                div()
                                    .px(px(10.0))
                                    .py(px(7.0))
                                    .rounded(px(6.0))
                                    .bg(if res.ok {
                                        theme::status_ready_soft()
                                    } else {
                                        theme::status_blocker_soft()
                                    })
                                    .text_size(px(12.0))
                                    .text_color(if res.ok {
                                        theme::status_ready()
                                    } else {
                                        theme::status_blocker()
                                    })
                                    .child(res.message),
                            )
                        }),
                )
                // Section 2: Logseq Daily Journal
                .child(
                    div()
                        .pb(px(18.0))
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
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme::accent())
                                        .child("2 · LOGSEQ DAILY JOURNAL"),
                                )
                                .child(
                                    div()
                                        .id("btn-test-logseq")
                                        .cursor_pointer()
                                        .px(px(10.0))
                                        .py(px(4.0))
                                        .rounded(px(5.0))
                                        .bg(theme::bg_card())
                                        .border_1()
                                        .border_color(theme::border_default())
                                        .hover(|s| s.border_color(theme::accent()))
                                        .text_size(px(11.5))
                                        .text_color(theme::fg_primary())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.test_logseq_config(cx);
                                        }))
                                        .child(if app.testing_logseq {
                                            "Checking..."
                                        } else {
                                            "Verify Directory"
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(12.0))
                                .child(div().flex_1().child(field_row(
                                    "Logseq Journal Directory (graph root or journals/ folder)",
                                    app.cfg_logseq_dir.clone().into_any_element(),
                                )))
                                .child(div().w(px(210.0)).child(field_row(
                                    "Task Markers / Tags",
                                    app.cfg_logseq_tags.clone().into_any_element(),
                                ))),
                        )
                        .when_some(app.logseq_test_result.clone(), |sec, res| {
                            sec.child(
                                div()
                                    .px(px(10.0))
                                    .py(px(7.0))
                                    .rounded(px(6.0))
                                    .bg(if res.ok {
                                        theme::status_ready_soft()
                                    } else {
                                        theme::status_blocker_soft()
                                    })
                                    .text_size(px(12.0))
                                    .text_color(if res.ok {
                                        theme::status_ready()
                                    } else {
                                        theme::status_blocker()
                                    })
                                    .child(res.message),
                            )
                        }),
                )
                // Section 3: OpenCode Model & Workspace
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::accent())
                                .child("3 · OPENCODE CONSUMER MODEL & WORKSPACE"),
                        )
                        .child(field_row(
                            "Model (provider/model)",
                            app.cfg_model.clone().into_any_element(),
                        ))
                        .when(!quick_models.is_empty(), |sec| {
                            sec.child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap(px(6.0))
                                    .children(quick_models.into_iter().map(|m| {
                                        let active = m == current_model;
                                        let m_pick = m.clone();
                                        div()
                                            .id(SharedString::from(format!("pick-model-{m}")))
                                            .cursor_pointer()
                                            .px(px(8.0))
                                            .py(px(4.0))
                                            .rounded(px(5.0))
                                            .bg(if active {
                                                theme::accent_soft()
                                            } else {
                                                theme::bg_card()
                                            })
                                            .border_1()
                                            .border_color(if active {
                                                theme::accent()
                                            } else {
                                                theme::border_subtle()
                                            })
                                            .font_family(theme::font_mono())
                                            .text_size(px(11.0))
                                            .text_color(if active {
                                                theme::accent()
                                            } else {
                                                theme::fg_secondary()
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.cfg_model.update(cx, |i, cx| {
                                                    i.set_value(m_pick.clone(), cx);
                                                });
                                                cx.notify();
                                            }))
                                            .child(m)
                                    })),
                            )
                        })
                        .child(field_row(
                            "Default Workspace Directory for OpenCode Tasks",
                            app.cfg_workspace_dir.clone().into_any_element(),
                        ))
                        .child(
                            div()
                                .id("toggle-auto-consumer")
                                .cursor_pointer()
                                .pt(px(4.0))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.0))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.cfg_auto_start = !this.cfg_auto_start;
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .w(px(16.0))
                                        .h(px(16.0))
                                        .rounded(px(4.0))
                                        .bg(if app.cfg_auto_start {
                                            theme::accent()
                                        } else {
                                            theme::bg_input()
                                        })
                                        .border_1()
                                        .border_color(if app.cfg_auto_start {
                                            theme::accent()
                                        } else {
                                            theme::border_default()
                                        })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme::fg_on_accent())
                                        .child(if app.cfg_auto_start { "✓" } else { "" }),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .text_color(theme::fg_primary())
                                        .child("Automatically start OpenCode consumer sessions for newly ingested tasks"),
                                ),
                        ),
                ),
        )
        // Footer
        .child(
            div()
                .px(px(24.0))
                .py(px(14.0))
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
                        .text_size(px(11.5))
                        .text_color(theme::fg_muted())
                        .child(
                            app.status
                                .opencode_version
                                .as_deref()
                                .map(|v| format!("Detected: {v}"))
                                .unwrap_or_else(|| "OpenCode CLI ready".into()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(10.0))
                        .when(is_first_run, |f| {
                            f.child(
                                div()
                                    .id("btn-skip-onboarding")
                                    .cursor_pointer()
                                    .px(px(12.0))
                                    .py(px(8.0))
                                    .rounded(px(6.0))
                                    .bg(theme::bg_card())
                                    .border_1()
                                    .border_color(theme::border_default())
                                    .text_size(px(12.5))
                                    .text_color(theme::fg_secondary())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.modal = ActiveModal::None;
                                        cx.notify();
                                    }))
                                    .child("Explore Board First"),
                            )
                        })
                        .child(
                            div()
                                .id("btn-save-config")
                                .cursor_pointer()
                                .px(px(16.0))
                                .py(px(8.0))
                                .rounded(px(6.0))
                                .bg(theme::accent())
                                .hover(|s| s.bg(theme::accent_hover()))
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::fg_on_accent())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.save_onboarding_config(cx);
                                }))
                                .child("Save & Start Worker"),
                        ),
                ),
        )
        .into_any_element()
}

/// 4. Quick Create Manual Task Modal
fn render_create_task_modal(
    app: &UnifiedWorkerApp,
    cx: &mut Context<UnifiedWorkerApp>,
) -> AnyElement {
    div()
        .w(px(540.0))
        .rounded(px(12.0))
        .bg(theme::bg_overlay())
        .border_1()
        .border_color(theme::border_strong())
        .shadow_lg()
        .flex()
        .flex_col()
        .overflow_hidden()
        .child(
            div()
                .px(px(20.0))
                .py(px(14.0))
                .border_b_1()
                .border_color(theme::border_subtle())
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(15.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::fg_primary())
                        .child("New Task"),
                )
                .child(close_modal_btn(cx)),
        )
        .child(
            div()
                .p(px(20.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(field_row("Title", app.new_task_title.clone().into_any_element()))
                .child(field_row(
                    "Description / Instructions",
                    app.new_task_desc.clone().into_any_element(),
                ))
                .child(
                    div()
                        .id("toggle-new-autostart")
                        .cursor_pointer()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.new_task_auto_start = !this.new_task_auto_start;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .w(px(16.0))
                                .h(px(16.0))
                                .rounded(px(4.0))
                                .bg(if app.new_task_auto_start {
                                    theme::accent()
                                } else {
                                    theme::bg_input()
                                })
                                .border_1()
                                .border_color(if app.new_task_auto_start {
                                    theme::accent()
                                } else {
                                    theme::border_default()
                                })
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme::fg_on_accent())
                                .child(if app.new_task_auto_start { "✓" } else { "" }),
                        )
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(theme::fg_primary())
                                .child("Dispatch to OpenCode immediately"),
                        ),
                ),
        )
        .child(
            div()
                .px(px(20.0))
                .py(px(12.0))
                .bg(theme::bg_chrome())
                .border_t_1()
                .border_color(theme::border_subtle())
                .flex()
                .flex_row()
                .justify_end()
                .gap(px(8.0))
                .child(
                    div()
                        .id("btn-create-submit")
                        .cursor_pointer()
                        .px(px(16.0))
                        .py(px(8.0))
                        .rounded(px(6.0))
                        .bg(theme::accent())
                        .hover(|s| s.bg(theme::accent_hover()))
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::fg_on_accent())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.submit_create_task(cx);
                        }))
                        .child("Create Task"),
                ),
        )
        .into_any_element()
}

fn field_row(label: &'static str, input: AnyElement) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(5.0))
        .child(
            div()
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::fg_secondary())
                .child(label),
        )
        .child(input)
        .into_any_element()
}

fn close_modal_btn(cx: &mut Context<UnifiedWorkerApp>) -> AnyElement {
    div()
        .id("modal-close-btn")
        .cursor_pointer()
        .px(px(7.0))
        .py(px(3.0))
        .rounded(px(5.0))
        .text_size(px(13.0))
        .text_color(theme::fg_muted())
        .hover(|s| s.bg(theme::bg_card()).text_color(theme::fg_primary()))
        .on_click(cx.listener(|this, _, _, cx| {
            this.modal = ActiveModal::None;
            cx.notify();
        }))
        .child("✕")
        .into_any_element()
}
