use gpui::{Div, Hsla, ParentElement, Pixels, SharedString, Styled, div, px};

/// Flat read-only text field, like the classic Win32 edit control.
pub fn field(value: impl Into<SharedString>, border: Hsla, text: Hsla) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .h(px(30.))
        .border_1()
        .border_color(border)
        .bg(super::theme::palette::bg())
        .rounded(px(1.))
        .px(px(6.))
        .flex()
        .items_center()
        .text_sm()
        .text_color(text)
        .child(value.into())
}

/// Fixed-width form label.
pub fn label(text: &'static str, width: Pixels, color: Hsla) -> Div {
    div().w(width).text_sm().text_color(color).child(text)
}
