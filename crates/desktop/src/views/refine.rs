//! The photo, and beside it what is asked next.

use std::sync::Arc;

use gpui_kit::{
    AnyElement, Bounds, Context, Div, PathBuilder, Pixels, Point, RenderImage, Window, div, point,
    prelude::*, px,
};
use paint_core::{
    catalogue::ResolvedPaint,
    colour::{Colour, difference},
    message::{MeasureWarning, Problem},
    photo::Area,
    projects::DataError,
};

use super::{beside, column, row, told, warning};
use crate::{
    Desk,
    drawing::{Drawing, paint_line, stroke},
    icons::IconName,
    look::{self, grey},
    outlining::Files,
    refining::PHOTO,
    state::{
        Choice, GREY_LABEL, Neutral, Next, OpenPhoto, Refine, RefineProblem, Task, WHITE_LABEL,
    },
    words::Told,
    work::PaintId,
};

/// How a place is drawn in the photo.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Neutral,
    Paint,
    /// The one that is asked about.
    Open,
}

/// Dashes that start and end in the corners, so that a small frame keeps its shape.
fn dashed(mut path: PathBuilder, corners: &[Point<Pixels>; 4]) -> PathBuilder {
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

fn paint_place(area: &Area, kind: Kind, photo: Bounds<Pixels>, window: &mut Window) {
    let Area([left, top, right, bottom]) = *area;
    let at = |x: f64, y: f64| {
        let (x, y) = (x as f32, y as f32);
        photo.origin + point(photo.size.width * x, photo.size.height * y)
    };
    let corners = [
        at(left, top),
        at(right, top),
        at(right, bottom),
        at(left, bottom),
    ];
    let outline = |mut path: PathBuilder| {
        path.add_polygon(&corners, true);
        path
    };
    match kind {
        Kind::Neutral => {
            stroke(outline, 6.0, look::EDGE_DARK, window);
            stroke(|path| dashed(path, &corners), 2.5, look::EDGE_LIGHT, window);
        }
        Kind::Paint => paint_line(outline, look::EDGE_LIGHT, window),
        Kind::Open => paint_line(outline, look::ACCENT, window),
    }
}

impl Desk {
    pub(super) fn refine_title(&self) -> String {
        let only = self.state.refine.as_ref().and_then(|r| r.only.as_ref());
        let only = only.and_then(|id| self.state.paint(id));
        only.map_or_else(|| self.words.get("refine-colours"), ResolvedPaint::label)
    }

    pub(crate) fn refine_page(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(refine) = &self.state.refine else {
            return div().into_any_element();
        };
        let (Some(photo), Some(image)) = (&refine.photo, &self.photo) else {
            return self.no_photo(refine, cx).into_any_element();
        };
        let picture = self.photo(photo, image, window, cx).p_4();
        let panel = if refine.leaving.is_some() {
            self.question(refine, cx)
        } else {
            self.panel(refine, photo, window, cx)
        };
        let panel = look::scroller("refining", &self.refining, panel);
        beside(picture, panel, window).into_any_element()
    }

    fn no_photo(&self, refine: &Refine, cx: &mut Context<Self>) -> Div {
        let choose = look::main_button(
            "choose-photo",
            IconName::Image,
            self.words.get("choose-photo"),
            cx,
        )
        .on_click(cx.listener(|desk, _, window, cx| {
            desk.choose_files(Files::Photo, window, cx);
        }));
        let how = look::text(self.words.get("refine-how"));
        let loading = refine
            .is_opening
            .then(|| look::dim(self.words.get("loading")));
        column()
            .flex_1()
            .gap_4()
            .p_6()
            .max_w(px(680.0))
            .child(how)
            .children(self.refine_problem(refine, cx))
            .child(row().child(choose))
            .children(loading)
    }

    fn photo(
        &self,
        photo: &OpenPhoto,
        image: &Arc<RenderImage>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut places: Vec<_> = photo.places.neutral.iter().map(|n| n.area).collect();
        let neutral = places.len();
        places.extend(photo.places.paints.iter().map(|p| p.area));
        let open = match photo.task {
            Task::ChangeNeutral(at) => Some(at),
            Task::Which(_, Some(at)) => Some(neutral + at),
            Task::Which(area, None) => {
                places.push(area);
                Some(places.len() - 1)
            }
            Task::Neutral | Task::Paint => None,
        };
        let kind = move |index| match index {
            _ if Some(index) == open => Kind::Open,
            _ if index < neutral => Kind::Neutral,
            _ => Kind::Paint,
        };
        let args = [("photo", photo.picture.file.as_str().into())];
        let drawing = Drawing {
            id: PHOTO,
            label: self.words.with("photo", args),
            image: image.clone(),
            overlay: Box::new(move |bounds, window| {
                for (index, area) in places.iter().enumerate() {
                    paint_place(area, kind(index), bounds, window);
                }
            }),
            on_press: |desk, (at, _), window, cx| desk.press_photo(at, window, cx),
            on_stroke: None,
            on_key: None,
        };
        self.drawing(drawing, window, cx)
    }

    // What is asked

    fn question(&self, refine: &Refine, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let save = look::main_button("save-changes", IconName::Save, words.get("save"), cx)
            .on_click(cx.listener(|desk, _, _, cx| desk.save_photo(cx)));
        let discard = look::button("discard", words.get("discard"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.discard(window, cx)));
        let stay = look::button("stay", words.get("stay"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.leave_place(window, cx)));
        let buttons = (!refine.is_saving).then(|| {
            let buttons = row().flex_wrap().gap_3();
            buttons.child(save).child(discard).child(stay)
        });
        column()
            .gap_4()
            .p_4()
            .child(look::title(words.get("unsaved")))
            .children(buttons)
    }

    fn panel(
        &self,
        refine: &Refine,
        photo: &OpenPhoto,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let words = &self.words;
        let is_again = photo.revision.is_some() && photo.task == Task::Paint;
        let again = is_again.then(|| look::dim(words.get("photo-again")));
        let problem = self.refine_problem(refine, cx);
        let light = self.light(photo, cx);
        let panel = column().gap_5().p_4().children(problem);
        match &photo.task {
            Task::Neutral => {
                let is_first = photo.places.neutral.is_empty();
                let (title, how) = if is_first {
                    ("correct-light", "correct-light-how")
                } else {
                    ("another-neutral", "another-neutral-how")
                };
                let title = look::title(words.get(title));
                let cancel = (!is_first).then(|| row().child(self.rest_button("cancel", cx)));
                panel
                    .child(title)
                    .child(look::text(words.get(how)))
                    .child(self.neutral_choices(photo, window, cx))
                    .children(cancel)
            }
            Task::ChangeNeutral(_) => panel
                .child(look::title(words.get("this-neutral")))
                .child(self.neutral_choices(photo, window, cx))
                .child(
                    row()
                        .flex_wrap()
                        .gap_3()
                        .child(self.rest_button("ok", cx))
                        .child(self.drop_button(cx)),
                ),
            Task::Which(area, at) => panel.child(self.which(refine, photo, area, *at, window, cx)),
            Task::Paint => panel
                .children(again)
                .child(light)
                .children(self.click_paint(refine, photo))
                .children(self.measured_paints(refine, photo, cx)),
        }
    }

    fn rest_button(&self, key: &'static str, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        look::button(key, self.words.get(key), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.refine(window, cx, Refine::rest)))
    }

    fn drop_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        look::icon_button(
            "remove-place",
            IconName::Trash,
            self.words.get("remove-place"),
            cx,
        )
        .on_click(cx.listener(|desk, _, window, cx| desk.refine(window, cx, Refine::drop_place)))
    }

    fn refine_problem(&self, refine: &Refine, cx: &mut Context<Self>) -> Option<Div> {
        let words = &self.words;
        let text: Told = match refine.problem.as_ref()? {
            RefineProblem::Picture(problem) => words.picture_problem(problem),
            RefineProblem::Data(error) => match &**error {
                DataError::Request(Problem::Reference {
                    name: Some(name),
                    problem,
                    ..
                }) => {
                    let name = self.neutral_label(name);
                    words.reference_problem(&name, problem).into()
                }
                error => words.data_error(error),
            },
            RefineProblem::NoDialog(detail) => Told {
                text: words.get("no-dialog"),
                detail: Some(detail.clone()),
            },
            RefineProblem::WhichNeutral => words.get("neutral-which").into(),
            RefineProblem::AlreadyMeasured(paint) => {
                let args = [("paint", self.paint_name(paint).into())];
                words.with("neutral-measured", args).into()
            }
            RefineProblem::IsNeutral => words.get("spot-is-reference").into(),
        };
        let load = refine.is_changed_elsewhere().then(|| {
            let load = look::icon_button(
                "load-saved",
                IconName::RefreshCw,
                words.get("load-saved"),
                cx,
            )
            .on_click(cx.listener(|desk, _, _, cx| desk.load_saved(cx)));
            row().pt_2().child(load)
        });
        Some(warning(told(text).children(load)))
    }

    fn paint_name(&self, id: &PaintId) -> String {
        let paint = self.state.paint(id);
        paint.map_or_else(
            || format!("{} {}", id.vendor, id.code),
            ResolvedPaint::label,
        )
    }

    /// The names that the app gives are stored in English.
    fn neutral_label(&self, name: &str) -> String {
        match name {
            WHITE_LABEL => self.words.get("neutral-white"),
            GREY_LABEL => self.words.get("neutral-grey"),
            other => other.to_owned(),
        }
    }

    fn neutral_name(&self, neutral: &Neutral) -> String {
        match neutral {
            Neutral::Paint(paint) => self.paint_name(paint),
            Neutral::White => self.words.get("neutral-white"),
            Neutral::Grey => self.words.get("neutral-grey"),
            Neutral::Other { label, .. } => label
                .clone()
                .unwrap_or_else(|| self.words.get("neutral-given")),
        }
    }

    fn neutral_choices(&self, photo: &OpenPhoto, window: &Window, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let mut choices = vec![
            ("neutral-paint", words.get("neutral-paint"), Choice::Paint),
            (
                "neutral-white",
                words.get("neutral-white"),
                Choice::Is(Neutral::White),
            ),
            (
                "neutral-grey",
                words.get("neutral-grey"),
                Choice::Is(Neutral::Grey),
            ),
        ];
        let used = match &photo.choice {
            Choice::Is(other @ Neutral::Other { .. }) => Some(other),
            _ => photo.other.as_ref(),
        };
        if let Some(other) = used {
            let choice = Choice::Is(other.clone());
            choices.push(("neutral-given", self.neutral_name(other), choice));
        }
        let choices = choices.into_iter().map(|(id, label, choice)| {
            look::choice(id, label, photo.choice == choice, cx).on_click(cx.listener(
                move |desk, _, window, cx| desk.choose_neutral(choice.clone(), window, cx),
            ))
        });
        let choices: Vec<_> = choices.collect();
        let is_guess = matches!(&photo.choice, Choice::Is(neutral) if neutral.is_guess());
        let guess = is_guess.then(|| look::dim(words.get("neutral-guess")));
        let paint = (photo.choice == Choice::Paint)
            .then(|| self.paint_field(photo.task != Task::Neutral, window, cx));
        column()
            .gap_3()
            .child(look::choices(words.get("correct-light-how"), choices).flex_col())
            .children(guess)
            .children(paint)
    }

    fn light(&self, photo: &OpenPhoto, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let neutral = photo.places.neutral.iter();
        let mut names: Vec<_> = neutral.map(|n| self.neutral_name(&n.what)).collect();
        names.dedup();
        let args = [("names", words.list(&names).into())];
        let warnings = photo.warnings().iter().map(|w| {
            let text = match w {
                MeasureWarning::EstimatedReference(name) => {
                    let name = self.neutral_label(name);
                    words.measure_warning(&MeasureWarning::EstimatedReference(name))
                }
                other => words.measure_warning(other),
            };
            warning(look::text(text))
        });
        let add = look::icon_button(
            "add-neutral",
            IconName::Plus,
            words.get("another-neutral"),
            cx,
        )
        .on_click(cx.listener(|desk, _, window, cx| {
            desk.refine(window, cx, |refine| {
                refine.add_neutral();
                Next::Nothing
            });
        }));
        column()
            .gap_3()
            .child(look::text(words.with("light-corrected", args)))
            .children(warnings)
            .child(row().child(add))
    }

    fn click_paint(&self, refine: &Refine, photo: &OpenPhoto) -> Option<impl IntoElement + use<>> {
        let words = &self.words;
        let is_first = photo.places.paints.is_empty();
        let text = match (&refine.only, is_first) {
            (Some(paint), _) => {
                let is_there = photo.places.paints.iter().any(|p| p.paint == *paint);
                if is_there {
                    return None;
                }
                words.with("click-this", [("paint", self.paint_name(paint).into())])
            }
            (None, true) => words.get("click-paint"),
            (None, false) => words.get("click-next"),
        };
        Some(look::title(text))
    }

    /// The question which paint is at a place.
    fn which(
        &self,
        refine: &Refine,
        photo: &OpenPhoto,
        area: &Area,
        at: Option<usize>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let words = &self.words;
        let buttons = row().flex_wrap().gap_3();
        let buttons = match at {
            Some(_) => buttons
                .child(self.rest_button("cancel", cx))
                .child(self.drop_button(cx)),
            None => buttons.child(self.rest_button("cancel", cx)),
        };
        let part = column().gap_4();
        let Some(tile) = photo.tile(area) else {
            return part.child(look::dim(words.get("measuring"))).child(buttons);
        };
        if let Some(problem) = &tile.message {
            return part
                .child(warning(look::text(words.tile_problem(problem))))
                .child(buttons);
        }
        let is_asked = refine.only.is_none() || at.is_some();
        let warnings = tile.warnings.iter();
        let warnings = warnings.map(|w| warning(look::text(words.tile_warning(*w))));
        let field = is_asked.then(|| self.paint_field(photo.task != Task::Neutral, window, cx));
        part.child(look::title(words.get("which-paint")))
            .child(look::sample(words, tile.colour, look::SAMPLE_BIG))
            .children(warnings)
            .children(field)
            .child(buttons)
    }

    fn measured_paints(
        &self,
        refine: &Refine,
        photo: &OpenPhoto,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let words = &self.words;
        let paints = &photo.places.paints;
        let label = if photo.is_emptied() {
            words.get("remove-all")
        } else if paints.is_empty() {
            return None;
        } else {
            words.count("save-colours", photo.ready())
        };
        let can_save = refine.is_unsaved() && (photo.ready() > 0 || paints.is_empty());
        let save = can_save.then(|| {
            let save = look::main_button("save-photo", IconName::Save, label, cx)
                .on_click(cx.listener(|desk, _, _, cx| desk.save_photo(cx)));
            row().child(save)
        });
        let known = match &self.state.shelf.paints {
            Some(Ok(paints)) => paints.as_slice(),
            _ => &[],
        };
        let is_rough = photo.is_rough(known);
        let rows = (0..paints.len()).rev();
        let rows: Vec<_> = rows
            .map(|at| self.measured_paint(photo, at, is_rough, cx))
            .collect();
        Some(column().gap_5().children(save).children(rows))
    }

    /// Chart and own colour of one paint.
    fn measured_paint(
        &self,
        photo: &OpenPhoto,
        at: usize,
        is_rough: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let words = &self.words;
        let place = &photo.places.paints[at];
        let paint = self.state.paint(&place.paint);
        let tile = photo.tile(&place.area);
        let own = tile.and_then(|t| t.colour);
        let chart = paint.and_then(|p| p.chart_colour.as_ref());
        let chart = chart.map(Colour::lab);
        // The mark is about this measurement, not about the ones before.
        let paint = paint.map(|p| ResolvedPaint {
            rough: is_rough,
            ..p.clone()
        });
        let compared = match (chart, own) {
            (Some(chart), Some(own)) => {
                let args = [(
                    "difference",
                    words.difference(&difference(chart, own)).into(),
                )];
                Some(look::text(words.with("compared-with-chart", args)))
            }
            (None, Some(_)) => Some(look::text(words.get("no-chart"))),
            _ => None,
        };
        let sample = |colour, key| {
            column()
                .gap_1()
                .child(look::sample(words, colour, look::SAMPLE_SMALL))
                .child(look::dim(words.get(key)))
        };
        let problem = tile.and_then(|t| t.message.as_ref());
        let problem = problem.map(|p| warning(look::text(words.tile_problem(p))));
        let warnings = tile.map(|t| t.warnings.as_slice()).unwrap_or_default();
        let warnings = warnings
            .iter()
            .map(|w| warning(look::text(words.tile_warning(*w))));
        let name = self.paint_name(&place.paint);
        let label = words.with("change-paint", [("paint", name.into())]);
        let [x0, y0, x1, y1] = place.area.0;
        let middle = [(x0 + x1) / 2.0, (y0 + y1) / 2.0];
        let change = look::control(format!("change-{at}"), label, cx)
            .flex()
            .child(look::icon_face(IconName::Pencil, words.get("change")))
            .on_click(cx.listener(move |desk, _, window, cx| desk.press_photo(middle, window, cx)));
        let about = column()
            .flex_1()
            .gap_1()
            .children(paint.map(|p| look::paint_line(words, &p, None)))
            .children(compared);
        column()
            .gap_2()
            .pt_4()
            .border_t_1()
            .border_color(grey(look::LINE))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_3()
                    .child(sample(chart, "chart"))
                    .child(sample(own, "yours"))
                    .child(about),
            )
            .children(problem)
            .children(warnings)
            .child(row().child(change))
    }
}
