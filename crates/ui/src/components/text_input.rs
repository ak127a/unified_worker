use crate::theme;
use gpui::{
    App, ClipboardItem, Context, CursorStyle, EventEmitter, FocusHandle, Focusable, KeyDownEvent,
    MouseButton, MouseDownEvent, Pixels, SharedString, Window, div, prelude::*, px,
};

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum TextInputEvent {
    Changed(String),
    Submit(String),
}

/// Bespoke Impeccable-styled GPUI TextInput supporting single-line and multiline editing,
/// cursor movement, clipboard paste/copy, and focus ring.
pub struct TextInput {
    focus_handle: FocusHandle,
    value: String,
    cursor: usize, // byte offset aligned to char boundary
    placeholder: SharedString,
    multiline: bool,
    monospace: bool,
    min_height: Pixels,
}

impl EventEmitter<TextInputEvent> for TextInput {}

impl Focusable for TextInput {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl TextInput {
    pub fn new(
        cx: &mut Context<Self>,
        placeholder: impl Into<SharedString>,
        multiline: bool,
    ) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            value: String::new(),
            cursor: 0,
            placeholder: placeholder.into(),
            multiline,
            monospace: false,
            min_height: if multiline { px(88.0) } else { px(34.0) },
        }
    }

    pub fn with_monospace(mut self, mono: bool) -> Self {
        self.monospace = mono;
        self
    }

    pub fn with_min_height(mut self, h: Pixels) -> Self {
        self.min_height = h;
        self
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn set_value(&mut self, val: impl Into<String>, cx: &mut Context<Self>) {
        self.value = val.into();
        self.cursor = self.value.len();
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.value.clear();
        self.cursor = 0;
        cx.emit(TextInputEvent::Changed(String::new()));
        cx.notify();
    }

    fn prev_char_boundary(&self, idx: usize) -> usize {
        if idx == 0 {
            return 0;
        }
        let mut i = idx - 1;
        while i > 0 && !self.value.is_char_boundary(i) {
            i -= 1;
        }
        i
    }

    fn next_char_boundary(&self, idx: usize) -> usize {
        if idx >= self.value.len() {
            return self.value.len();
        }
        let mut i = idx + 1;
        while i < self.value.len() && !self.value.is_char_boundary(i) {
            i += 1;
        }
        i
    }

    fn insert_str(&mut self, s: &str, cx: &mut Context<Self>) {
        let to_insert = if self.multiline {
            s.replace("\r\n", "\n")
        } else {
            s.replace(['\r', '\n'], " ")
        };
        if to_insert.is_empty() {
            return;
        }
        self.value.insert_str(self.cursor, &to_insert);
        self.cursor += to_insert.len();
        cx.emit(TextInputEvent::Changed(self.value.clone()));
        cx.notify();
    }

    fn on_mouse_down(
        &mut self,
        _ev: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        window.focus(&self.focus_handle);
        self.cursor = self.value.len();
        cx.notify();
    }

    fn on_key_down(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        let ctrl_or_cmd = ks.modifiers.control || ks.modifiers.platform;
        let key = ks.key.as_str();

        if ctrl_or_cmd {
            match key {
                "v" => {
                    if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                        self.insert_str(&text, cx);
                    }
                    cx.stop_propagation();
                    return;
                }
                "c" => {
                    cx.write_to_clipboard(ClipboardItem::new_string(self.value.clone()));
                    cx.stop_propagation();
                    return;
                }
                "u" => {
                    self.clear(cx);
                    cx.stop_propagation();
                    return;
                }
                "a" => {
                    self.cursor = self.value.len();
                    cx.notify();
                    cx.stop_propagation();
                    return;
                }
                "enter" => {
                    cx.emit(TextInputEvent::Submit(self.value.clone()));
                    cx.stop_propagation();
                    return;
                }
                _ => {}
            }
        }

        match key {
            "backspace" => {
                if self.cursor > 0 {
                    let prev = self.prev_char_boundary(self.cursor);
                    self.value.replace_range(prev..self.cursor, "");
                    self.cursor = prev;
                    cx.emit(TextInputEvent::Changed(self.value.clone()));
                    cx.notify();
                }
                cx.stop_propagation();
            }
            "delete" => {
                if self.cursor < self.value.len() {
                    let next = self.next_char_boundary(self.cursor);
                    self.value.replace_range(self.cursor..next, "");
                    cx.emit(TextInputEvent::Changed(self.value.clone()));
                    cx.notify();
                }
                cx.stop_propagation();
            }
            "left" => {
                self.cursor = self.prev_char_boundary(self.cursor);
                cx.notify();
                cx.stop_propagation();
            }
            "right" => {
                self.cursor = self.next_char_boundary(self.cursor);
                cx.notify();
                cx.stop_propagation();
            }
            "home" => {
                self.cursor = 0;
                cx.notify();
                cx.stop_propagation();
            }
            "end" => {
                self.cursor = self.value.len();
                cx.notify();
                cx.stop_propagation();
            }
            "enter" => {
                if self.multiline && !ks.modifiers.control {
                    self.insert_str("\n", cx);
                } else {
                    cx.emit(TextInputEvent::Submit(self.value.clone()));
                }
                cx.stop_propagation();
            }
            "tab" => {
                // Allow Tab to bubble if needed
            }
            "escape" => {
                // Allow Escape to bubble up to close modals
            }
            _ => {
                if !ctrl_or_cmd && !ks.modifiers.alt {
                    if let Some(ref ch) = ks.key_char {
                        if !ch.chars().all(|c| c.is_control()) {
                            self.insert_str(ch, cx);
                            cx.stop_propagation();
                        }
                    } else if key == "space" {
                        self.insert_str(" ", cx);
                        cx.stop_propagation();
                    }
                }
            }
        }
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_focused = self.focus_handle.is_focused(window);
        let border_col = if is_focused {
            theme::accent()
        } else {
            theme::border_default()
        };

        let font_family = if self.monospace {
            theme::font_mono()
        } else {
            theme::font_sans()
        };

        let display = if self.value.is_empty() && !is_focused {
            div()
                .text_color(theme::fg_muted())
                .child(self.placeholder.clone())
        } else if self.value.is_empty() && is_focused {
            div()
                .flex()
                .flex_row()
                .items_center()
                .child(div().w(px(1.5)).h(px(16.0)).bg(theme::accent()))
                .child(
                    div()
                        .ml(px(2.0))
                        .text_color(theme::fg_muted())
                        .child(self.placeholder.clone()),
                )
        } else if self.multiline {
            let before = &self.value[..self.cursor];
            let after = &self.value[self.cursor..];
            let rendered = if is_focused {
                format!("{before}▎{after}")
            } else {
                self.value.clone()
            };
            div()
                .w_full()
                .min_w_0()
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .text_color(theme::fg_primary())
                .children(rendered.split('\n').map(|line| {
                    div()
                        .w_full()
                        .min_w_0()
                        .min_h(px(18.0))
                        .child(if line.is_empty() {
                            " ".to_string()
                        } else {
                            line.to_string()
                        })
                }))
        } else {
            let before = self.value[..self.cursor].to_string();
            let after = self.value[self.cursor..].to_string();
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_row()
                .items_center()
                .overflow_hidden()
                .text_color(theme::fg_primary())
                .child(before)
                .when(is_focused, |d| {
                    d.child(div().w(px(1.5)).h(px(15.0)).flex_shrink_0().bg(theme::accent()))
                })
                .child(after)
        };

        div()
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .min_h(self.min_height)
            .px(px(10.0))
            .py(px(7.0))
            .rounded(px(6.0))
            .bg(theme::bg_input())
            .border_1()
            .border_color(border_col)
            .font_family(font_family)
            .text_size(px(13.0))
            .line_height(px(18.0))
            .cursor(CursorStyle::IBeam)
            .track_focus(&self.focus_handle)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_key_down(cx.listener(Self::on_key_down))
            .child(display)
    }
}
