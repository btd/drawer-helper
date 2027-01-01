//! What pages are made of. Pages arrange these and never change how they look.

use std::cell::Cell;

use gpui_kit::{
    AnyView, App, Div, Entity, FocusHandle, Focusable as _, Role, ScrollHandle, SharedString,
    Stateful, StyleRefinement, Svg, TestSupportExt as _, Window,
    base::ObservedElement,
    component::{
        input::{Input, InputState, Textarea, TextareaState},
        tooltip::Tooltip,
    },
    div,
    prelude::*,
    svg,
};

use super::{focus_of, followed, foundation::*, number, scroller, text};
use crate::icons::IconName;

/// What can be pressed. A page adds what happens then.
pub type Pressable = ObservedElement<Stateful<Div>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Main,
    Button,
    Quiet,
    Choice,
    OnOff,
    Field,
    Row,
    /// A preview or a card.
    Picture,
}

impl Kind {
    pub const ALL: [Self; 8] = [
        Self::Main,
        Self::Button,
        Self::Quiet,
        Self::Choice,
        Self::OnOff,
        Self::Field,
        Self::Row,
        Self::Picture,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Rest,
    Hovered,
    Pressed,
    Focused,
}

impl State {
    pub const ALL: [Self; 4] = [Self::Rest, Self::Hovered, Self::Pressed, Self::Focused];
}

/// How an element looks in one state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Faces {
    pub fill: Option<Colour>,
    pub text: Colour,
    /// Around the element, for the focus.
    pub outer_ring: Option<Colour>,
    /// Around the chosen picture or card.
    pub inner_ring: Option<Colour>,
}

pub fn faces(kind: Kind, state: State, is_selected: bool) -> Faces {
    let usual = match state {
        State::Rest | State::Focused => None,
        State::Hovered => Some(HOVER),
        State::Pressed => Some(SELECTED),
    };
    let is_filled = is_selected && matches!(kind, Kind::Choice | Kind::Row);
    let fill = match kind {
        Kind::Main if usual.is_some() => Some(QUIET),
        Kind::Main => Some(TEXT),
        Kind::Button => usual.or(Some(CONTROL)),
        Kind::Field => Some(FIELD),
        _ if is_filled => Some(SELECTED),
        _ => usual,
    };
    let text = match kind {
        Kind::Main => GROUND,
        Kind::Choice | Kind::Row if !is_selected => QUIET,
        _ => TEXT,
    };
    Faces {
        fill,
        text,
        outer_ring: (state == State::Focused).then_some(ACCENT),
        inner_ring: (is_selected && kind == Kind::Picture).then_some(ACCENT),
    }
}

thread_local! {
    static POSE: Cell<Option<State>> = const { Cell::new(None) };
}

/// Draws elements as if they were in this state, for the sheet.
pub fn posed<E>(state: State, draw: impl FnOnce() -> E) -> E {
    POSE.set(Some(state));
    let drawn = draw();
    POSE.set(None);
    drawn
}

fn filled(style: StyleRefinement, faces: Faces) -> StyleRefinement {
    match faces.fill {
        Some(fill) => style.bg(fill),
        None => style,
    }
}

/// The state that is drawn, and whether it is only posed.
pub(super) fn pose() -> Option<State> {
    POSE.get()
}

/// Can have the focus, which is shown by a ring.
fn focusable(id: SharedString, label: SharedString, ring: Option<Colour>, cx: &App) -> Pressable {
    let focus = focus_of(&id, cx);
    div()
        .id(id)
        .relative()
        .flex()
        .role(Role::Button)
        .aria_label(label)
        .test_support()
        .track_focus(&focus)
        .min_h(PRESS)
        .min_w(PRESS)
        .rounded(CORNER + RING)
        .border(RING)
        .map(|d| match ring {
            Some(ring) => d.border_color(ring),
            None => d.border_color(gpui_kit::transparent_black()),
        })
        .focus_visible(|s| s.border_color(ACCENT))
        .child(followed(focus))
}

/// The ring of the focus with a face inside, which shows the pointer and the press. The ring lies
/// outside of the element's place, so that faces line up with texts and keep the given distances.
pub(super) fn pressable(
    kind: Kind,
    id: SharedString,
    label: SharedString,
    is_selected: bool,
    face: Div,
    cx: &App,
) -> Pressable {
    let pose = POSE.get();
    let of = |state| faces(kind, state, is_selected);
    let shown = of(pose.unwrap_or(State::Rest));
    let face = face
        .id("face")
        .text_color(shown.text)
        .when_some(shown.fill, |d, fill| d.bg(fill))
        .when(pose.is_none(), |d| {
            d.group_hover(id.clone(), |s| filled(s, of(State::Hovered)))
                .group_active(id.clone(), |s| filled(s, of(State::Pressed)))
        });
    focusable(id.clone(), label, shown.outer_ring, cx)
        .group(id)
        .cursor_pointer()
        // In a track, the rings are the distance to its edge.
        .when(kind != Kind::Choice, |d| d.m(-RING))
        .child(face)
}

fn face() -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .flex_1()
        .min_w_0()
        .min_h(FACE)
        .gap(GROUP)
        .px(INSIDE)
        .rounded(CORNER)
}

fn words(content: SharedString) -> Div {
    div().min_w_0().child(content)
}

/// Name of the place or area.
pub fn large(content: impl Into<SharedString>) -> impl IntoElement + Styled {
    Style::Large.on(text(content))
}

/// Name of a group, or of a paint in a recipe.
pub fn heading(content: impl Into<SharedString>) -> impl IntoElement + Styled {
    Style::Heading.on(text(content))
}

/// A name in normal text.
pub fn name(content: impl Into<SharedString>) -> impl IntoElement + Styled {
    Style::Normal.on(text(content)).font_weight(STRONG)
}

pub fn normal(content: impl Into<SharedString>) -> impl IntoElement + Styled {
    Style::Normal.on(text(content))
}

/// Explains or repeats.
pub fn note(content: impl Into<SharedString>) -> impl IntoElement + Styled {
    normal(content).text_color(QUIET)
}

/// A secondary line.
pub fn small(content: impl Into<SharedString>) -> impl IntoElement + Styled {
    Style::Small.on(text(content)).text_color(QUIET)
}

pub fn icon(name: IconName, colour: Colour) -> Svg {
    svg()
        .flex_none()
        .size(ICON)
        .path(name.path())
        .text_color(colour)
}

fn with_icon(
    kind: Kind,
    id: impl Into<SharedString>,
    name: IconName,
    label: impl Into<SharedString>,
    shown: Option<SharedString>,
    cx: &App,
) -> Pressable {
    let label = label.into();
    let colour = faces(kind, State::Rest, false).text;
    let face = face()
        .child(icon(name, colour))
        .child(words(shown.unwrap_or_else(|| label.clone())))
        .when(kind == Kind::Main, |d| d.font_weight(STRONG));
    pressable(kind, id.into(), label, false, face, cx)
}

/// For what is most likely wanted. At most one per place.
pub fn main_button(
    id: impl Into<SharedString>,
    name: IconName,
    label: impl Into<SharedString>,
    cx: &App,
) -> Pressable {
    with_icon(Kind::Main, id, name, label, None, cx)
}

/// For everything that changes something.
pub fn button(
    id: impl Into<SharedString>,
    name: IconName,
    label: impl Into<SharedString>,
    cx: &App,
) -> Pressable {
    with_icon(Kind::Button, id, name, label, None, cx)
}

/// A normal button with a shorter text than what screen readers hear, for one of several lines.
pub fn button_shown_as(
    id: impl Into<SharedString>,
    name: IconName,
    label: impl Into<SharedString>,
    shown: impl Into<SharedString>,
    cx: &App,
) -> Pressable {
    with_icon(Kind::Button, id, name, label, Some(shown.into()), cx)
}

/// Plus or minus.
pub fn sign_button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    sign: impl Into<SharedString>,
    cx: &App,
) -> Pressable {
    let face = Style::Large.on(face().px(TIGHT).size(SIGN));
    let face = face.child(words(sign.into()));
    pressable(Kind::Button, id.into(), label.into(), false, face, cx).flex_none()
}

/// Only in the top bar, in the heading of a panel, in the bar on a picture and in a message.
pub fn quiet_button(
    id: impl Into<SharedString>,
    name: IconName,
    label: impl Into<SharedString>,
    cx: &App,
) -> Pressable {
    with_icon(Kind::Quiet, id, name, label, None, cx)
}

/// Lies at the bottom of a `tick_card` that has room for it, and is pressed on its own.
pub fn card_button(
    id: impl Into<SharedString>,
    name: IconName,
    label: impl Into<SharedString>,
    cx: &App,
) -> Pressable {
    let label = label.into();
    let face = Style::Small.on(face().justify_start().gap(TIGHT).px(TIGHT));
    let face = face.child(icon(name, TEXT)).child(words(label.clone()));
    pressable(Kind::Quiet, id.into(), label, false, face, cx)
        .occlude()
        .absolute()
        .left_0()
        .bottom_0()
        .w(TICK_CARD + RING * 2.0)
}

/// Without a text. The label appears under the pointer.
pub fn bare_button(
    id: impl Into<SharedString>,
    name: IconName,
    label: impl Into<SharedString>,
    cx: &App,
) -> Pressable {
    let label = label.into();
    let face = face().px(TIGHT).child(icon(name, TEXT));
    pressable(Kind::Quiet, id.into(), label.clone(), false, face, cx).tooltip(tooltip(label))
}

/// A name that appears under the pointer.
pub fn tooltip(label: SharedString) -> impl Fn(&mut Window, &mut App) -> AnyView {
    move |window, cx| {
        let shown = Tooltip::new(label.clone()).border(gpui_kit::px(0.0));
        let shown = Style::Small.on(shown.shadow_none()).px(GROUP).py(TIGHT);
        shown.build(window, cx)
    }
}

/// The values of one setting in one track, so that they do not look like buttons.
pub fn choices<E: IntoElement>(
    label: impl Into<SharedString>,
    values: impl IntoIterator<Item = E>,
) -> Stateful<Div> {
    div()
        .id(("choices", number()))
        .role(Role::RadioGroup)
        .aria_label(label.into())
        .flex()
        .flex_wrap()
        .min_w_0()
        .max_w_full()
        .rounded(CORNER + RING)
        .bg(FIELD)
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
        .gap(GROUP)
        .child(note(label.clone()))
        .child(choices(label, values))
}

/// One value inside `choices`.
pub fn choice(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    is_chosen: bool,
    cx: &App,
) -> Pressable {
    let label = label.into();
    choice_shown_as(id, label.clone(), label, is_chosen, cx)
}

/// A choice that shows something shorter than what screen readers hear.
pub fn choice_shown_as(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    shown: impl Into<SharedString>,
    is_chosen: bool,
    cx: &App,
) -> Pressable {
    let face = face().child(words(shown.into()));
    pressable(Kind::Choice, id.into(), label.into(), is_chosen, face, cx).aria_selected(is_chosen)
}

/// Something that is on or off.
pub fn toggle(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    is_on: bool,
    cx: &App,
) -> Pressable {
    let label = label.into();
    let shown = if is_on {
        IconName::SquareCheck
    } else {
        IconName::Square
    };
    let face = face()
        .px(GROUP)
        .child(icon(shown, TEXT))
        .child(words(label.clone()));
    pressable(Kind::OnOff, id.into(), label, is_on, face, cx).aria_selected(is_on)
}

/// For one line of text. The icon says what it is for.
pub fn field(
    id: &'static str,
    label: impl Into<SharedString>,
    name: IconName,
    state: &Entity<InputState>,
    window: &Window,
    cx: &App,
) -> Div {
    let [size, _] = Style::Normal.size();
    let input = Input::new(state)
        .id(id)
        .aria_label(label)
        .appearance(false)
        .px(GROUP)
        .text_size(gpui_kit::px(size));
    let content = div()
        .flex()
        .items_center()
        .flex_1()
        .min_w_0()
        .pl(INSIDE)
        .child(icon(name, QUIET))
        .child(input);
    typed(state.focus_handle(cx), content, window)
}

/// For a text of several lines.
pub fn tall_field(
    id: &'static str,
    label: impl Into<SharedString>,
    state: &Entity<TextareaState>,
    window: &Window,
    cx: &App,
) -> Div {
    let [size, _] = Style::Normal.size();
    let input = Textarea::new(state)
        .aria_label(label)
        .appearance(false)
        .h(TALL_FIELD)
        .text_size(gpui_kit::px(size));
    let input = div().id(id).test_support().w_full().child(input);
    typed(state.focus_handle(cx), input, window)
}

fn typed(focus: FocusHandle, content: impl IntoElement, window: &Window) -> Div {
    let state = match POSE.get() {
        Some(state) => state,
        None if focus.is_focused(window) => State::Focused,
        None => State::Rest,
    };
    let shown = faces(Kind::Field, state, false);
    let inside = div()
        .flex()
        .items_center()
        .flex_1()
        .min_w_0()
        .min_h(FACE)
        .rounded(CORNER)
        .when_some(shown.fill, |d, fill| d.bg(fill))
        .child(content);
    div()
        .relative()
        .flex()
        .min_h(PRESS)
        .min_w_0()
        .m(-RING)
        .rounded(CORNER + RING)
        .border(RING)
        .map(|d| match shown.outer_ring {
            Some(ring) => d.border_color(ring),
            None => d.border_color(gpui_kit::transparent_black()),
        })
        .child(inside)
        .child(followed(focus))
}

/// On a picture. Takes the presses that hit it.
pub fn bar(choices: Option<Stateful<Div>>, buttons: Vec<Pressable>) -> Div {
    let buttons = (!buttons.is_empty()).then(|| {
        let buttons = buttons.into_iter();
        div()
            .flex()
            .flex_wrap()
            .min_w_0()
            .gap(RING + RING)
            .children(buttons)
    });
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_center()
        .max_w_full()
        .gap_x(GROUP)
        .gap_y(TIGHT)
        .p(TIGHT)
        .when(buttons.is_some(), |d| d.pr(GROUP))
        .rounded(CORNER_LARGE)
        .bg(OVER_ALL)
        .occlude()
        .children(choices)
        .children(buttons)
}

/// An area with content.
pub fn panel() -> Div {
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .gap(AROUND)
        .p(AROUND)
        .rounded(CORNER_LARGE)
        .bg(PANEL)
}

/// An area whose content scrolls.
pub fn scrolled_panel(id: &'static str, handle: &ScrollHandle, content: Div) -> Div {
    let content = content.flex().flex_col().min_w_0().gap(AROUND).p(AROUND);
    scroller(id, handle, content)
        .rounded(CORNER_LARGE)
        .bg(PANEL)
}

/// For a picture that reaches the edges, and the bar on it.
pub fn picture_panel() -> Div {
    div()
        .relative()
        .flex()
        .flex_col()
        .min_w_0()
        .min_h_0()
        // With the ring of the focus, enough for a picture not to stick out of the round corners.
        .p(THIN)
        .rounded(CORNER_LARGE)
        .bg(PANEL)
}

/// A picture to work in. A page adds the picture and what happens when it is pressed.
pub fn work_picture(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    cx: &App,
) -> Pressable {
    let ring = POSE.get().filter(|s| *s == State::Focused).map(|_| ACCENT);
    focusable(id.into(), label.into(), ring, cx)
        .flex_1()
        .min_h_0()
        .w_full()
}

/// Over the whole window, while files are dragged over it.
pub fn cover(name: IconName, content: impl Into<SharedString>) -> Div {
    const HIDES: f32 = 0.9;
    let card = div()
        .flex()
        .items_center()
        .min_w_0()
        .gap(INSIDE)
        .p(APART)
        .rounded(CORNER_LARGE)
        .bg(OVER_ALL)
        .child(icon(name, TEXT))
        .child(large(content));
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .p(AROUND)
        .bg(gpui_kit::Hsla::from(GROUND).alpha(HIDES))
        .child(card)
}

/// The name of a panel with what can be done with it.
pub fn panel_heading(name: impl Into<SharedString>, buttons: Vec<Pressable>) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .min_w_0()
        .when(!buttons.is_empty(), |d| d.min_h(FACE))
        .gap(GROUP)
        .child(div().flex_1().min_w(NAME).child(heading(name)))
        .children(buttons)
}

/// Between groups inside a panel, where distance is not enough.
pub fn line() -> Div {
    div().flex_none().w_full().h(THIN).bg(LINE)
}

/// One sentence and what can be done, as quiet buttons. Stays until it is solved or closed.
pub fn message(
    name: IconName,
    content: impl Into<SharedString>,
    detail: Option<SharedString>,
    actions: Vec<Pressable>,
) -> Div {
    let texts = div()
        .flex_1()
        .min_w(NAME)
        .child(normal(content))
        .children(detail.map(small));
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .min_w_0()
        .gap(INSIDE)
        .p(INSIDE)
        .rounded(CORNER_LARGE)
        .bg(OVER_ALL)
        .child(icon(name, TEXT))
        .child(texts)
        .children(actions)
}

/// Such as "Not owned".
pub fn mark(content: impl Into<SharedString>) -> impl IntoElement {
    div()
        .flex_none()
        .px(GROUP)
        .rounded(CORNER_SMALL)
        .bg(SELECTED)
        .child(Style::Small.on(text(content)))
}
