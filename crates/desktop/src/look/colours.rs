//! Colours, paints and pictures. They are never tinted or dimmed to show a state.

use std::sync::Arc;

use gpui_kit::{
    AnyElement, App, Bounds, Corners, Div, ObjectFit, PathBuilder, Pixels, RenderImage, Role,
    ScrollHandle, SharedString, Stateful, StyleRefinement, TestSupportExt as _, Window, canvas,
    component::scroll::{Scrollbar, ScrollbarMode},
    div, img, point,
    prelude::*,
    px,
};
use paint_core::{
    catalogue::{ColourUsed, ResolvedPaint},
    colour::{Lab, screen_hex},
    look::Look,
    plan::{Step, Tones},
};

use super::{
    elements::{
        Kind, Pressable, State, faces, heading, icon, large, mark, name, normal, pose, pressable,
        small, tooltip,
    },
    foundation::*,
    number,
    paints::{Sample, surface},
};
use crate::{icons::IconName, words::Words};

/// A colour below this contrast to what it lies on has an edge.
const VISIBLE: f64 = 1.5;

/// Whether a colour would disappear on this surface.
pub fn needs_edge(colour: Colour, on: Surface) -> bool {
    colour.contrast(on.colour()) < VISIBLE
}

fn on_screen(colour: Lab) -> Colour {
    let hex = screen_hex(colour);
    Colour(u32::from_str_radix(&hex[1..], 16).expect("always #RRGGBB"))
}

fn named(words: &Words, sample: Sample) -> String {
    let colour = match sample.colour.map(screen_hex) {
        Some(hex) => words.with("sample", [("colour", hex.as_str().into())]),
        None => words.get("sample-none"),
    };
    match words.look(sample.look) {
        Some(look) => {
            let args = [("colour", colour.into()), ("look", look.into())];
            words.with("sample-look", args)
        }
        None => colour,
    }
}

/// The thin edge around a colour, on top of it.
fn edge(is_shown: bool) -> Div {
    div()
        .absolute()
        .inset_0()
        .rounded(CORNER)
        .border(THIN)
        .map(|d| match is_shown {
            true => d.border_color(EDGE),
            false => d.border_color(gpui_kit::transparent_black()),
        })
}

/// Colours that touch, each with its share of the width, with one edge around all of them.
fn touching(parts: &[(Sample, f32)], on: Surface) -> Div {
    let colours = parts.iter().filter_map(|(sample, _)| sample.colour);
    let has_edge = colours.map(on_screen).any(|colour| needs_edge(colour, on));
    plain(parts).when(has_edge, |d| d.child(edge(true)))
}

fn plain(parts: &[(Sample, f32)]) -> Div {
    let last = parts.len().saturating_sub(1);
    let shown = parts.iter().enumerate().map(|(index, (sample, share))| {
        let corner = |is_outside| if is_outside { CORNER } else { px(0.0) };
        let (left, right) = (corner(index == 0), corner(index == last));
        let corners = Corners {
            top_left: left,
            top_right: right,
            bottom_right: right,
            bottom_left: left,
        };
        div()
            .relative()
            .h_full()
            .w_0()
            .flex_grow(*share)
            .rounded_l(left)
            .rounded_r(right)
            .when_some(sample.colour, |d, colour| d.bg(on_screen(colour)))
            .when(!sample.look.is_flat(), |d| {
                d.child(surface(*sample, corners))
            })
    });
    div().relative().flex().size_full().children(shown)
}

/// Crossed out, because there is no colour.
fn none(look: Look) -> Div {
    let cross = |bounds: Bounds<Pixels>, (), window: &mut Window, _: &mut App| {
        let mut line = PathBuilder::stroke(RING);
        let inset = CORNER;
        line.move_to(bounds.bottom_left() + point(inset, -inset));
        line.line_to(bounds.top_right() + point(-inset, inset));
        if let Ok(line) = line.build() {
            window.paint_path(line, gpui_kit::Rgba::from(EDGE));
        }
    };
    div()
        .size_full()
        .rounded(CORNER)
        .border(THIN)
        .border_color(EDGE)
        .bg(FIELD)
        .relative()
        .when(!look.is_flat(), |d| {
            let sample = Sample { colour: None, look };
            d.child(surface(sample, Corners::all(CORNER)))
        })
        .child(canvas(|_, _, _| (), cross).absolute().inset_0())
}

fn face(sample: Sample, on: Surface) -> Div {
    match sample.colour {
        Some(_) => touching(&[(sample, 1.0)], on),
        None => none(sample.look),
    }
}

/// Tells screen readers the colour that is drawn.
fn told(words: &Words, sample: Sample, face: Div) -> impl IntoElement + use<> {
    div()
        .id(("colour", number()))
        .role(Role::Image)
        .aria_label(named(words, sample))
        .test_support()
        .size_full()
        .child(face)
}

/// A square with a colour or a paint, crossed out without a colour.
pub fn colour(words: &Words, shown: impl Into<Sample>, side: Pixels, on: Surface) -> Div {
    let shown = shown.into();
    div()
        .flex_none()
        .size(side)
        .child(told(words, shown, face(shown, on)))
}

/// A field with a colour or a paint over the full width.
pub fn wide_colour(words: &Words, shown: impl Into<Sample>, height: Pixels, on: Surface) -> Div {
    let shown = shown.into();
    div()
        .flex_none()
        .w_full()
        .h(height)
        .child(told(words, shown, face(shown, on)))
}

/// Beside a name.
pub fn dot(colour: Option<Lab>, on: Surface) -> Div {
    div()
        .flex_none()
        .size(DOT)
        .rounded(CORNER_SMALL)
        .map(|d| match colour.map(on_screen) {
            Some(colour) => d.bg(colour).when(needs_edge(colour, on), |d| {
                d.border(THIN).border_color(EDGE)
            }),
            None => d.border(THIN).border_color(EDGE),
        })
}

/// Two colours that touch, such as mix and wanted colour. When they look the same, it is one field.
pub fn pair<T: Into<Sample>>(
    words: &Words,
    halves: [(String, T); 2],
    height: Pixels,
    on: Surface,
) -> Stateful<Div> {
    let halves = halves.map(|(name, shown)| (name, shown.into()));
    let heard = halves
        .each_ref()
        .map(|(name, sample)| format!("{name}: {}", named(words, *sample)));
    let [(first_name, first), (second_name, second)] = halves;
    let names = [first_name, second_name];
    let seen = |sample: Sample| (sample.colour.map(on_screen), sample.look);
    let is_same = seen(first) == seen(second);
    let parts: &[_] = if is_same {
        &[(first, 1.0)]
    } else {
        &[(first, 1.0), (second, 1.0)]
    };
    let names = if is_same {
        vec![words.list(&names)]
    } else {
        names.to_vec()
    };
    let names = names
        .into_iter()
        .map(|name| div().flex_1().min_w_0().child(small(name)));
    let field = div()
        .id(("pair", number()))
        .role(Role::Image)
        .aria_label(heard.join(". "))
        .test_support()
        .flex_none()
        .h(height)
        .child(touching(parts, on));
    div()
        .id(("named-pair", number()))
        .flex()
        .flex_col()
        .min_w_0()
        .gap(TIGHT)
        .child(field)
        .child(div().flex().gap(TIGHT).children(names))
}

/// One of a list, such as an area, with its colour. The edge of the colour follows what the row
/// lies on while it is pointed at, pressed or chosen.
pub fn row(
    words: &Words,
    id: impl Into<SharedString>,
    given: Option<Lab>,
    name: impl Into<SharedString>,
    is_selected: bool,
    cx: &App,
) -> Pressable {
    let (id, name) = (id.into(), name.into());
    let surface = |state| match state {
        _ if is_selected => Surface::Selected,
        State::Rest | State::Focused => Surface::Panel,
        State::Hovered => Surface::Hover,
        State::Pressed => Surface::Selected,
    };
    let drawn = match given {
        None => none(Look::Flat),
        Some(given) => {
            let colour = on_screen(given);
            let is_hidden = |state| needs_edge(colour, surface(state));
            let edged = |s: StyleRefinement, state| match is_hidden(state) {
                true => s.border_color(EDGE),
                false => s,
            };
            let edge = edge(is_hidden(pose().unwrap_or(State::Rest)))
                .id("edge")
                .when(pose().is_none(), |d| {
                    d.group_hover(id.clone(), |s| edged(s, State::Hovered))
                        .group_active(id.clone(), |s| edged(s, State::Pressed))
                });
            plain(&[(given.into(), 1.0)]).child(edge)
        }
    };
    let colour = div()
        .flex_none()
        .size(COLOUR_SMALL)
        .child(told(words, given.into(), drawn));
    let text = div().min_w_0().font_weight(STRONG).child(name.clone());
    let face = div()
        .flex()
        .flex_1()
        .items_center()
        .min_w_0()
        .gap(INSIDE)
        .pl(RING)
        .pr(INSIDE)
        .rounded(CORNER)
        .child(colour)
        .child(text);
    pressable(Kind::Row, id, name, is_selected, face, cx)
        .min_h(ROW)
        .aria_selected(is_selected)
}

/// The colours of an area in painting order. The base takes the most room.
pub fn tones(tones: Option<&Tones>, height: Pixels, on: Surface) -> Div {
    let face = match tones {
        None => none(Look::Flat),
        Some(tones) => {
            let share = |step| if step == Step::Base { 2.0 } else { 1.0 };
            let all = tones.all().map(|(step, c)| (c.into(), share(step)));
            touching(&all.collect::<Vec<_>>(), on)
        }
    };
    div().flex_none().w_full().h(height).child(face)
}

/// Name, code, manufacturer, range and type, in a recipe with the drops in front.
pub fn paint(words: &Words, paint: &ResolvedPaint, drops: Option<u8>) -> Div {
    let title = match drops {
        Some(_) => heading(paint.name.clone()).into_any_element(),
        None => name(paint.name.clone()).into_any_element(),
    };
    let amount = drops.map(|n| {
        div()
            .flex_none()
            .w(DROPS)
            .child(large(n.to_string()))
            .child(small(words.count("drops", n.into())))
    });
    let about = about(words, paint, title, !paint.owned, true);
    div()
        .flex()
        .min_w_0()
        .gap(INSIDE)
        .children(amount)
        .child(about)
}

/// A paint in a list where none is owned, so it is not marked.
pub fn paint_to_buy(words: &Words, paint: &ResolvedPaint) -> Div {
    let title = name(paint.name.clone()).into_any_element();
    about(words, paint, title, false, true)
}

/// A paint beside which both its colours are shown.
pub fn paint_to_refine(words: &Words, paint: &ResolvedPaint) -> Div {
    let title = name(paint.name.clone()).into_any_element();
    about(words, paint, title, !paint.owned, false)
}

fn about(
    words: &Words,
    paint: &ResolvedPaint,
    title: AnyElement,
    is_missing: bool,
    has_source: bool,
) -> Div {
    let is_from = |source| has_source && !paint.rough && paint.colour_used == Some(source);
    let marks = [
        (is_missing, "not-owned"),
        (paint.owned && !paint.in_use, "not-used"),
        (paint.rough, "rough"),
        (is_from(ColourUsed::Estimated), "estimated"),
        (is_from(ColourUsed::Chart), "from-catalogue"),
    ];
    let marks = marks.into_iter().filter(|(applies, _)| *applies);
    // Beside the code, so that a card with a mark is not higher than the others.
    let code = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(GROUP)
        .child(normal(paint.code.clone()))
        .children(marks.map(|(_, key)| mark(words.get(key))));
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(title)
        .child(code)
        .child(small(words.origin(paint)))
}

/// What a preview or a card shows of a picture.
pub enum Picture {
    Waiting,
    Shown(Arc<RenderImage>),
    Damaged,
    /// Something else that can be chosen in the same place.
    Icon(IconName),
}

fn filling(picture: Picture, corner: Pixels) -> Div {
    let middle = |name| {
        let icon = icon(name, QUIET);
        div().flex().items_center().justify_center().child(icon)
    };
    let shown = match picture {
        Picture::Waiting => div(),
        Picture::Damaged => middle(IconName::ImageOff),
        Picture::Icon(name) => middle(name),
        Picture::Shown(image) => {
            let image = img(image).absolute().inset_0().size_full();
            let image = image.object_fit(ObjectFit::Cover).rounded(corner);
            div().relative().overflow_hidden().child(image)
        }
    };
    shown.size_full().rounded(corner).bg(CONTROL)
}

/// The ring of what is chosen lies inside that of the focus, with a gap between them.
fn ringed(
    id: SharedString,
    label: SharedString,
    is_selected: bool,
    content: Div,
    corner: Pixels,
    cx: &App,
) -> Pressable {
    let ring = faces(Kind::Picture, State::Rest, is_selected);
    let inside = div()
        .flex()
        .flex_1()
        .min_w_0()
        .border(RING)
        .rounded(corner + RING)
        .map(|d| match ring.inner_ring {
            Some(ring) => d.border_color(ring),
            None => d.border_color(gpui_kit::transparent_black()),
        })
        .child(content);
    let face = div()
        .flex()
        .flex_1()
        .min_w_0()
        .p(RING_GAP)
        .rounded(corner + RING + RING_GAP)
        .child(inside);
    pressable(Kind::Picture, id, label, is_selected, face, cx)
        .m(-(RING + RING_GAP + RING))
        .rounded(corner + RING + RING_GAP + RING)
        .aria_selected(is_selected)
}

/// A small picture to choose. The label appears under the pointer.
pub fn preview(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    picture: Picture,
    is_selected: bool,
    cx: &App,
) -> Pressable {
    let label = label.into();
    let content = div().size(PREVIEW).child(filling(picture, CORNER));
    ringed(id.into(), label.clone(), is_selected, content, CORNER, cx)
        .flex_none()
        .tooltip(tooltip(label))
}

/// A small picture beside a text. It is not pressed.
pub fn thumbnail(picture: Picture) -> Div {
    let picture = filling(picture, CORNER);
    div().flex_none().size(THUMBNAIL).child(picture)
}

/// All previews in one row, which scrolls sideways and follows the focus.
pub fn preview_row(
    handle: &ScrollHandle,
    label: impl Into<SharedString>,
    previews: Vec<Pressable>,
) -> Div {
    let own = handle.clone();
    let follow = move |_, window: &mut Window, cx: &mut App| {
        let Some(target) = window.take_autoscroll() else {
            return;
        };
        let (view, mut offset) = (own.bounds(), own.offset());
        let seen = window.content_mask().bounds;
        // What is around the row has to bring it into view first.
        if target.top() < seen.top() || target.bottom() > seen.bottom() {
            window.request_autoscroll(target);
        }
        if target.left() < view.left() {
            offset.x += view.left() - target.left();
        } else if target.right() > view.right() {
            offset.x -= target.right() - view.right();
        } else {
            return;
        }
        own.set_offset(offset);
        window.defer(cx, |window, _| window.refresh());
    };
    let around = RING + RING_GAP + RING;
    let previews = div()
        .id("previews")
        .role(Role::RadioGroup)
        .aria_label(label.into())
        .test_support()
        .flex()
        .gap(GROUP)
        .p(around)
        // The scroll bar lies below the previews.
        .pb(around + GROUP)
        .overflow_x_scroll()
        .track_scroll(handle)
        .children(previews);
    let bar = Scrollbar::horizontal(handle)
        .id("previews-bar")
        .mode(ScrollbarMode::Always);
    div()
        .relative()
        .flex_none()
        .min_w_0()
        .child(previews)
        .child(canvas(follow, |_, (), _, _| ()).absolute().size_0())
        .child(div().absolute().inset_0().child(bar))
}

/// Something with more content that can be chosen inside a panel, such as a recipe.
pub fn card(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    is_selected: bool,
    content: Div,
    cx: &App,
) -> Pressable {
    let content = content
        .flex_1()
        .min_w_0()
        .p(INSIDE)
        .rounded(CORNER)
        .bg(CONTROL);
    ringed(id.into(), label.into(), is_selected, content, CORNER, cx)
}

/// What a `card` shows, where nothing can be chosen.
pub fn tile(content: Div) -> Div {
    div().flex().min_w_0().child(
        content
            .flex_1()
            .min_w_0()
            .p(INSIDE)
            .rounded(CORNER)
            .bg(CONTROL),
    )
}

/// What small cards that stand together say. Each of them has room for the longest, so that all are
/// of one size.
#[derive(Clone, Debug, Default)]
pub struct Room {
    /// Name of each card, and what is to be known about it.
    pub texts: Vec<(SharedString, Option<SharedString>)>,
    /// Some of them can have a `card_button`.
    pub has_button: bool,
}

/// A small picture to switch on or off, with its name and what is to be known about it.
pub fn tick_card(
    id: impl Into<SharedString>,
    title: impl Into<SharedString>,
    about: Option<SharedString>,
    picture: Picture,
    is_on: bool,
    room: &Room,
    cx: &App,
) -> Pressable {
    let (label, content) = titled(title.into(), about, picture, Some(is_on), room);
    ringed(id.into(), label, is_on, content, CORNER, cx)
        .flex_none()
        .role(Role::CheckBox)
        .aria_toggled(is_on.into())
}

/// A `card_button` inside a card whose `Room` has one. Each is pressed on its own.
pub fn with_button(card: Pressable, button: Option<Pressable>) -> Div {
    div()
        .relative()
        .flex()
        .flex_none()
        .items_start()
        .child(card)
        .children(button)
}

/// The same without a tick, for one of several or to open something.
pub fn picture_card(
    id: impl Into<SharedString>,
    title: impl Into<SharedString>,
    about: Option<SharedString>,
    picture: Picture,
    is_selected: bool,
    room: &Room,
    cx: &App,
) -> Pressable {
    let (label, content) = titled(title.into(), about, picture, None, room);
    ringed(id.into(), label, is_selected, content, CORNER, cx).flex_none()
}

/// In the corner of a card that is switched on or off.
fn tick_mark(is_on: bool) -> Div {
    let tick = if is_on {
        IconName::SquareCheck
    } else {
        IconName::Square
    };
    div()
        .absolute()
        .top(TIGHT)
        .left(TIGHT)
        .p(TIGHT)
        .rounded(CORNER_SMALL)
        .bg(PANEL)
        .child(icon(tick, TEXT))
}

/// What a card with a small picture is called, and what it shows.
fn titled(
    title: SharedString,
    about: Option<SharedString>,
    picture: Picture,
    tick: Option<bool>,
    room: &Room,
) -> (SharedString, Div) {
    let label = match &about {
        Some(about) => format!("{title}. {about}").into(),
        None => title.clone(),
    };
    let tick = tick.map(tick_mark);
    let picture = div()
        .relative()
        .size(TICK_CARD)
        .child(filling(picture, CORNER))
        .children(tick);
    let others = room.texts.iter().map(|(title, about)| {
        let about = about.clone();
        let about = about.map(|about| Style::Small.on(div()).child(about));
        let title = Style::Normal.on(div()).child(title.clone());
        div().invisible().child(title).children(about)
    });
    let own = div().child(normal(title)).children(about.map(small));
    let in_one_place = |d: Div| d.col_start(1).row_start(1);
    let below = div()
        .grid()
        .grid_cols(1)
        .p(TIGHT)
        .children(others.map(in_one_place))
        .child(in_one_place(own));
    let content = div()
        .flex()
        .flex_col()
        .w(TICK_CARD)
        .child(picture)
        .child(below)
        .when(room.has_button, |d| d.pb(FACE));
    (label, content)
}

/// Colours that can be pressed.
pub fn colour_button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    is_selected: bool,
    colours: impl IntoElement,
    cx: &App,
) -> Pressable {
    let content = div().flex_1().min_w_0().child(colours);
    ringed(id.into(), label.into(), is_selected, content, CORNER, cx).flex_none()
}

fn framed(top: Div, below: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .p(GROUP)
        .gap(GROUP)
        .rounded(CORNER_LARGE)
        .bg(PANEL)
        .child(top)
        .child(div().px(TIGHT).pb(TIGHT).child(below))
}

/// A project with a large picture and its name.
pub fn project_card(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    title: impl Into<SharedString>,
    about: Option<SharedString>,
    picture: Picture,
    cx: &App,
) -> Pressable {
    let top = div()
        .flex_none()
        .w_full()
        .h(CARD_PICTURE)
        .child(filling(picture, CORNER));
    let below = div()
        .flex()
        .flex_col()
        .min_w_0()
        .child(heading(title))
        // A card without it is as high as the others.
        .child(
            div()
                .min_h(px(Style::Small.size()[1]))
                .children(about.map(small)),
        );
    let content = framed(top, below);
    ringed(id.into(), label.into(), false, content, CORNER_LARGE, cx)
}

/// A paint on the shelf, with its colour over the full width.
pub fn paint_card(
    words: &Words,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    shown: &ResolvedPaint,
    is_selected: bool,
    cx: &App,
) -> Pressable {
    let top = wide_colour(words, Sample::of(shown), COLOUR_MEDIUM, Surface::Panel);
    let is_dimmed = shown.owned && !shown.in_use;
    let content = framed(top, paint(words, shown, None)).when(is_dimmed, |d| d.opacity(DIMMED));
    ringed(
        id.into(),
        label.into(),
        is_selected,
        content,
        CORNER_LARGE,
        cx,
    )
}

/// What a card of a mix says.
pub struct MixCard {
    pub colour: Lab,
    /// Each paint with its drops.
    pub parts: Vec<String>,
    pub about: Option<String>,
    /// How many lines the longest card has, so that all are of one size.
    pub lines: usize,
}

/// A mix to choose, or to switch on or off if `is_on` is given.
pub fn mix_card(
    words: &Words,
    id: impl Into<SharedString>,
    shown: MixCard,
    is_on: Option<bool>,
    cx: &App,
) -> Pressable {
    let about = shown.about.iter().cloned();
    let label: Vec<_> = shown.parts.iter().cloned().chain(about).collect();
    let top = wide_colour(words, shown.colour, COLOUR_MEDIUM, Surface::Control);
    let top = top.relative().children(is_on.map(tick_mark));
    let line = px(Style::Normal.size()[1]);
    let below = div()
        .flex()
        .flex_col()
        .min_w_0()
        .min_h(line * shown.lines as f32)
        .children(shown.parts.into_iter().map(name))
        .children(shown.about.map(small));
    let content = framed(top, below).bg(CONTROL);
    let label = words.list(&label);
    let card = ringed(
        id.into(),
        label.into(),
        is_on == Some(true),
        content,
        CORNER_LARGE,
        cx,
    );
    match is_on {
        Some(is_on) => card.role(Role::CheckBox).aria_toggled(is_on.into()),
        None => card,
    }
}

/// A paint to switch on or off, in a panel. `about` is a further line, which can be empty.
pub fn paint_tick_card(
    words: &Words,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    shown: &ResolvedPaint,
    is_on: bool,
    about: Option<String>,
    cx: &App,
) -> Pressable {
    let top = wide_colour(words, Sample::of(shown), COLOUR_MEDIUM, Surface::Control);
    let top = top.relative().child(tick_mark(is_on));
    let about = about.map(|text| small(text).min_h(px(Style::Small.size()[1])));
    let below = div().flex().flex_col().min_w_0();
    let below = below.child(paint(words, shown, None)).children(about);
    let content = framed(top, below).bg(CONTROL);
    ringed(id.into(), label.into(), is_on, content, CORNER_LARGE, cx)
        .role(Role::CheckBox)
        .aria_toggled(is_on.into())
}
