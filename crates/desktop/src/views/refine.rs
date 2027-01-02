//! The photo, and beside it what is asked next.

use std::sync::Arc;

use gpui_kit::{
    AnyElement, Bounds, Context, Div, PathBuilder, Pixels, RenderImage, Window, div, img, point,
    prelude::*, px,
};
use paint_core::{
    catalogue::ResolvedPaint,
    colour::Colour,
    learning::Fit,
    look::Look,
    measure::Tile,
    message::{MeasureWarning, Problem},
    photo::Area,
    projects::DataError,
};

use super::{
    beside, buttons, cards, column, group, one_panel, paint::known_as, row, shelf::capitalised,
    warning,
};
use crate::{
    Desk,
    drawing::{DARK, Drawing, LIGHT, Tools, dashed, paint_line, stroke},
    icons::IconName,
    look::{
        colours::{self, MixCard, colour, mix_card, pair, wide_colour},
        elements::{
            Pressable, button, button_shown_as, choice, choices, heading, line, main_button, name,
            normal, note, quiet_button, scrolled_panel, small,
        },
        foundation::*,
        paints::Sample,
    },
    outlining::Files,
    refining::PHOTO,
    state::{
        Choice, GREY_LABEL, Mixing, Neutral, Next, OpenPhoto, Painted, Part, Refine, RefineProblem,
        Swatch, SwatchPlace, Task, WHITE_LABEL,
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
            stroke(outline, 6.0, DARK, window);
            stroke(|path| dashed(path, &corners), 2.5, LIGHT, window);
        }
        Kind::Paint => paint_line(outline, LIGHT, window),
        Kind::Open => paint_line(outline, ACCENT, window),
    }
}

impl Desk {
    pub(super) fn refine_title(&self) -> String {
        let only = self.state.refine.as_ref().and_then(|r| r.only.as_ref());
        match only {
            Some(Swatch::Mix(parts)) => self.in_drops(parts),
            Some(Swatch::Paint(id)) if self.state.paint(id).is_some() => self.paint_name(id),
            _ => self.words.get("refine-colours"),
        }
    }

    pub(crate) fn refine_page(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(refine) = &self.state.refine else {
            return div().into_any_element();
        };
        let (Some(photo), Some(image)) = (&refine.photo, &self.photo) else {
            let content = self.no_photo(refine, cx);
            return one_panel("refining", &self.refining, content).into_any_element();
        };
        let picture = self.photo(photo, image, window, cx);
        let panel = if refine.leaving.is_some() {
            self.question(refine, cx)
        } else {
            self.panel(refine, photo, window, cx)
        };
        let panel = scrolled_panel("refining", &self.refining, panel);
        beside(picture, panel, window).into_any_element()
    }

    fn no_photo(&self, refine: &Refine, cx: &mut Context<Self>) -> Div {
        let choose = main_button(
            "choose-photo",
            IconName::Image,
            self.words.get("choose-photo"),
            cx,
        )
        .on_click(cx.listener(|desk, _, window, cx| {
            desk.choose_files(Files::Photo, window, cx);
        }));
        let how = normal(match &refine.correcting {
            Some(photo) => {
                let args = [("photo", photo.as_str().into())];
                self.words.with("correct-drops-how", args)
            }
            None => self.words.get("refine-how"),
        });
        let loading = refine.is_opening.then(|| note(self.words.get("loading")));
        column()
            .gap(AROUND)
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
        places.extend(photo.places.swatches.iter().map(|p| p.area));
        let open = match photo.task {
            Task::ChangeNeutral(at) => Some(at),
            Task::Which(_, Some(at)) => Some(neutral + at),
            Task::Which(area, None) => {
                places.push(area);
                Some(places.len() - 1)
            }
            Task::Neutral | Task::Swatch => None,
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
            brush: None,
            on_key: None,
            tools: Tools::default(),
        };
        self.drawing(drawing, window, cx)
    }

    // What is asked

    fn question(&self, refine: &Refine, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let save = main_button("save-changes", IconName::Save, words.get("save"), cx)
            .on_click(cx.listener(|desk, _, _, cx| desk.save_photo(cx)));
        let discard = button("discard", IconName::X, words.get("discard"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.discard(window, cx)));
        let stay = button("stay", IconName::X, words.get("stay"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.leave_place(window, cx)));
        let buttons = (!refine.is_saving).then(|| {
            let buttons = buttons();
            buttons.child(save).child(discard).child(stay)
        });
        column()
            .gap(AROUND)
            .child(heading(words.get("unsaved")))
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
        let is_again = photo.revision.is_some() && photo.task == Task::Swatch;
        let again = is_again.then(|| note(words.get("photo-again")));
        let problem = self.refine_problem(refine, cx);
        let light = self.light(photo, cx);
        let sheet = photo
            .sheet
            .is_some()
            .then(|| normal(words.get("your-sheet")));
        let unusable = photo.sheet_problem();
        let unusable = unusable.map(|p| warning(words.sheet_problem(p), vec![]));
        let panel = column()
            .gap(AROUND)
            .children(sheet)
            .children(unusable)
            .children(problem);
        match &photo.task {
            Task::Neutral => {
                let is_first = photo.places.neutral.is_empty();
                let (title, how) = if is_first {
                    ("correct-light", "correct-light-how")
                } else {
                    ("another-neutral", "another-neutral-how")
                };
                let title = heading(words.get(title));
                let cancel = (!is_first).then(|| row().child(self.rest_button("cancel", cx)));
                panel
                    .child(title)
                    .child(normal(words.get(how)))
                    .child(self.neutral_choices(photo, window, cx))
                    .children(cancel)
            }
            Task::ChangeNeutral(_) => panel
                .child(heading(words.get("this-neutral")))
                .child(self.neutral_choices(photo, window, cx))
                .child(
                    buttons()
                        .child(self.rest_button("ok", cx))
                        .child(self.drop_button(cx)),
                ),
            Task::Which(area, at) => panel.child(self.which(refine, photo, area, *at, window, cx)),
            Task::Swatch => panel
                .children(again)
                .child(light)
                .children(self.unsure_boxes(photo, cx))
                .children(self.not_painted(photo))
                .children(self.click_swatch(refine, photo))
                .children(self.measured_swatches(refine, photo, cx)),
        }
    }

    fn rest_button(&self, key: &'static str, cx: &mut Context<Self>) -> Pressable {
        let icon = if key == "ok" {
            IconName::Check
        } else {
            IconName::X
        };
        button(key, icon, self.words.get(key), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.refine(window, cx, Refine::rest)))
    }

    fn drop_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        button(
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
            let label = words.get("load-saved");
            quiet_button("load-saved", IconName::RefreshCw, label, cx)
                .on_click(cx.listener(|desk, _, _, cx| desk.load_saved(cx)))
        });
        Some(warning(text, load.into_iter().collect()))
    }

    fn paint_name(&self, id: &PaintId) -> String {
        let paint = self.state.paint(id);
        paint.map_or_else(
            || format!("{} {}", id.vendor, id.code),
            ResolvedPaint::label,
        )
    }

    fn swatch_name(&self, swatch: &Swatch) -> String {
        match swatch {
            Swatch::Paint(id) => self.paint_name(id),
            Swatch::Mix(parts) => self.in_drops(parts),
        }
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
        let mut values = vec![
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
            let value = Choice::Is(other.clone());
            values.push(("neutral-given", self.neutral_name(other), value));
        }
        let values = values.into_iter().map(|(id, label, value)| {
            choice(id, label, photo.choice == value, cx).on_click(cx.listener(
                move |desk, _, window, cx| desk.choose_neutral(value.clone(), window, cx),
            ))
        });
        let values: Vec<_> = values.collect();
        let is_guess = matches!(&photo.choice, Choice::Is(neutral) if neutral.is_guess());
        let guess = is_guess.then(|| note(words.get("neutral-guess")));
        let paint = (photo.choice == Choice::Paint)
            .then(|| self.paint_field(photo.task != Task::Neutral, window, cx));
        group()
            .child(choices(words.get("correct-light-how"), values).flex_col())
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
            warning(text, vec![])
        });
        let add = button(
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
        group()
            .child(normal(words.with("light-corrected", args)))
            .children(warnings)
            .child(row().child(add))
    }

    fn click_swatch(&self, refine: &Refine, photo: &OpenPhoto) -> Option<impl IntoElement + use<>> {
        let words = &self.words;
        let is_first = photo.places.swatches.is_empty();
        let text = match (&refine.only, is_first) {
            (Some(only), _) => {
                let mut places = photo.places.swatches.iter();
                if places.any(|p| p.swatch.is_same(only)) {
                    return None;
                }
                let name = self.swatch_name(only).into();
                match only {
                    Swatch::Paint(_) => words.with("click-this", [("paint", name)]),
                    Swatch::Mix(_) => words.with("click-mix", [("mix", name)]),
                }
            }
            (None, true) => words.get("click-paint"),
            // A printed page is complete.
            (None, false) if photo.sheet.is_some() => return None,
            (None, false) => words.get("click-next"),
        };
        Some(heading(text))
    }

    /// Asks about the boxes of a printed page that look like paper, but so would their paint.
    fn unsure_boxes(&self, photo: &OpenPhoto, cx: &mut Context<Self>) -> Option<Div> {
        let words = &self.words;
        let boxes: Vec<_> = photo.unsure().cloned().collect();
        if boxes.is_empty() {
            return None;
        }
        let boxes = boxes.into_iter().enumerate().map(|(at, place)| {
            let name = self.swatch_name(&place.swatch);
            let label = words.with("box-is-painted", [("paint", name.as_str().into())]);
            let about = place.swatch.paint().and_then(|id| self.state.paint(id));
            let about = about.map_or_else(
                || column().child(normal(name)),
                |paint| colours::paint_to_refine(words, paint),
            );
            let part = self.part_of_photo(photo, &place.area);
            let id = format!("painted-{at}");
            let yes = button_shown_as(id, IconName::Check, label, words.get("yes"), cx).on_click(
                cx.listener(move |desk, _, window, cx| {
                    desk.refine(window, cx, |refine| refine.take_box(&place));
                }),
            );
            div().flex().items_start().gap(INSIDE).children(part).child(
                column()
                    .flex_1()
                    .gap(TIGHT)
                    .child(about)
                    .child(row().child(yes)),
            )
        });
        let boxes: Vec<_> = boxes.collect();
        Some(
            group()
                .child(heading(words.get("is-this-painted")))
                .children(boxes),
        )
    }

    /// A place of the photo with a bit of what is around it.
    fn part_of_photo(&self, photo: &OpenPhoto, area: &Area) -> Option<Div> {
        const AROUND_IT: f64 = 1.5;
        let image = self.photo.as_ref()?.clone();
        let (width, height) = photo.view.dimensions();
        let (width, height) = (f64::from(width), f64::from(height));
        let Area([left, top, right, bottom]) = *area;
        let side = ((right - left) * width).max((bottom - top) * height) * AROUND_IT;
        let scale = f64::from(f32::from(COLOUR_MEDIUM)) / side;
        let start = |from: f64, to: f64, length: f64| (side - (from + to) * length) / 2.0 * scale;
        let size = |length: f64| px((length * scale) as f32);
        let image = img(image)
            .absolute()
            .left(px(start(left, right, width) as f32))
            .top(px(start(top, bottom, height) as f32))
            .w(size(width))
            .h(size(height));
        let part = div().relative().flex_none().size(COLOUR_MEDIUM);
        Some(part.overflow_hidden().child(image))
    }

    fn not_painted(&self, photo: &OpenPhoto) -> Option<impl IntoElement + use<>> {
        let names = photo.not_painted().map(|swatch| {
            let paint = swatch.paint().and_then(|id| self.state.paint(id));
            paint.map_or_else(|| self.swatch_name(swatch), |p| p.name.clone())
        });
        let names: Vec<_> = names.collect();
        let args = [("paints", self.words.list(&names).into())];
        (!names.is_empty()).then(|| note(self.words.with("not-painted", args)))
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
        let buttons = buttons();
        let buttons = match at {
            Some(_) => buttons
                .child(self.rest_button("cancel", cx))
                .child(self.drop_button(cx)),
            None => buttons.child(self.rest_button("cancel", cx)),
        };
        let part = column().gap(AROUND);
        let Some(tile) = photo.tile(area) else {
            // Without something neutral nothing is measured.
            let is_waiting = photo.places.neutral.is_empty();
            let part = if is_waiting {
                part.child(self.asked(photo, window, cx))
            } else {
                part.child(note(words.get("measuring")))
            };
            return part.child(buttons);
        };
        if let Some(problem) = &tile.message {
            return part
                .child(warning(words.tile_problem(problem), vec![]))
                .child(buttons);
        }
        let is_asked = refine.only.is_none() || at.is_some();
        let warnings = tile.warnings.iter();
        let warnings = warnings.map(|w| warning(words.tile_warning(*w), vec![]));
        let asked = is_asked.then(|| self.asked(photo, window, cx));
        // The choice of a further paint has its own way back.
        let is_adding = refine.mixing();
        let is_adding = is_adding.is_some_and(|m| m.is_choosing && !m.parts.is_empty());
        part.child(colour(words, tile.colour, COLOUR_LARGE, Surface::Panel))
            .children(warnings)
            .children(asked)
            .children((!is_adding).then_some(buttons))
    }

    /// The question what is painted at the opened place.
    fn asked(&self, photo: &OpenPhoto, window: &Window, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let is_paint = matches!(photo.painted, Painted::Paint);
        let paint = choice("is-paint", words.get("a-paint"), is_paint, cx).on_click(
            cx.listener(|desk, _, window, cx| desk.choose_painted(Painted::Paint, window, cx)),
        );
        let mix = choice("is-mix", words.get("a-mix"), !is_paint, cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.choose_mix(window, cx)));
        let title = words.get("what-is-this");
        let asked = column()
            .gap(AROUND)
            .child(heading(title.clone()))
            .child(row().child(choices(title, [paint, mix])));
        match &photo.painted {
            Painted::Paint => asked.child(self.paint_field(true, window, cx)),
            Painted::Mix => asked.child(self.project_mixes(cx)),
            Painted::OtherMix(mixing) => {
                let parts = mixing.parts.clone();
                let is_ready = parts.len() > 1 && !mixing.is_choosing;
                let ok = is_ready.then(|| {
                    let ok = main_button("take-mix", IconName::Check, words.get("ok"), cx);
                    row().child(ok.on_click(cx.listener(move |desk, _, window, cx| {
                        desk.take_mix(parts.clone(), window, cx);
                    })))
                });
                asked
                    .child(self.mix_parts(mixing, None, window, cx))
                    .children(ok)
            }
        }
    }

    fn project_mixes(&self, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let mixes = &self.state.shelf.for_sheet.mixes;
        let lines = mixes.iter().map(|m| m.parts.len()).max().unwrap_or(0);
        let all = mixes.iter().enumerate().map(|(at, mix)| {
            let parts = mix.parts.clone();
            let shown = MixCard {
                colour: mix.colour,
                parts: parts.iter().map(|p| self.part_in_drops(p)).collect(),
                about: None,
                lines,
            };
            let card = mix_card(words, format!("mix-{at}"), shown, None, cx);
            let card = card.on_click(cx.listener(move |desk, _, window, cx| {
                desk.take_mix(parts.clone(), window, cx);
            }));
            div().flex().child(card.flex_1())
        });
        let all: Vec<_> = all.collect();
        let other = button("other-mix", IconName::Plus, words.get("another-mix"), cx).on_click(
            cx.listener(|desk, _, window, cx| {
                desk.choose_painted(Painted::OtherMix(Mixing::new(Vec::new())), window, cx);
            }),
        );
        column()
            .gap(AROUND)
            .child(small(words.get("project-mixes")))
            .child(cards(all))
            .child(row().child(other))
    }

    fn measured_swatches(
        &self,
        refine: &Refine,
        photo: &OpenPhoto,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let words = &self.words;
        let swatches = &photo.places.swatches;
        let label = if photo.is_emptied() {
            words.get("remove-all")
        } else if swatches.is_empty() {
            return None;
        } else {
            words.count("save-colours", photo.ready())
        };
        let can_save = refine.is_unsaved() && (photo.ready() > 0 || swatches.is_empty());
        let save = can_save.then(|| {
            let save = main_button("save-photo", IconName::Save, label, cx)
                .on_click(cx.listener(|desk, _, _, cx| desk.save_photo(cx)));
            row().child(save)
        });
        let known = match &self.state.shelf.paints {
            Some(Ok(paints)) => paints.as_slice(),
            _ => &[],
        };
        let is_rough = photo.is_rough(known);
        let rows = swatches.iter().enumerate().rev();
        let rows: Vec<_> = rows
            .map(|(at, place)| {
                let tile = photo.tile(&place.area);
                let shown = match &place.swatch {
                    Swatch::Paint(paint) => self.measured_paint(paint, tile, is_rough),
                    Swatch::Mix(parts) => self.measured_mix(parts, tile),
                };
                self.measured_swatch(at, place, tile, shown, cx)
            })
            .collect();
        Some(column().gap(AROUND).children(save).children(rows))
    }

    /// The colour of a paint in the catalogue, and its own.
    fn measured_paint(&self, paint: &PaintId, tile: Option<&Tile>, is_rough: bool) -> Div {
        let words = &self.words;
        let paint = self.state.paint(paint);
        let own = tile.and_then(|t| t.colour);
        let known = paint.and_then(ResolvedPaint::catalogue_colour);
        let known = known.map(Colour::lab);
        // The mark is about this measurement, not about the ones before.
        let paint = paint.map(|p| ResolvedPaint {
            rough: is_rough,
            ..p.clone()
        });
        let compared = match (&paint, known, own) {
            (Some(paint), Some(known), Some(own)) => {
                let compared = self.compared_with_known(paint, [known, own]);
                Some(compared.into_any_element())
            }
            (_, None, Some(_)) => Some(normal(words.get("no-chart")).into_any_element()),
            _ => None,
        };
        let shown = match (&paint, known, own) {
            (Some(paint), Some(known), Some(own)) => {
                column().child(self.known_and_own(paint, [known, own], COLOUR_MEDIUM))
            }
            (paint, known, own) => {
                let key = match paint.as_ref().filter(|_| known.is_some()) {
                    Some(paint) => known_as(paint),
                    None => "yours",
                };
                let only = Sample {
                    colour: known.or(own),
                    look: paint.as_ref().map_or(Look::Flat, |p| p.look),
                };
                let only = colour(words, only, COLOUR_MEDIUM, Surface::Panel);
                column().gap(TIGHT).child(only).child(small(words.get(key)))
            }
        };
        let about = column()
            .flex_1()
            .gap(TIGHT)
            .children(paint.map(|p| colours::paint_to_refine(words, &p)))
            .children(compared);
        div()
            .flex()
            .items_start()
            .gap(INSIDE)
            .child(shown.flex_none().w(COLOUR_LARGE))
            .child(about)
    }

    /// The expected colour of a mix, and its own.
    fn measured_mix(&self, parts: &[Part], tile: Option<&Tile>) -> Div {
        let words = &self.words;
        let about = group().child(name(self.in_drops(parts)));
        let Some((tile, own)) = tile.and_then(|t| Some((t, t.colour?))) else {
            return about;
        };
        let mix = tile.mix.as_ref();
        let Some(expected) = mix.and_then(|m| m.expected) else {
            return about.child(wide_colour(words, own, COLOUR_MEDIUM, Surface::Panel));
        };
        let halves = [(words.get("expected"), expected), (words.get("yours"), own)];
        let not_measured = mix.iter().flat_map(|m| &m.not_measured);
        let not_measured = not_measured.map(|paint| {
            let args = [("paint", paint.name.as_str().into())];
            note(words.with("mix-not-measured", args))
        });
        let is_alone = mix.is_some_and(|m| m.fit == Some(Fit::Alone));
        about
            .child(pair(words, halves, COLOUR_MEDIUM, Surface::Panel))
            .child(normal(capitalised(
                &words.than_expected(tile.difference().as_ref()),
            )))
            .children(not_measured)
            .children(is_alone.then(|| warning(words.get("mix-unexplained"), vec![])))
    }

    /// What is measured at a place, with what to know about it and a button to change it.
    fn measured_swatch(
        &self,
        at: usize,
        place: &SwatchPlace,
        tile: Option<&Tile>,
        shown: Div,
        cx: &mut Context<Self>,
    ) -> Div {
        let words = &self.words;
        let problem = tile.and_then(|t| t.message.as_ref());
        let problem = problem.map(|p| warning(words.tile_problem(p), vec![]));
        let warnings = tile.map(|t| t.warnings.as_slice()).unwrap_or_default();
        let warnings = warnings
            .iter()
            .map(|w| warning(words.tile_warning(*w), vec![]));
        let name = self.swatch_name(&place.swatch);
        let label = words.with("change-paint", [("paint", name.into())]);
        let [x0, y0, x1, y1] = place.area.0;
        let middle = [(x0 + x1) / 2.0, (y0 + y1) / 2.0];
        let shown_name = words.get("change");
        let change = button_shown_as(
            format!("change-{at}"),
            IconName::Pencil,
            label,
            shown_name,
            cx,
        )
        .on_click(cx.listener(move |desk, _, window, cx| desk.press_photo(middle, window, cx)));
        group()
            .child(line())
            .child(shown)
            .children(problem)
            .children(warnings)
            .child(row().child(change))
    }
}
