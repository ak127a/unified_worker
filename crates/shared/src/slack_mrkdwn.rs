/// Authentic Slack `mrkdwn` parser for rendering exact Slack-styled message previews.
/// Supports Slack's mrkdwn grammar:
/// - `*bold*`, `_italic_`, `~strikethrough~`, `` `inline code` ``
/// - Fenced code blocks: ```` ```code``` ````
/// - Blockquotes: `> quoted line`
/// - Bullet & ordered lists: `- item`, `* item`, `• item`, `1. item`
/// - Links: `<https://example.com|Label>` and `<https://example.com>`
/// - User mentions: `<@U12345|alice>` or `@alice`
/// - Channel mentions: `<#C12345|eng-ops>` or `#eng-ops`
/// - Common Slack `:emoji:` shortcodes -> Unicode emoji

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlackBlock {
    Paragraph(Vec<SlackSpan>),
    Blockquote(Vec<SlackSpan>),
    BulletItem(Vec<SlackSpan>),
    NumberedItem {
        number: String,
        spans: Vec<SlackSpan>,
    },
    CodeBlock {
        language: Option<String>,
        code: String,
    },
    Divider,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlackSpan {
    Text(String),
    Bold(String),
    Italic(String),
    Strike(String),
    InlineCode(String),
    Link { url: String, label: String },
    Mention(String),
    Channel(String),
}

pub fn parse_slack_mrkdwn(input: &str) -> Vec<SlackBlock> {
    let mut blocks = Vec::new();
    let lines: Vec<&str> = input.lines().collect();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        // Fenced code block ```
        if trimmed.starts_with("```") {
            let after_fence = trimmed.trim_start_matches("```").trim();
            // Handle single-line ```code```
            if after_fence.ends_with("```") && after_fence.len() >= 3 {
                let code = after_fence[..after_fence.len() - 3].trim().to_string();
                blocks.push(SlackBlock::CodeBlock {
                    language: None,
                    code,
                });
                i += 1;
                continue;
            }
            let language = if after_fence.is_empty() {
                None
            } else {
                Some(after_fence.to_string())
            };
            let mut code_lines = Vec::new();
            i += 1;
            while i < lines.len() {
                if lines[i].trim().starts_with("```") {
                    i += 1;
                    break;
                }
                code_lines.push(lines[i]);
                i += 1;
            }
            blocks.push(SlackBlock::CodeBlock {
                language,
                code: code_lines.join("\n"),
            });
            continue;
        }

        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        if trimmed == "---" || trimmed == "***" {
            blocks.push(SlackBlock::Divider);
            i += 1;
            continue;
        }

        // Blockquote (> ...)
        if let Some(rest) = trimmed.strip_prefix("&gt;").or_else(|| trimmed.strip_prefix('>')) {
            let mut quote_lines = vec![rest.trim().to_string()];
            i += 1;
            while i < lines.len() {
                let next = lines[i].trim();
                if let Some(r) = next.strip_prefix("&gt;").or_else(|| next.strip_prefix('>')) {
                    quote_lines.push(r.trim().to_string());
                    i += 1;
                } else {
                    break;
                }
            }
            let joined = quote_lines.join("\n");
            blocks.push(SlackBlock::Blockquote(parse_inline(&joined)));
            continue;
        }

        // Bullet list (- , * , • )
        if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
            .or_else(|| trimmed.strip_prefix("• "))
        {
            blocks.push(SlackBlock::BulletItem(parse_inline(rest)));
            i += 1;
            continue;
        }

        // Ordered list (1. , 2. , ...)
        if let Some((num, rest)) = split_ordered_list(trimmed) {
            blocks.push(SlackBlock::NumberedItem {
                number: num,
                spans: parse_inline(rest),
            });
            i += 1;
            continue;
        }

        // Regular paragraph line
        blocks.push(SlackBlock::Paragraph(parse_inline(line)));
        i += 1;
    }

    blocks
}

fn split_ordered_list(s: &str) -> Option<(String, &str)> {
    let dot_idx = s.find(". ")?;
    if dot_idx == 0 || dot_idx > 3 {
        return None;
    }
    let prefix = &s[..dot_idx];
    if prefix.chars().all(|c| c.is_ascii_digit()) {
        Some((format!("{prefix}."), &s[dot_idx + 2..]))
    } else {
        None
    }
}

pub fn parse_inline(input: &str) -> Vec<SlackSpan> {
    let expanded = replace_common_emoji(input);
    let chars: Vec<char> = expanded.chars().collect();
    let len = chars.len();
    let mut i = 0;
    let mut spans = Vec::new();
    let mut buf = String::new();

    let flush = |buf: &mut String, spans: &mut Vec<SlackSpan>| {
        if !buf.is_empty() {
            spans.push(SlackSpan::Text(std::mem::take(buf)));
        }
    };

    while i < len {
        let ch = chars[i];

        // Inline code `...`
        if ch == '`' {
            if let Some(end) = find_closing(&chars, i + 1, '`') {
                flush(&mut buf, &mut spans);
                let inner: String = chars[i + 1..end].iter().collect();
                spans.push(SlackSpan::InlineCode(inner));
                i = end + 1;
                continue;
            }
        }

        // Slack angle-bracket tokens: <@U123|name>, <#C123|chan>, <https://...|label>, <!here>
        if ch == '<' {
            if let Some(end) = find_closing(&chars, i + 1, '>') {
                let inner: String = chars[i + 1..end].iter().collect();
                if let Some(rest) = inner.strip_prefix('@') {
                    flush(&mut buf, &mut spans);
                    let label = rest
                        .split_once('|')
                        .map(|(_, name)| name)
                        .unwrap_or(rest);
                    spans.push(SlackSpan::Mention(format!("@{label}")));
                    i = end + 1;
                    continue;
                } else if let Some(rest) = inner.strip_prefix('#') {
                    flush(&mut buf, &mut spans);
                    let label = rest
                        .split_once('|')
                        .map(|(_, name)| name)
                        .unwrap_or(rest);
                    spans.push(SlackSpan::Channel(format!("#{label}")));
                    i = end + 1;
                    continue;
                } else if let Some(rest) = inner.strip_prefix('!') {
                    flush(&mut buf, &mut spans);
                    let label = rest
                        .split_once('|')
                        .map(|(_, name)| name)
                        .unwrap_or(rest);
                    spans.push(SlackSpan::Mention(format!("@{label}")));
                    i = end + 1;
                    continue;
                } else if inner.starts_with("http://") || inner.starts_with("https://") {
                    flush(&mut buf, &mut spans);
                    let (url, label) = match inner.split_once('|') {
                        Some((u, l)) => (u.to_string(), l.to_string()),
                        None => (inner.clone(), inner),
                    };
                    spans.push(SlackSpan::Link { url, label });
                    i = end + 1;
                    continue;
                }
            }
        }

        // Bare @mention or #channel
        if (ch == '@' || ch == '#') && (i == 0 || chars[i - 1].is_whitespace() || chars[i - 1] == '(')
        {
            let mut end = i + 1;
            while end < len
                && (chars[end].is_alphanumeric()
                    || chars[end] == '_'
                    || chars[end] == '-'
                    || chars[end] == '.')
            {
                end += 1;
            }
            if end > i + 1 {
                flush(&mut buf, &mut spans);
                let token: String = chars[i..end].iter().collect();
                if ch == '@' {
                    spans.push(SlackSpan::Mention(token));
                } else {
                    spans.push(SlackSpan::Channel(token));
                }
                i = end;
                continue;
            }
        }

        // *bold*, _italic_, ~strike~
        if matches!(ch, '*' | '_' | '~') && is_delimiter_open(&chars, i) {
            if let Some(end) = find_delimited_close(&chars, i + 1, ch) {
                if end > i + 1 {
                    flush(&mut buf, &mut spans);
                    let inner: String = chars[i + 1..end].iter().collect();
                    let span = match ch {
                        '*' => SlackSpan::Bold(inner),
                        '_' => SlackSpan::Italic(inner),
                        _ => SlackSpan::Strike(inner),
                    };
                    spans.push(span);
                    i = end + 1;
                    continue;
                }
            }
        }

        buf.push(ch);
        i += 1;
    }

    flush(&mut buf, &mut spans);
    spans
}

fn find_closing(chars: &[char], start: usize, delim: char) -> Option<usize> {
    (start..chars.len()).find(|&idx| chars[idx] == delim)
}

fn is_delimiter_open(chars: &[char], idx: usize) -> bool {
    let prev_ok = idx == 0 || !chars[idx - 1].is_alphanumeric();
    let next_ok = idx + 1 < chars.len() && !chars[idx + 1].is_whitespace();
    prev_ok && next_ok
}

fn find_delimited_close(chars: &[char], start: usize, delim: char) -> Option<usize> {
    for idx in start..chars.len() {
        if chars[idx] == delim {
            let prev_ok = idx > start && !chars[idx - 1].is_whitespace();
            let next_ok = idx + 1 == chars.len() || !chars[idx + 1].is_alphanumeric();
            if prev_ok && next_ok {
                return Some(idx);
            }
        }
    }
    None
}

fn replace_common_emoji(input: &str) -> String {
    const MAP: &[(&str, &str)] = &[
        (":white_check_mark:", "✅"),
        (":heavy_check_mark:", "✔️"),
        (":rocket:", "🚀"),
        (":tada:", "🎉"),
        (":warning:", "⚠️"),
        (":x:", "❌"),
        (":eyes:", "👀"),
        (":wrench:", "🔧"),
        (":hammer_and_wrench:", "🛠️"),
        (":sparkles:", "✨"),
        (":fire:", "🔥"),
        (":thumbsup:", "👍"),
        (":+1:", "👍"),
        (":memo:", "📝"),
        (":link:", "🔗"),
        (":clock1:", "🕐"),
        (":hourglass:", "⏳"),
        (":bug:", "🐛"),
        (":zap:", "⚡"),
        (":ship:", "🚢"),
        (":package:", "📦"),
        (":lock:", "🔒"),
        (":bulb:", "💡"),
        (":point_right:", "👉"),
    ];
    let mut out = input.to_string();
    for (code, emoji) in MAP {
        if out.contains(code) {
            out = out.replace(code, emoji);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_slack_mrkdwn_blocks_and_inline() {
        let sample = ":white_check_mark: *Task completed* for <@U123|alex> in <#C99|eng>\n\n> Deployed `v2.4.1` with _zero_ downtime (~old~)\n\n- Updated <https://example.com/pr/42|PR #42>\n- Verified metrics\n\n```rust\nfn main() {}\n```";
        let blocks = parse_slack_mrkdwn(sample);
        assert_eq!(blocks.len(), 5);
        assert!(matches!(blocks[0], SlackBlock::Paragraph(_)));
        assert!(matches!(blocks[1], SlackBlock::Blockquote(_)));
        assert!(matches!(blocks[2], SlackBlock::BulletItem(_)));
        assert!(matches!(blocks[3], SlackBlock::BulletItem(_)));
        assert!(matches!(blocks[4], SlackBlock::CodeBlock { .. }));
    }
}
