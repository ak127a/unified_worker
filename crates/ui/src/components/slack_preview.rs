use crate::theme::{self, SlackPalette};
use chrono::Local;
use gpui::{AnyElement, FontWeight, div, prelude::*, px};
use uw_shared::{SlackBlock, SlackOrigin, SlackSpan, parse_slack_mrkdwn};

/// Renders an authentic Slack thread message preview matching Slack Desktop's exact visual styling:
/// workspace surface, avatar tile, display name, timestamp, thread parent context, and complete
/// mrkdwn rendering (*bold*, _italic_, ~strike~, `code`, ```code blocks```, > quotes, lists,
/// @mentions, #channels, and links).
pub fn render_slack_preview(
    message: &str,
    sender_name: &str,
    origin: Option<&SlackOrigin>,
    dark_mode: bool,
) -> AnyElement {
    let pal = if dark_mode {
        theme::slack_dark()
    } else {
        theme::slack_light()
    };

    let now_str = Local::now().format("%-I:%M %p").to_string();
    let initials: String = sender_name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase();
    let initials = if initials.is_empty() {
        "UW".to_string()
    } else {
        initials
    };

    let blocks = parse_slack_mrkdwn(message);

    let channel_header = origin
        .map(|o| format!("#{}", o.channel_name))
        .unwrap_or_else(|| "#general".to_string());

    let parent_snippet = origin.map(|o| {
        let snippet: String = o.raw_text.lines().next().unwrap_or("").chars().take(90).collect();
        (o.author_name.clone(), snippet, o.thread_ts.clone())
    });

    div()
        .w_full()
        .rounded(px(8.0))
        .bg(pal.bg)
        .border_1()
        .border_color(pal.border)
        .overflow_hidden()
        .font_family(theme::font_sans())
        // Slack Thread Header Bar
        .child(
            div()
                .px(px(16.0))
                .py(px(10.0))
                .border_b_1()
                .border_color(pal.border)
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
                                .text_size(px(14.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(pal.fg_primary)
                                .child("Thread"),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(pal.fg_secondary)
                                .child(channel_header),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_family(theme::font_mono())
                        .text_color(pal.fg_secondary)
                        .child(
                            origin
                                .map(|o| format!("thread_ts: {}", o.thread_ts))
                                .unwrap_or_else(|| "preview".to_string()),
                        ),
                ),
        )
        // Originating parent message context (condensed, just like Slack's Thread pane!)
        .when_some(parent_snippet, |container, (author, snippet, _ts)| {
            container.child(
                div()
                    .px(px(16.0))
                    .py(px(10.0))
                    .bg(pal.bg_subtle)
                    .border_b_1()
                    .border_color(pal.border)
                    .flex()
                    .flex_row()
                    .gap(px(10.0))
                    .child(
                        div()
                            .w(px(28.0))
                            .h(px(28.0))
                            .rounded(px(6.0))
                            .bg(pal.border)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(pal.fg_primary)
                            .child(
                                author
                                    .chars()
                                    .next()
                                    .unwrap_or('U')
                                    .to_uppercase()
                                    .to_string(),
                            ),
                    )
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
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(pal.fg_primary)
                                            .child(author),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(pal.fg_secondary)
                                            .child("Original request"),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(pal.fg_secondary)
                                    .child(snippet),
                            ),
                    ),
            )
        })
        // Replies separator
        .child(
            div()
                .px(px(16.0))
                .pt(px(10.0))
                .pb(px(4.0))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(pal.fg_secondary)
                        .child("Your reply in thread"),
                )
                .child(div().flex_1().h(px(1.0)).bg(pal.border)),
        )
        // Actual Slack message row
        .child(
            div()
                .px(px(16.0))
                .py(px(12.0))
                .flex()
                .flex_row()
                .items_start()
                .gap(px(10.0))
                // 36x36 Slack rounded-square avatar
                .child(
                    div()
                        .w(px(36.0))
                        .h(px(36.0))
                        .flex_shrink_0()
                        .rounded(px(6.0))
                        .bg(pal.avatar_bg)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(gpui::rgb(0xFFFFFF))
                        .child(initials),
                )
                // Message body column
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        // Author + timestamp row
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_baseline()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_size(px(14.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(pal.fg_primary)
                                        .child(sender_name.to_string()),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(pal.fg_secondary)
                                        .child(now_str),
                                ),
                        )
                        // Rendered mrkdwn blocks
                        .child(if blocks.is_empty() {
                            div()
                                .text_size(px(13.5))
                                .italic()
                                .text_color(pal.fg_secondary)
                                .child("Type your update to see the exact Slack preview...")
                                .into_any_element()
                        } else {
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .children(blocks.into_iter().map(|b| render_block(b, &pal)))
                                .into_any_element()
                        }),
                ),
        )
        .into_any_element()
}

fn render_block(block: SlackBlock, pal: &SlackPalette) -> AnyElement {
    match block {
        SlackBlock::Paragraph(spans) => render_spans(spans, pal),
        SlackBlock::Blockquote(spans) => div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_row()
            .gap(px(10.0))
            .py(px(2.0))
            .child(
                div()
                    .w(px(3.5))
                    .rounded(px(2.0))
                    .bg(pal.quote_bar)
                    .flex_shrink_0(),
            )
            .child(div().flex_1().min_w_0().overflow_hidden().child(render_spans(spans, pal)))
            .into_any_element(),
        SlackBlock::BulletItem(spans) => div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_row()
            .items_start()
            .gap(px(8.0))
            .pl(px(8.0))
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(px(14.0))
                    .text_color(pal.fg_primary)
                    .child("•"),
            )
            .child(div().flex_1().min_w_0().overflow_hidden().child(render_spans(spans, pal)))
            .into_any_element(),
        SlackBlock::NumberedItem { number, spans } => div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_row()
            .items_start()
            .gap(px(8.0))
            .pl(px(6.0))
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(px(13.5))
                    .text_color(pal.fg_primary)
                    .child(number),
            )
            .child(div().flex_1().min_w_0().overflow_hidden().child(render_spans(spans, pal)))
            .into_any_element(),
        SlackBlock::CodeBlock { code, .. } => div()
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .px(px(10.0))
            .py(px(8.0))
            .rounded(px(4.0))
            .bg(pal.code_bg)
            .border_1()
            .border_color(pal.code_border)
            .font_family(theme::font_mono())
            .text_size(px(12.0))
            .line_height(px(17.0))
            .text_color(pal.fg_primary)
            .flex()
            .flex_col()
            .children(code.lines().map(|l| {
                div().w_full().min_w_0().child(if l.is_empty() {
                    " ".to_string()
                } else {
                    l.to_string()
                })
            }))
            .into_any_element(),
        SlackBlock::Divider => div()
            .w_full()
            .h(px(1.0))
            .my(px(4.0))
            .bg(pal.border)
            .into_any_element(),
    }
}

fn render_spans(spans: Vec<SlackSpan>, pal: &SlackPalette) -> AnyElement {
    div()
        .w_full()
        .min_w_0()
        .overflow_hidden()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_baseline()
        .text_size(px(14.0))
        .line_height(px(21.0))
        .text_color(pal.fg_primary)
        .children(spans.into_iter().map(|span| match span {
            SlackSpan::Text(t) => div().min_w_0().child(t).into_any_element(),
            SlackSpan::Bold(t) => div()
                .min_w_0()
                .font_weight(FontWeight::BOLD)
                .child(t)
                .into_any_element(),
            SlackSpan::Italic(t) => div()
                .min_w_0()
                .italic()
                .child(t)
                .into_any_element(),
            SlackSpan::Strike(t) => div()
                .min_w_0()
                .line_through()
                .text_color(pal.fg_secondary)
                .child(t)
                .into_any_element(),
            SlackSpan::InlineCode(t) => div()
                .px(px(4.0))
                .py(px(1.0))
                .mx(px(1.0))
                .rounded(px(3.0))
                .bg(pal.code_bg)
                .border_1()
                .border_color(pal.code_border)
                .font_family(theme::font_mono())
                .text_size(px(12.0))
                .text_color(pal.code_fg)
                .child(t)
                .into_any_element(),
            SlackSpan::Link { label, .. } => div()
                .min_w_0()
                .text_color(pal.link)
                .underline()
                .child(label)
                .into_any_element(),
            SlackSpan::Mention(m) | SlackSpan::Channel(m) => div()
                .px(px(3.0))
                .rounded(px(3.0))
                .bg(pal.mention_bg)
                .text_color(pal.link)
                .child(m)
                .into_any_element(),
        }))
        .into_any_element()
}
