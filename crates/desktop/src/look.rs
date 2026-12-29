//! Greys, sizes and the parts that all places share.

use std::cell::Cell;

use gpui_kit::{
    Div, FontWeight, PathBuilder, Rgba, Role, SharedString, Stateful, TestSupportExt as _, canvas,
    div, point, prelude::*, px, rgb,
};
use paint_core::{
    catalogue::ResolvedPaint,
    colour::{Lab, screen_hex},
};

use crate::words::Words;

pub const GROUND: u32 = 0x1b1b1b;
pub const PANEL: u32 = 0x232323;
/// The current place, and what the pointer is on.
pub const RAISED: u32 = 0x343434;
/// Only separates regions. Nothing depends on seeing it.
pub const LINE: u32 = 0x3f3f3f;
pub const FRAME: u32 = 0x8f8f8f;
pub const TEXT: u32 = 0xf3f3f3;
pub const DIM: u32 = 0xbababa;
/// The only colour that is not grey: keyboard focus and the current place.
pub const ACCENT: u32 = 0x6cb0ff;
/// Every colour lies on it.
pub const TILE: u32 = 0x777777;
pub const EDGE_DARK: u32 = 0x111111;
pub const EDGE_LIGHT: u32 = 0xffffff;

pub const SMALL_TEXT: f32 = 16.0;
pub const BIG_TEXT: f32 = 26.0;
pub const CONTROL: f32 = 44.0;
pub const SAMPLE_BIG: f32 = 120.0;
pub const SAMPLE_SMALL: f32 = 80.0;
/// Width of the ring that shows the keyboard focus.
const RING: f32 = 3.0;

pub fn grey(colour: u32) -> Rgba {
    rgb(colour)
}

thread_local! {
    static TEXTS: Cell<usize> = const { Cell::new(0) };
}

/// Numbers the texts of a picture of the window anew. Call it before drawing.
pub fn start() {
    TEXTS.set(0);
}

/// Text that screen readers and tests can read too.
pub fn text(content: impl Into<SharedString>) -> impl IntoElement + Styled {
    let content = content.into();
    let number = TEXTS.replace(TEXTS.get() + 1);
    div()
        .id(("text", number))
        .role(Role::Label)
        .aria_label(content.clone())
        .test_support()
        .min_w_0()
        .child(content)
}

pub fn big(content: impl Into<SharedString>) -> impl IntoElement + Styled {
    text(content)
        .text_size(px(BIG_TEXT))
        .line_height(px(BIG_TEXT + 6.0))
        .font_weight(FontWeight::SEMIBOLD)
}

pub fn dim(content: impl Into<SharedString>) -> impl IntoElement + Styled {
    text(content).text_color(grey(DIM))
}

/// What can be pressed. The label is for screen readers.
pub fn control(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
) -> impl StatefulInteractiveElement + ParentElement + Styled + IntoElement + FluentBuilder {
    div()
        .id(id.into())
        .role(Role::Button)
        .aria_label(label.into())
        .test_support()
        .tab_index(0)
        .min_h(px(CONTROL))
        .min_w(px(CONTROL))
        .rounded(px(8.0))
        .cursor_pointer()
        .border(px(RING))
        .border_color(grey(GROUND).alpha(0.0))
        .hover(|s| s.bg(grey(RAISED)))
        .focus_visible(|s| s.border_color(grey(ACCENT)))
}

/// A button with a frame and a text.
pub fn button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
) -> impl StatefulInteractiveElement + ParentElement + Styled + IntoElement + FluentBuilder {
    let label = label.into();
    control(id, label.clone())
        .flex()
        .items_center()
        .justify_center()
        .child(framed().px_3().child(label))
}

/// The frame of a control lies inside the ring of the focus, so both are visible.
pub fn framed() -> Div {
    div()
        .flex()
        .items_center()
        .size_full()
        .min_h(px(CONTROL - 2.0 * RING))
        .rounded(px(6.0))
        .border_1()
        .border_color(grey(FRAME))
}

/// Marks the current place by shape and colour.
pub fn current_bar() -> Div {
    div()
        .flex_none()
        .w(px(4.0))
        .h(px(26.0))
        .rounded(px(2.0))
        .bg(grey(ACCENT))
}

/// A colour on middle grey, with a border that is visible on every colour. `None` is crossed out.
pub fn sample(words: &Words, colour: Option<Lab>, side: f32) -> Stateful<Div> {
    let hex = colour.map(screen_hex);
    let label = match &hex {
        Some(hex) => words.with("sample", [("colour", hex.as_str().into())]),
        None => words.get("sample-none"),
    };
    let number = TEXTS.replace(TEXTS.get() + 1);
    let fill = match &hex {
        Some(hex) => u32::from_str_radix(&hex[1..], 16).expect("always #RRGGBB"),
        None => EDGE_LIGHT,
    };
    let inside = div()
        .size_full()
        .rounded(px(4.0))
        .border_2()
        .border_color(grey(EDGE_DARK))
        .bg(rgb(fill))
        .when(hex.is_none(), |d| d.child(cross()));
    let square = div()
        .id(("sample", number))
        .role(Role::Image)
        .aria_label(label)
        .test_support()
        .size(px(side))
        .rounded(px(6.0))
        .border_2()
        .border_color(grey(EDGE_LIGHT))
        .child(inside);
    div()
        .id(("tile", number))
        .flex_none()
        .p(px(side / 12.0))
        .rounded(px(10.0))
        .bg(grey(TILE))
        .child(square)
}

fn cross() -> impl IntoElement {
    let paint = |bounds: gpui_kit::Bounds<gpui_kit::Pixels>,
                 (),
                 window: &mut gpui_kit::Window,
                 _: &mut gpui_kit::App| {
        let mut line = PathBuilder::stroke(px(3.0));
        line.move_to(bounds.origin + point(px(0.0), bounds.size.height));
        line.line_to(bounds.origin + point(bounds.size.width, px(0.0)));
        if let Ok(line) = line.build() {
            window.paint_path(line, grey(EDGE_DARK));
        }
    };
    canvas(|_, _, _| (), paint).size_full()
}

/// A mark such as "Not owned": a text in a frame, so it does not depend on colour.
pub fn mark(content: impl Into<SharedString>) -> impl IntoElement {
    div()
        .flex_none()
        .px_2()
        .rounded(px(5.0))
        .border_1()
        .border_color(grey(FRAME))
        .child(text(content))
}

/// Drops, name, code, manufacturer, range and type of a paint.
pub fn paint_line(words: &Words, paint: &ResolvedPaint, drops: Option<u8>) -> Div {
    let marks = [(!paint.owned, "not-owned"), (paint.rough, "rough")];
    let marks: Vec<_> = marks.into_iter().filter(|(applies, _)| *applies).collect();
    let about = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(big(paint.name.clone()))
        .child(text(paint.code.clone()))
        .child(dim(words.origin(paint)))
        .when(!marks.is_empty(), |d| {
            let marks = marks.iter().map(|(_, key)| mark(words.get(key)));
            d.child(div().flex().flex_wrap().gap_2().pt_1().children(marks))
        });
    let amount = drops.map(|n| {
        div()
            .flex_none()
            .min_w(px(28.0))
            .child(big(n.to_string()))
            .child(dim(words.count("drops", n.into())))
    });
    div().flex().gap_3().children(amount).child(about)
}
