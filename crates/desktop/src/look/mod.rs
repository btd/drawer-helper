//! How everything looks: the values, the elements made of them, and what they share.

pub mod colours;
pub mod elements;
pub mod foundation;
pub mod paints;

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
};

use gpui_kit::{
    App, Bounds, Div, FocusHandle, Pixels, Role, ScrollHandle, SharedString, TestSupportExt as _,
    Window, canvas,
    component::{
        Theme,
        scroll::{Scrollbar, ScrollbarMode},
    },
    div,
    prelude::*,
    px,
};

use foundation as f;

/// Gives the parts that the kit draws the colours and corners of the foundation. Call it after the
/// kit has chosen its own.
pub fn dress_kit(cx: &mut App) {
    Theme::update(cx, |theme| {
        theme.background = f::GROUND.into();
        theme.foreground = f::TEXT.into();
        theme.muted = f::CONTROL.into();
        theme.muted_foreground = f::QUIET.into();
        theme.popover = f::OVER_ALL.into();
        theme.popover_foreground = f::TEXT.into();
        theme.accent = f::HOVER.into();
        theme.accent_foreground = f::TEXT.into();
        theme.border = f::LINE.into();
        theme.input = f::LINE.into();
        theme.ring = f::ACCENT.into();
        theme.caret = f::TEXT.into();
        theme.selection = f::SELECTED.into();
        theme.scrollbar_thumb = f::EDGE.into();
        theme.scrollbar_thumb_hover = f::QUIET.into();
        theme.radius = f::CORNER;
        theme.radius_lg = f::CORNER_LARGE;
        theme.shadow = false;
    });
}

thread_local! {
    static TEXTS: Cell<usize> = const { Cell::new(0) };
    static FOCUS: RefCell<HashMap<SharedString, FocusHandle>> = RefCell::default();
    static FOLLOW: Cell<bool> = const { Cell::new(false) };
}

/// The focus of the control with this id.
pub fn focus_of(id: &SharedString, cx: &App) -> FocusHandle {
    FOCUS.with_borrow_mut(|all| {
        let new = || cx.focus_handle().tab_stop(true);
        all.entry(id.clone()).or_insert_with(new).clone()
    })
}

/// Scrolls to the control that has the focus, the next time the window is drawn. Only for a focus
/// that the keyboard moved, so that nobody is pulled back while scrolling.
pub fn follow_focus() {
    FOLLOW.set(true);
}

/// Reports the place of a control that the keyboard has just moved to.
fn followed(focus: FocusHandle) -> impl IntoElement + use<> {
    let report = move |bounds: Bounds<Pixels>, window: &mut Window, _: &mut App| {
        if focus.is_focused(window) && FOLLOW.take() {
            // It is measured inside the ring.
            window.request_autoscroll(bounds.dilate(foundation::RING));
        }
    };
    canvas(report, |_, (), _, _| ()).absolute().inset_0()
}

/// Scrolls vertically, follows the focus, and has a bar whenever there is more than fits.
pub fn scroller(id: &'static str, handle: &ScrollHandle, content: impl IntoElement) -> Div {
    let own = handle.clone();
    let follow = move |_, window: &mut Window, cx: &mut App| {
        let Some(target) = window.take_autoscroll() else {
            return;
        };
        let (view, mut offset) = (own.bounds(), own.offset());
        if target.top() < view.top() + f::GROUP {
            offset.y += view.top() + f::GROUP - target.top();
        } else if target.bottom() > view.bottom() - f::GROUP {
            offset.y -= target.bottom() + f::GROUP - view.bottom();
        } else {
            return;
        }
        offset.y = offset.y.min(px(0.0));
        own.set_offset(offset);
        window.defer(cx, |window, _| window.refresh());
    };
    div()
        .relative()
        .flex()
        .flex_col()
        .min_w_0()
        .min_h_0()
        .child(
            div()
                .id(id)
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(handle)
                .child(content),
        )
        .child(canvas(follow, |_, (), _, _| ()).absolute().size_0())
        .child(
            div().absolute().inset_0().child(
                Scrollbar::vertical(handle)
                    .id(SharedString::from(format!("{id}-bar")))
                    .mode(ScrollbarMode::Always)
                    .styles(|bar| {
                        bar.thumb(|s| s.bg(f::EDGE).radius(f::CORNER_SMALL))
                            .thumb_hover(|s| s.bg(f::QUIET).radius(f::CORNER_SMALL))
                            .thumb_active(|s| s.bg(f::TEXT).radius(f::CORNER_SMALL))
                    }),
            ),
        )
}

/// A number for an element that has no id of its own.
fn number() -> usize {
    TEXTS.replace(TEXTS.get() + 1)
}

/// Numbers the texts of a picture of the window anew. Call it before drawing.
pub fn start() {
    TEXTS.set(0);
    paints::start();
}

/// Text that screen readers and tests can read too.
pub fn text(content: impl Into<SharedString>) -> impl IntoElement + Styled {
    let content = content.into();
    div()
        .id(("text", number()))
        .role(Role::Label)
        .aria_label(content.clone())
        .test_support()
        .min_w_0()
        .child(content)
}
