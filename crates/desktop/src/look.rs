//! Greys, sizes and the parts that all places share.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
};

use gpui_kit::{
    AnyElement, App, Bounds, Div, Entity, FocusHandle, Focusable as _, FontWeight, PathBuilder,
    Pixels, Rgba, Role, ScrollHandle, SharedString, Stateful, Svg, TestSupportExt as _, Window,
    canvas,
    component::{
        input::{Input, InputState, Textarea, TextareaState},
        scroll::{Scrollbar, ScrollbarMode},
    },
    div, point,
    prelude::*,
    px, rgb, svg,
};
use paint_core::{
    advice::Recipe,
    catalogue::ResolvedPaint,
    colour::{Lab, screen_hex},
    plan::Tones,
};

use crate::{icons::IconName, words::Words};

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

pub const SMALL_TEXT: f32 = 14.0;
/// Names of places and areas, and headings.
pub const TITLE_TEXT: f32 = 16.0;
/// What is read while painting: the steps of a recipe with its drops and paints.
pub const BIG_TEXT: f32 = 18.0;
const ICON: f32 = 16.0;
/// With the ring for the focus around it.
pub const CONTROL: f32 = 36.0;
/// Width of the number of drops, so that the names of all paints of a mix start in one line.
const DROPS: f32 = 56.0;
const BAND: f32 = 64.0;
/// Height of a field for several lines.
const TEXT_FIELD: f32 = 120.0;
pub const SAMPLE_BIG: f32 = 120.0;
pub const SAMPLE_SMALL: f32 = 80.0;
/// Of a colour that is used already, among several.
pub const SAMPLE_USED: f32 = 44.0;
/// Width of the ring that shows the keyboard focus.
const RING: f32 = 3.0;

pub fn grey(colour: u32) -> Rgba {
    rgb(colour)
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
    let report = move |bounds, window: &mut Window, _: &mut App| {
        if focus.is_focused(window) && FOLLOW.take() {
            window.request_autoscroll(bounds);
        }
    };
    canvas(report, |_, (), _, _| ()).absolute().inset_0()
}

/// Scrolls vertically, follows the focus, and has a bar whenever there is more than fits.
pub fn scroller(id: &'static str, handle: &ScrollHandle, content: impl IntoElement) -> Div {
    const SPACE: Pixels = px(8.0);
    let own = handle.clone();
    let follow = move |_, window: &mut Window, cx: &mut App| {
        let Some(target) = window.take_autoscroll() else {
            return;
        };
        let (view, mut offset) = (own.bounds(), own.offset());
        if target.top() < view.top() + SPACE {
            offset.y += view.top() + SPACE - target.top();
        } else if target.bottom() > view.bottom() - SPACE {
            offset.y -= target.bottom() + SPACE - view.bottom();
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
                        bar.thumb(|s| s.bg(grey(FRAME)).radius(px(3.0)))
                            .thumb_hover(|s| s.bg(grey(DIM)).radius(px(3.0)))
                            .thumb_active(|s| s.bg(grey(TEXT)).radius(px(3.0)))
                    }),
            ),
        )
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

pub fn title(content: impl Into<SharedString>) -> impl IntoElement + Styled {
    text(content)
        .text_size(px(TITLE_TEXT))
        .line_height(px(TITLE_TEXT + 6.0))
        .font_weight(FontWeight::SEMIBOLD)
}

pub fn dim(content: impl Into<SharedString>) -> impl IntoElement + Styled {
    text(content).text_color(grey(DIM))
}

/// What can be pressed. The label is for screen readers.
pub fn control<I: Into<SharedString>, L: Into<SharedString>>(
    id: I,
    label: L,
    cx: &App,
) -> impl StatefulInteractiveElement + ParentElement + Styled + IntoElement + FluentBuilder + use<I, L>
{
    let id = id.into();
    let focus = focus_of(&id, cx);
    div()
        .id(id)
        .relative()
        .role(Role::Button)
        .aria_label(label.into())
        .test_support()
        .track_focus(&focus)
        .min_h(px(CONTROL))
        .min_w(px(CONTROL))
        .rounded(px(8.0))
        .cursor_pointer()
        .border(px(RING))
        .border_color(grey(GROUND).alpha(0.0))
        .hover(|s| s.bg(grey(RAISED)))
        .focus_visible(|s| s.border_color(grey(ACCENT)))
        .child(followed(focus))
}

/// A button with a frame and a text.
pub fn button<I: Into<SharedString>, L: Into<SharedString>>(
    id: I,
    label: L,
    cx: &App,
) -> impl StatefulInteractiveElement + ParentElement + Styled + IntoElement + FluentBuilder + use<I, L>
{
    let label = label.into();
    control(id, label.clone(), cx)
        .flex()
        .items_center()
        .justify_center()
        .child(framed().px_3().child(label))
}

/// A button with a frame, an icon and a text.
pub fn icon_button<I: Into<SharedString>, L: Into<SharedString>>(
    id: I,
    icon: IconName,
    label: L,
    cx: &App,
) -> impl StatefulInteractiveElement + ParentElement + Styled + IntoElement + FluentBuilder + use<I, L>
{
    let label = label.into();
    control(id, label.clone(), cx)
        .flex()
        .child(icon_face(icon, label))
}

/// The face of a button with an icon and a text.
pub fn icon_face(name: IconName, label: impl Into<SharedString>) -> Div {
    framed()
        .gap_2()
        .px_3()
        .child(icon(name))
        .child(div().min_w_0().child(label.into()))
}

pub fn icon(name: IconName) -> Svg {
    svg()
        .flex_none()
        .size(px(ICON))
        .path(name.path())
        .text_color(grey(TEXT))
}

/// The one button for what is most likely wanted. At most one per place.
pub fn main_button<I: Into<SharedString>, L: Into<SharedString>>(
    id: I,
    name: IconName,
    label: L,
    cx: &App,
) -> impl StatefulInteractiveElement + ParentElement + Styled + IntoElement + FluentBuilder + use<I, L>
{
    let label = label.into();
    let face = framed()
        .gap_2()
        .px_3()
        .justify_center()
        .bg(grey(TEXT))
        .text_color(grey(GROUND))
        .font_weight(FontWeight::SEMIBOLD)
        .child(icon(name).text_color(grey(GROUND)))
        .child(div().min_w_0().child(label.clone()));
    control(id, label, cx).flex().child(face)
}

/// The values of one setting, in one common frame, so that they do not look like buttons.
pub fn choices<E: IntoElement>(
    label: impl Into<SharedString>,
    values: impl IntoIterator<Item = E>,
) -> Stateful<Div> {
    let number = TEXTS.replace(TEXTS.get() + 1);
    div()
        .id(("choices", number))
        .role(Role::RadioGroup)
        .aria_label(label.into())
        .flex()
        .flex_wrap()
        .min_w_0()
        .max_w_full()
        .rounded(px(10.0))
        .border_1()
        .border_color(grey(FRAME))
        .bg(grey(EDGE_DARK))
        .children(values)
}

/// The values of one setting with its name in front.
pub fn named_choices<E: IntoElement>(
    label: impl Into<SharedString>,
    values: impl IntoIterator<Item = E>,
) -> Div {
    let label = label.into();
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .min_w_0()
        .max_w_full()
        .gap_2()
        .child(dim(label.clone()))
        .child(choices(label, values))
}

/// One value inside `choices`. The chosen one is marked by shape and colour.
pub fn choice<I: Into<SharedString>, L: Into<SharedString>>(
    id: I,
    label: L,
    is_chosen: bool,
    cx: &App,
) -> impl StatefulInteractiveElement + ParentElement + Styled + IntoElement + FluentBuilder + use<I, L>
{
    let label = label.into();
    choice_shown_as(id, label.clone(), label, is_chosen, cx)
}

/// A choice that shows something shorter than what screen readers hear.
pub fn choice_shown_as<I, L, S>(
    id: I,
    label: L,
    shown: S,
    is_chosen: bool,
    cx: &App,
) -> impl StatefulInteractiveElement + ParentElement + Styled + IntoElement + FluentBuilder + use<I, L, S>
where
    I: Into<SharedString>,
    L: Into<SharedString>,
    S: Into<SharedString>,
{
    let face = framed()
        .gap_2()
        .px_3()
        .map(|d| {
            if is_chosen {
                d.bg(grey(RAISED)).child(current_bar())
            } else {
                d.border_color(grey(FRAME).alpha(0.0))
            }
        })
        .child(div().min_w_0().child(shown.into()));
    control(id, label, cx)
        .aria_selected(is_chosen)
        .max_w_full()
        .child(face)
}

/// Something that is on or off, with a box that is ticked or empty.
pub fn toggle<I: Into<SharedString>, L: Into<SharedString>>(
    id: I,
    label: L,
    is_on: bool,
    cx: &App,
) -> impl StatefulInteractiveElement + ParentElement + Styled + IntoElement + FluentBuilder + use<I, L>
{
    let label = label.into();
    let icon = if is_on {
        IconName::SquareCheck
    } else {
        IconName::Square
    };
    control(id, label.clone(), cx)
        .aria_selected(is_on)
        .flex()
        .child(icon_face(icon, label).when(is_on, |d| d.bg(grey(RAISED))))
}

/// A field for one line of text.
pub fn field(
    id: &'static str,
    label: impl Into<SharedString>,
    state: &Entity<InputState>,
    window: &Window,
    cx: &App,
) -> Div {
    let input = Input::new(state)
        .id(id)
        .aria_label(label)
        .appearance(false)
        .text_size(px(SMALL_TEXT));
    ringed(state.focus_handle(cx), input, window)
}

/// A field for a text of several lines.
pub fn text_field(
    id: &'static str,
    label: impl Into<SharedString>,
    state: &Entity<TextareaState>,
    window: &Window,
    cx: &App,
) -> Div {
    let input = Textarea::new(state)
        .aria_label(label)
        .appearance(false)
        .h(px(TEXT_FIELD))
        .text_size(px(SMALL_TEXT));
    let input = div().id(id).test_support().w_full().child(input);
    ringed(state.focus_handle(cx), input, window)
}

fn ringed(focus: FocusHandle, input: impl IntoElement, window: &Window) -> Div {
    let is_focused = focus.is_focused(window);
    let face = framed().bg(grey(GROUND)).px_1().child(input);
    div()
        .relative()
        .min_h(px(CONTROL))
        .rounded(px(8.0))
        .border(px(RING))
        .border_color(grey(ACCENT).alpha(if is_focused { 1.0 } else { 0.0 }))
        .child(face)
        .child(followed(focus))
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
        .h(px(18.0))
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
        Some(hex) => number_of(hex),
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
        .self_start()
        .p(px(side / 12.0))
        .rounded(px(10.0))
        .bg(grey(TILE))
        .child(square)
}

fn number_of(hex: &str) -> u32 {
    u32::from_str_radix(&hex[1..], 16).expect("always #RRGGBB")
}

fn cross() -> impl IntoElement {
    let paint = |bounds: Bounds<Pixels>, (), window: &mut Window, _: &mut App| {
        let mut line = PathBuilder::stroke(px(3.0));
        line.move_to(bounds.origin + point(px(0.0), bounds.size.height));
        line.line_to(bounds.origin + point(bounds.size.width, px(0.0)));
        if let Ok(line) = line.build() {
            window.paint_path(line, grey(EDGE_DARK));
        }
    };
    canvas(|_, _, _| (), paint).size_full()
}

/// A small square in a colour, beside a name.
pub fn spot(colour: Option<Lab>) -> Div {
    div()
        .flex_none()
        .size(px(18.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(grey(FRAME))
        .when_some(colour, |d, colour| {
            d.bg(rgb(number_of(&screen_hex(colour))))
        })
}

/// Shadow, base and highlight of an area side by side. The base takes the most room.
pub fn band(words: &Words, tones: Option<&Tones>) -> Div {
    let parts = tones.map_or(vec![], |t| {
        vec![(t.shadow, 1.0), (Some(t.base), 2.0), (t.highlight, 1.0)]
    });
    let parts = parts.into_iter().filter_map(|(colour, share)| {
        let part = div().h_full().w_0().flex_grow(share);
        Some(part.bg(rgb(number_of(&screen_hex(colour?)))))
    });
    let inside = div()
        .flex()
        .items_center()
        .justify_center()
        .size_full()
        .children(parts)
        .when(tones.is_none(), |d| {
            d.bg(grey(GROUND)).child(dim(words.get("sample-none")))
        });
    div()
        .h(px(BAND))
        .p(px(5.0))
        .rounded(px(8.0))
        .bg(grey(TILE))
        .child(inside)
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
    let name = match drops {
        Some(_) => big(paint.name.clone()).into_any_element(),
        None => title(paint.name.clone()).into_any_element(),
    };
    let about = about_paint(words, paint, name, !paint.owned);
    let amount = drops.map(|n| {
        div()
            .flex_none()
            .w(px(DROPS))
            .child(big(n.to_string()))
            .child(dim(words.count("drops", n.into())))
    });
    div().flex().min_w_0().gap_3().children(amount).child(about)
}

/// A paint in a list where none is owned, so it is not marked.
pub fn paint_to_buy(words: &Words, paint: &ResolvedPaint) -> Div {
    let name = title(paint.name.clone()).into_any_element();
    about_paint(words, paint, name, false)
}

fn about_paint(words: &Words, paint: &ResolvedPaint, name: AnyElement, is_missing: bool) -> Div {
    let marks = [(is_missing, "not-owned"), (paint.rough, "rough")];
    let marks: Vec<_> = marks.into_iter().filter(|(applies, _)| *applies).collect();
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(name)
        .child(text(paint.code.clone()))
        .child(dim(words.origin(paint)))
        .when(!marks.is_empty(), |d| {
            let marks = marks.iter().map(|(_, key)| mark(words.get(key)));
            d.child(div().flex().flex_wrap().gap_2().pt_1().children(marks))
        })
}

/// What a mix is made of.
pub fn paints(words: &Words, recipe: &Recipe) -> Div {
    let lines = recipe.ingredients.iter();
    let lines = lines.map(|i| paint_line(words, &i.paint, Some(i.drops)));
    div().flex().flex_col().min_w_0().gap_4().children(lines)
}
