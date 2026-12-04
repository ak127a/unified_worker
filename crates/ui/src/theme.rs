use gpui::{App, Hsla, rgb, rgba};
use std::sync::OnceLock;

/// Impeccable Design System Tokens (see DESIGN.md)
/// Warm Slate Obsidian dark theme + Signal Amber accent + authentic Slack preview themes.

static RESOLVED_FONT_SANS: OnceLock<&'static str> = OnceLock::new();
static RESOLVED_FONT_MONO: OnceLock<&'static str> = OnceLock::new();

/// Resolves crisp UI and monospace fonts available on the current OS (macOS & Linux).
/// Prefers Geist / Geist Mono when installed, and gracefully selects native SF Pro / Menlo on macOS
/// or standard system sans/mono on Linux.
pub fn init_fonts(cx: &App) {
    let available: Vec<String> = cx
        .text_system()
        .all_font_names()
        .into_iter()
        .collect();

    let has_font = |name: &str| available.iter().any(|f| f.eq_ignore_ascii_case(name));

    let sans: &'static str = if has_font("Geist") {
        "Geist"
    } else if cfg!(target_os = "macos") {
        ".SystemUIFont"
    } else if has_font("Adwaita Sans") {
        "Adwaita Sans"
    } else if has_font("Noto Sans") {
        "Noto Sans"
    } else {
        "sans-serif"
    };

    let mono: &'static str = if has_font("Geist Mono") {
        "Geist Mono"
    } else if has_font("JetBrainsMono Nerd Font") {
        "JetBrainsMono Nerd Font"
    } else if has_font("JetBrains Mono") {
        "JetBrains Mono"
    } else if cfg!(target_os = "macos") {
        if has_font("SF Mono") {
            "SF Mono"
        } else {
            "Menlo"
        }
    } else if has_font("Adwaita Mono") {
        "Adwaita Mono"
    } else {
        "monospace"
    };

    let _ = RESOLVED_FONT_SANS.set(sans);
    let _ = RESOLVED_FONT_MONO.set(mono);
}

pub fn font_sans() -> &'static str {
    RESOLVED_FONT_SANS.get().copied().unwrap_or(if cfg!(target_os = "macos") {
        ".SystemUIFont"
    } else {
        "Geist"
    })
}

pub fn font_mono() -> &'static str {
    RESOLVED_FONT_MONO.get().copied().unwrap_or(if cfg!(target_os = "macos") {
        "Menlo"
    } else {
        "Geist Mono"
    })
}

// Surfaces (Warm Slate Obsidian)
pub fn bg_canvas() -> Hsla { rgb(0x101214).into() }
pub fn bg_chrome() -> Hsla { rgb(0x13161A).into() }
pub fn bg_column() -> Hsla { rgb(0x15181D).into() }
pub fn bg_card() -> Hsla { rgb(0x1B1F26).into() }
pub fn bg_card_hover() -> Hsla { rgb(0x20252E).into() }
pub fn bg_card_selected() -> Hsla { rgb(0x232934).into() }
pub fn bg_overlay() -> Hsla { rgb(0x171A20).into() }
pub fn bg_input() -> Hsla { rgb(0x111317).into() }
pub fn bg_scrim() -> Hsla { rgba(0x07080ACC).into() }

// Borders
pub fn border_subtle() -> Hsla { rgb(0x232831).into() }
pub fn border_default() -> Hsla { rgb(0x2D333F).into() }
pub fn border_strong() -> Hsla { rgb(0x3D4554).into() }

// Ink
pub fn fg_primary() -> Hsla { rgb(0xECEEF2).into() }
pub fn fg_secondary() -> Hsla { rgb(0xA0A8B4).into() }
pub fn fg_muted() -> Hsla { rgb(0x697280).into() }
pub fn fg_on_accent() -> Hsla { rgb(0x141210).into() }

// Brand Signal Accent (Signal Amber)
pub fn accent() -> Hsla { rgb(0xE59A3C).into() }
pub fn accent_hover() -> Hsla { rgb(0xF0AA4E).into() }
pub fn accent_soft() -> Hsla { rgba(0xE59A3C22).into() }
pub fn accent_border() -> Hsla { rgba(0xE59A3C55).into() }

// Semantic Status Colors (OKLCH-balanced)
pub fn status_new() -> Hsla { rgb(0x6BA4DC).into() }
pub fn status_new_soft() -> Hsla { rgba(0x6BA4DC20).into() }

pub fn status_progress() -> Hsla { rgb(0x47B599).into() }
pub fn status_progress_soft() -> Hsla { rgba(0x47B59920).into() }

pub fn status_attention() -> Hsla { rgb(0xE59A3C).into() }
pub fn status_attention_soft() -> Hsla { rgba(0xE59A3C24).into() }

pub fn status_blocker() -> Hsla { rgb(0xE06C5A).into() }
pub fn status_blocker_soft() -> Hsla { rgba(0xE06C5A24).into() }

pub fn status_ready() -> Hsla { rgb(0x6CC47E).into() }
pub fn status_ready_soft() -> Hsla { rgba(0x6CC47E22).into() }

pub fn status_done() -> Hsla { rgb(0x6B8E78).into() }
pub fn status_done_soft() -> Hsla { rgba(0x6B8E7820).into() }

// Authentic Slack Preview Tokens
pub struct SlackPalette {
    pub bg: Hsla,
    pub bg_subtle: Hsla,
    pub border: Hsla,
    pub fg_primary: Hsla,
    pub fg_secondary: Hsla,
    pub link: Hsla,
    pub mention_bg: Hsla,
    pub code_fg: Hsla,
    pub code_bg: Hsla,
    pub code_border: Hsla,
    pub quote_bar: Hsla,
    pub avatar_bg: Hsla,
    pub send_green: Hsla,
    pub send_green_hover: Hsla,
}

pub fn slack_dark() -> SlackPalette {
    SlackPalette {
        bg: rgb(0x1A1D21).into(),
        bg_subtle: rgb(0x222529).into(),
        border: rgb(0x35373B).into(),
        fg_primary: rgb(0xD1D2D3).into(),
        fg_secondary: rgb(0xABABAD).into(),
        link: rgb(0x1D9BD1).into(),
        mention_bg: rgba(0x1D9BD128).into(),
        code_fg: rgb(0xE06C75).into(),
        code_bg: rgb(0x222529).into(),
        code_border: rgb(0x383A3E).into(),
        quote_bar: rgb(0x565856).into(),
        avatar_bg: rgb(0x2B4C7E).into(),
        send_green: rgb(0x007A5A).into(),
        send_green_hover: rgb(0x148567).into(),
    }
}

pub fn slack_light() -> SlackPalette {
    SlackPalette {
        bg: rgb(0xFFFFFF).into(),
        bg_subtle: rgb(0xF8F8F8).into(),
        border: rgb(0xDDDDDD).into(),
        fg_primary: rgb(0x1D1C1D).into(),
        fg_secondary: rgb(0x616061).into(),
        link: rgb(0x1264A3).into(),
        mention_bg: rgba(0x1D9BD11E).into(),
        code_fg: rgb(0xE01E5A).into(),
        code_bg: rgb(0xF8F8F8).into(),
        code_border: rgb(0xE2E2E2).into(),
        quote_bar: rgb(0xDDDDDD).into(),
        avatar_bg: rgb(0x1264A3).into(),
        send_green: rgb(0x007A5A).into(),
        send_green_hover: rgb(0x148567).into(),
    }
}
