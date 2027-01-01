//! A picture that places are chosen in: with the mouse, a brush or a cross that the keyboard moves.
//! It can be enlarged.

use std::{cell::Cell, rc::Rc, sync::Arc};

use gpui_kit::{
    App, Bounds, ClickEvent, Context, Corners, Div, KeyDownEvent, KeyboardButton, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathBuilder, Pixels, Point, RenderImage, Rgba,
    ScrollEvent, ScrollHandle, Size, Stateful, Window, canvas,
    component::scroll::{Scrollbar, ScrollbarMode},
    div, fill, point,
    prelude::*,
    px, relative, size,
};
use paint_core::{
    outline::{Mark, drawn_lines},
    reference::Outline,
};

use crate::{
    Desk,
    icons::IconName,
    look::{
        self,
        elements::{Pressable, bar, picture_panel, quiet_button, work_picture},
        foundation::{ACCENT, CORNER_SMALL, Colour, EDGE, GROUP, PRESS, TIGHT},
    },
};

/// Lines on a picture are light with a dark edge, so they are visible on any colour.
pub const DARK: Colour = Colour(0x11_11_11);
pub const LIGHT: Colour = Colour(0xff_ff_ff);

/// Width of the brush for outlines on screen, however far the picture is enlarged.
pub const BRUSH: f32 = 16.0;
/// That for effects, which cover larger places.
pub const EFFECT_BRUSH: f32 = 64.0;
const ZOOMS: [f32; 3] = [1.0, 2.0, 4.0];
/// The cross keeps this distance from the edge of an enlarged picture.
const MARGIN: f32 = 40.0;

/// How the picture is shown.
#[derive(Default)]
pub struct View {
    /// As fractions of the sides.
    pub cross: Cross,
    zoom: usize,
    scroll: ScrollHandle,
    /// The stroke that is being made.
    stroke: Vec<[f64; 2]>,
    /// Where the picture was drawn last.
    place: Rc<Cell<Bounds<Pixels>>>,
    pub room: BarRoom,
}

/// What the bar takes at the lower end of a picture. It is measured when the bar is drawn, because
/// a bar can have several lines.
#[derive(Clone)]
pub struct BarRoom(Rc<Cell<Pixels>>);

impl Default for BarRoom {
    fn default() -> Self {
        Self(Rc::new(Cell::new(PRESS + TIGHT * 2.0 + GROUP)))
    }
}

impl BarRoom {
    pub fn get(&self) -> Pixels {
        self.0.get()
    }

    /// The bar at the lower end of what it is put into. Beside it, presses reach the picture.
    pub(crate) fn under(&self, bar: Div) -> Div {
        let own = self.0.clone();
        let measure = move |space: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
            if own.replace(space.size.height) != space.size.height {
                window.defer(cx, |window, _| window.refresh());
            }
        };
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .flex()
            .justify_center()
            .px(GROUP)
            .pb(GROUP)
            .child(canvas(measure, |_, (), _, _| ()).absolute().inset_0())
            .child(bar)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cross(pub [f64; 2]);

impl Default for Cross {
    fn default() -> Self {
        Self([0.5, 0.5])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Click,
    Space,
    Enter,
}

type Act<T> = fn(&mut Desk, T, &mut Window, &mut Context<Desk>);

/// What is drawn over the picture, inside these bounds.
pub type Overlay = Box<dyn Fn(Bounds<Pixels>, &mut Window)>;

pub struct Drawing {
    pub id: &'static str,
    pub label: String,
    pub image: Arc<RenderImage>,
    pub overlay: Overlay,
    /// A press with the mouse, or at the cross.
    pub on_press: Act<([f64; 2], Press)>,
    /// With a brush, the mouse makes strokes instead of presses.
    pub brush: Option<Brush>,
    /// Other keys.
    pub on_key: Option<Act<String>>,
    /// In the bar on the picture, before the buttons that enlarge it.
    pub tools: Tools,
}

#[derive(Clone, Copy)]
pub struct Brush {
    /// On screen.
    pub width: f32,
    pub adds: bool,
    pub on_stroke: Act<Vec<[f64; 2]>>,
}

#[derive(Default)]
pub struct Tools {
    pub choices: Option<Stateful<Div>>,
    pub buttons: Vec<Pressable>,
}

pub(crate) fn size_of(image: &RenderImage) -> Size<Pixels> {
    let own = image.size(0);
    size(px(own.width.0 as f32), px(own.height.0 as f32))
}

/// What is left of `space` above the bar.
pub fn above(mut space: Bounds<Pixels>, room: Pixels) -> Bounds<Pixels> {
    space.size.height = (space.size.height - room).max(px(1.0));
    space
}

/// Dashes that start and end in the corners, so that a small frame keeps its shape.
pub(crate) fn dashed(mut path: PathBuilder, corners: &[Point<Pixels>; 4]) -> PathBuilder {
    const DASH: f32 = 6.0;
    for (index, &from) in corners.iter().enumerate() {
        let side = corners[(index + 1) % 4] - from;
        let length = (side.x.abs() + side.y.abs()).as_f32();
        let dashes = ((length / DASH + 1.0) / 2.0).round().max(2.0);
        let parts = dashes * 2.0 - 1.0;
        for dash in 0..dashes as usize {
            let start = dash as f32 * 2.0;
            path.move_to(from + side * (start / parts));
            path.line_to(from + side * ((start + 1.0) / parts));
        }
    }
    path
}

/// The part of `space` that a picture fills, in its middle.
pub fn fitted(space: Bounds<Pixels>, picture: Size<Pixels>) -> Bounds<Pixels> {
    let scale = (space.size.width / picture.width).min(space.size.height / picture.height);
    let own = size(picture.width * scale, picture.height * scale);
    let rest = space.size - own;
    let origin = space.origin + point(rest.width / 2.0, rest.height / 2.0);
    Bounds { origin, size: own }
}

fn on(bounds: Bounds<Pixels>, [x, y]: [f64; 2]) -> Point<Pixels> {
    let (across, down) = (x as f32, y as f32);
    bounds.origin + point(bounds.size.width * across, bounds.size.height * down)
}

fn within(bounds: Bounds<Pixels>, at: Point<Pixels>) -> [f64; 2] {
    let from = at - bounds.origin;
    [
        f64::from(from.x / bounds.size.width),
        f64::from(from.y / bounds.size.height),
    ]
}

fn is_inside(at: [f64; 2]) -> bool {
    at.iter().all(|v| (0.0..=1.0).contains(v))
}

/// How far to scroll, so that a place of the picture lies at `anchor` in the space.
fn scrolled(
    place: [f64; 2],
    anchor: Point<Pixels>,
    zoom: f32,
    space: Size<Pixels>,
    picture: Size<Pixels>,
    room: Pixels,
) -> Point<Pixels> {
    let whole = size(space.width * zoom, space.height * zoom);
    let bounds = Bounds {
        origin: point(px(0.0), px(0.0)),
        size: whole,
    };
    let by = anchor - on(fitted(above(bounds, room), picture), place);
    let zero = px(0.0);
    point(
        by.x.min(zero).max(space.width - whole.width),
        by.y.min(zero).max(space.height - whole.height),
    )
}

impl View {
    /// Shows another picture from the start.
    pub fn reset(&mut self) {
        *self = Self {
            room: self.room.clone(),
            ..Self::default()
        };
    }

    pub fn zoom(&self) -> f32 {
        ZOOMS[self.zoom]
    }

    pub fn can_enlarge(&self) -> bool {
        self.zoom + 1 < ZOOMS.len()
    }

    pub fn can_reduce(&self) -> bool {
        self.zoom > 0
    }

    /// Radius of a brush with this width on screen, as a fraction of the longer side of the picture.
    pub fn radius(&self, width: f32) -> f64 {
        let shown = self.place.get().size;
        let longer = shown.width.max(shown.height).as_f32();
        f64::from(width / 2.0 / longer.max(1.0))
    }

    /// Between two places of the picture, in points on screen.
    pub fn distance(&self, a: [f64; 2], b: [f64; 2]) -> f32 {
        let shown = self.place.get();
        let by = on(shown, a) - on(shown, b);
        by.x.as_f32().hypot(by.y.as_f32())
    }

    /// Enlarges or reduces, and keeps what is at `anchor` in its place.
    fn change_zoom(&mut self, larger: bool, anchor: Point<Pixels>) {
        let next = if larger {
            (self.zoom + 1).min(ZOOMS.len() - 1)
        } else {
            self.zoom.saturating_sub(1)
        };
        let shown = self.place.get();
        if next == self.zoom || shown.size.width <= px(0.0) {
            return;
        }
        let space = self.scroll.bounds();
        let place = within(shown, anchor);
        self.zoom = next;
        let from = anchor - space.origin;
        let offset = scrolled(
            place,
            from,
            self.zoom(),
            space.size,
            shown.size,
            self.room.get(),
        );
        self.scroll.set_offset(offset);
    }

    pub fn enlarge(&mut self, larger: bool) {
        self.change_zoom(larger, self.scroll.bounds().center());
    }

    /// Moves the cross by fractions of the sides, and the enlarged picture with it.
    pub fn move_cross(&mut self, by: [f64; 2]) {
        for (own, by) in self.cross.0.iter_mut().zip(by) {
            *own = (*own + by).clamp(0.0, 1.0);
        }
        self.follow_cross();
    }

    fn follow_cross(&self) {
        let (space, shown) = (self.scroll.bounds(), self.place.get());
        let at = on(shown, self.cross.0);
        let margin = px(MARGIN);
        let is_near = |at: Pixels, from: Pixels, to: Pixels| at < from + margin || at > to - margin;
        if self.zoom > 0
            && (is_near(at.x, space.left(), space.right())
                || is_near(at.y, space.top(), space.bottom() - self.room.get()))
        {
            let middle = space.center() - space.origin;
            let offset = scrolled(
                self.cross.0,
                middle,
                self.zoom(),
                space.size,
                shown.size,
                self.room.get(),
            );
            self.scroll.set_offset(offset);
        }
    }
}

/// Dark below light, so it is visible on any picture.
pub fn paint_line(path: impl Fn(PathBuilder) -> PathBuilder, colour: Colour, window: &mut Window) {
    stroke(&path, 6.0, DARK, window);
    stroke(&path, 2.5, colour, window);
}

pub fn stroke(
    path: impl Fn(PathBuilder) -> PathBuilder,
    width: f32,
    colour: Colour,
    window: &mut Window,
) {
    if let Ok(path) = path(PathBuilder::stroke(px(width))).build() {
        window.paint_path(path, Rgba::from(colour));
    }
}

pub fn paint_outline(outline: &Outline, bounds: Bounds<Pixels>, window: &mut Window) {
    let lines = drawn_lines(outline);
    let all = |mut path: PathBuilder| {
        for line in &lines {
            for (index, at) in line.iter().enumerate() {
                if index == 0 {
                    path.move_to(on(bounds, *at));
                } else {
                    path.line_to(on(bounds, *at));
                }
            }
            if line.first() == line.last() {
                path.close();
            }
        }
        path
    };
    paint_line(all, LIGHT, window);
}

/// A shape that is not closed yet, with its corners.
pub fn paint_corners(corners: &[[f64; 2]], bounds: Bounds<Pixels>, window: &mut Window) {
    let all = |mut path: PathBuilder| {
        for (index, at) in corners.iter().enumerate() {
            if index == 0 {
                path.move_to(on(bounds, *at));
            } else {
                path.line_to(on(bounds, *at));
            }
        }
        path
    };
    if corners.len() > 1 {
        paint_line(all, LIGHT, window);
    }
    for (index, at) in corners.iter().enumerate() {
        // The first one closes the shape.
        let (width, colour) = if index == 0 {
            (CORNER, ACCENT)
        } else {
            (CORNER * 0.6, LIGHT)
        };
        dot(on(bounds, *at), width + 4.0, DARK, 1.0, window);
        dot(on(bounds, *at), width, colour, 1.0, window);
    }
}

/// Width of the first corner of a drawn shape. A click this near closes the shape.
pub const CORNER: f32 = 16.0;

fn dot(at: Point<Pixels>, width: f32, colour: Colour, alpha: f32, window: &mut Window) {
    let half = px(width / 2.0);
    let bounds = Bounds {
        origin: at - point(half, half),
        size: size(px(width), px(width)),
    };
    window.paint_quad(fill(bounds, Rgba::from(colour).alpha(alpha)).corner_radii(half));
}

/// A stroke of the brush whose outline is still being worked out.
pub fn paint_mark(mark: &Mark, bounds: Bounds<Pixels>, window: &mut Window) {
    const ALPHA: f32 = 0.6;
    let longer = bounds.size.width.max(bounds.size.height).as_f32();
    let width = mark.radius as f32 * 2.0 * longer;
    let colour = if mark.adds { LIGHT } else { DARK };
    let mut path = PathBuilder::stroke(px(width));
    for (index, at) in mark.points.iter().enumerate() {
        if index == 0 {
            path.move_to(on(bounds, *at));
        } else {
            path.line_to(on(bounds, *at));
        }
    }
    if mark.points.len() > 1
        && let Ok(path) = path.build()
    {
        window.paint_path(path, Rgba::from(colour).alpha(ALPHA));
    } else if let Some(at) = mark.points.first() {
        dot(on(bounds, *at), width, colour, ALPHA, window);
    }
}

fn paint_cross(at: Point<Pixels>, window: &mut Window) {
    const ARM: Pixels = px(18.0);
    const GAP: Pixels = px(5.0);
    let arms = |mut path: PathBuilder| {
        let none = px(0.0);
        for (from, to) in [
            (point(-ARM, none), point(-GAP, none)),
            (point(GAP, none), point(ARM, none)),
            (point(none, -ARM), point(none, -GAP)),
            (point(none, GAP), point(none, ARM)),
        ] {
            path.move_to(at + from);
            path.line_to(at + to);
        }
        path
    };
    paint_line(arms, ACCENT, window);
}

impl Desk {
    /// A picture to choose places in, with the tools and the buttons that enlarge it in a bar.
    pub(crate) fn drawing(&self, drawing: Drawing, window: &Window, cx: &mut Context<Self>) -> Div {
        let Drawing {
            id,
            label,
            image,
            overlay,
            on_press,
            brush,
            on_key,
            tools,
        } = drawing;
        let view = &self.view;
        let has_focus = look::focus_of(&id.into(), cx).is_focused(window);
        let cross = (has_focus && window.last_input_was_keyboard()).then_some(view.cross.0);
        let own = size_of(&image);
        let place = view.place.clone();
        let drawn = place.clone();
        let live = brush.map(|brush| Mark {
            points: view.stroke.clone(),
            radius: view.radius(brush.width),
            adds: brush.adds,
        });
        let desk = cx.weak_entity();
        let room = view.room.clone();
        let is_stroking = !view.stroke.is_empty();
        let picture = canvas(
            move |space, _, _| {
                let bounds = fitted(above(space, room.get()), own);
                drawn.set(bounds);
                bounds
            },
            move |_, bounds, window, _| {
                // Fails only for a frame that does not exist.
                let _ = window.paint_image(bounds, bounds, Corners::default(), image, 0, false);
                overlay(bounds, window);
                if let Some(live) = &live {
                    paint_mark(live, bounds, window);
                }
                if let Some(cross) = cross {
                    paint_cross(on(bounds, cross), window);
                }
                let Some(Brush { on_stroke: act, .. }) = brush.filter(|_| is_stroking) else {
                    return;
                };
                // For the whole window, because a stroke may leave the picture.
                let own = desk.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx: &mut App| {
                    if phase.bubble() && event.dragging() {
                        // Fails only if the desk is gone.
                        let _ = own.update(cx, |desk, cx| {
                            desk.view.stroke.push(within(bounds, event.position));
                            cx.notify();
                        });
                    }
                });
                let own = desk.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx: &mut App| {
                    if phase.bubble() && event.button == MouseButton::Left {
                        let _ = own.update(cx, |desk, cx| {
                            let points = std::mem::take(&mut desk.view.stroke);
                            if !points.is_empty() {
                                act(desk, points, window, cx);
                            }
                            cx.notify();
                        });
                    }
                });
            },
        );
        let zoom = view.zoom();
        let start = place.clone();
        let whole = div()
            .flex_none()
            .w(relative(zoom))
            .h(relative(zoom))
            .child(picture.size_full())
            .when(brush.is_some(), |d| {
                d.on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |desk, event: &MouseDownEvent, _, cx| {
                        let at = within(start.get(), event.position);
                        if is_inside(at) {
                            desk.view.stroke = vec![at];
                            cx.notify();
                        }
                    }),
                )
            })
            .on_scroll(cx.listener(|desk, event: &ScrollEvent, window, cx| {
                if event.modifiers.control || event.modifiers.platform {
                    let by = event.delta.pixel_delta(window.line_height()).y;
                    if by != px(0.0) {
                        desk.view.change_zoom(by > px(0.0), event.position);
                        cx.notify();
                    }
                    cx.stop_propagation();
                }
            }));
        let bars = [
            ("across", Scrollbar::horizontal(&view.scroll)),
            ("down", Scrollbar::vertical(&view.scroll)),
        ];
        let bars = bars.map(|(name, bar)| {
            let bar = bar
                .id(name)
                .mode(ScrollbarMode::Always)
                .styles(|bar| bar.thumb(|s| s.bg(EDGE).radius(CORNER_SMALL)));
            div().absolute().inset_0().child(bar)
        });
        let control = work_picture(id, label, cx)
            .cursor_crosshair()
            .child(
                div()
                    .id("whole")
                    .size_full()
                    .flex()
                    .overflow_scroll()
                    .track_scroll(&view.scroll)
                    .child(whole),
            )
            .when(view.zoom > 0, |d| d.children(bars))
            .on_key_down(cx.listener(move |desk, event: &KeyDownEvent, window, cx| {
                let keys = &event.keystroke.modifiers;
                if keys.control || keys.platform || keys.alt {
                    return;
                }
                let by = match event.keystroke.key.as_str() {
                    "left" => [-0.01, 0.0],
                    "right" => [0.01, 0.0],
                    "up" => [0.0, -0.01],
                    "down" => [0.0, 0.01],
                    "pageup" => [0.0, -0.1],
                    "pagedown" => [0.0, 0.1],
                    "home" => [-0.1, 0.0],
                    "end" => [0.1, 0.0],
                    key @ ("+" | "=" | "-") => {
                        cx.stop_propagation();
                        return desk.enlarge(key != "-", cx);
                    }
                    key => {
                        if let Some(act) = on_key {
                            act(desk, key.to_owned(), window, cx);
                        }
                        return;
                    }
                };
                cx.stop_propagation();
                desk.view.move_cross(by);
                cx.notify();
            }))
            .on_click(cx.listener(move |desk, event: &ClickEvent, window, cx| {
                if let ClickEvent::Keyboard(key) = event {
                    let press = match key.button {
                        KeyboardButton::Space => Press::Space,
                        KeyboardButton::Enter => Press::Enter,
                    };
                    return on_press(desk, (desk.view.cross.0, press), window, cx);
                }
                let at = within(place.get(), event.position());
                if brush.is_none() && is_inside(at) {
                    desk.view.cross = Cross(at);
                    on_press(desk, (at, Press::Click), window, cx);
                }
            }));
        let zooming = |key, icon, larger, is_possible: bool| {
            is_possible.then(|| {
                quiet_button(key, icon, self.words.get(key), cx)
                    .on_click(cx.listener(move |desk, _, _, cx| desk.enlarge(larger, cx)))
            })
        };
        let larger = zooming("larger", IconName::ZoomIn, true, view.can_enlarge());
        let smaller = zooming("smaller", IconName::ZoomOut, false, view.can_reduce());
        let mut buttons = tools.buttons;
        buttons.extend(larger.into_iter().chain(smaller));
        picture_panel()
            .child(control)
            .child(view.room.under(bar(tools.choices, buttons)))
    }

    pub fn enlarge(&mut self, larger: bool, cx: &mut Context<Self>) {
        self.view.enlarge(larger);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Pixels = px(0.0);

    fn at(x: f32, y: f32) -> Point<Pixels> {
        point(px(x), px(y))
    }

    #[test]
    fn enlarging_keeps_the_place_at_the_anchor() {
        // A square picture in a wide space: 200 points of nothing on both sides.
        let (space, picture) = (size(px(800.0), px(400.0)), size(px(100.0), px(100.0)));
        let middle = scrolled([0.5, 0.5], at(400.0, 200.0), 2.0, space, picture, NONE);
        assert_eq!(middle, at(-400.0, -200.0));
        // The picture starts at 400 and is 800 wide, so its quarter is at 600.
        let quarter = scrolled([0.25, 0.25], at(300.0, 100.0), 2.0, space, picture, NONE);
        assert_eq!(quarter, at(-300.0, -100.0));
    }

    #[test]
    fn nothing_is_scrolled_beyond_the_edge() {
        let (space, picture) = (size(px(400.0), px(400.0)), size(px(100.0), px(100.0)));
        let corner = |p| scrolled(p, at(200.0, 200.0), 4.0, space, picture, NONE);
        assert_eq!(corner([0.0, 0.0]), at(0.0, 0.0));
        assert_eq!(corner([1.0, 1.0]), at(-1200.0, -1200.0));
        assert_eq!(
            scrolled([0.3, 0.9], at(0.0, 0.0), 1.0, space, picture, NONE),
            at(0.0, 0.0)
        );
    }

    #[test]
    fn a_whole_picture_ends_above_the_bar() {
        let space = Bounds {
            origin: at(10.0, 20.0),
            size: size(px(300.0), px(460.0)),
        };
        let picture = size(px(100.0), px(200.0));
        for room in [52.0, 90.0].map(px) {
            let shown = fitted(above(space, room), picture);
            assert_eq!(shown.top(), space.top());
            assert_eq!(shown.bottom(), space.bottom() - room);
        }
    }

    #[test]
    fn the_end_of_an_enlarged_picture_is_scrolled_free_of_the_bar() {
        let (space, picture) = (size(px(400.0), px(452.0)), size(px(100.0), px(200.0)));
        let room = px(52.0);
        let offset = scrolled([0.5, 1.0], at(200.0, 0.0), 2.0, space, picture, room);
        let whole = Bounds {
            origin: offset,
            size: size(space.width * 2.0, space.height * 2.0),
        };
        let shown = fitted(above(whole, room), picture);
        let end = shown.bottom() - (space.height - room);
        assert!(end.abs() < px(0.01), "{shown:?}");
    }

    #[test]
    fn enlarging_above_a_bar_keeps_the_place_at_the_anchor() {
        let (space, picture) = (size(px(400.0), px(452.0)), size(px(100.0), px(100.0)));
        let (room, anchor) = (px(52.0), at(150.0, 220.0));
        for zoom in [2.0, 4.0] {
            let offset = scrolled([0.4, 0.55], anchor, zoom, space, picture, room);
            let whole = Bounds {
                origin: offset,
                size: size(space.width * zoom, space.height * zoom),
            };
            let shown = on(fitted(above(whole, room), picture), [0.4, 0.55]);
            assert!((shown.x - anchor.x).abs() < px(0.01), "{shown:?}");
            assert!((shown.y - anchor.y).abs() < px(0.01), "{shown:?}");
        }
    }
}
