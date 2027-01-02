//! One paint, and the form for a paint that is not in the catalogue.

use gpui_kit::{
    App, Context, Div, Entity, Pixels, Window, component::input::InputState, div, prelude::*,
};
use paint_core::{
    catalogue::{ColourUsed, ProductType, ResolvedPaint},
    colour::{Colour, Lab, difference},
    learning::{Fit, Strength},
    message::Missing,
    swatches::MixReading,
};

use super::{buttons, column, group, named, row, shelf::capitalised, warning};
use crate::{
    CORRECT, Desk,
    icons::IconName,
    look::{
        colours::{self, colour, pair, wide_colour},
        elements::{
            Pressable, bare_button, button, button_shown_as, choice, choices, field, heading, line,
            main_button, mark, normal, note, panel_heading, small,
        },
        foundation::*,
        paints::Sample,
    },
    state::{FormProblem, Swatch, ingredients, parts_of_mix, read_code},
    work::{ListFor, PaintId},
};

/// What the colour of a paint in the catalogue is called.
pub(super) fn known_as(paint: &ResolvedPaint) -> &'static str {
    match paint.estimated_colour {
        Some(_) => "estimate",
        None => "chart",
    }
}

impl Desk {
    pub(crate) fn paint_page(&self, paint: &ResolvedPaint, cx: &mut Context<Self>) -> Div {
        let id = PaintId::of(paint);
        let change = if paint.owned {
            let remove = button("remove", IconName::Trash, self.words.get("remove"), cx);
            buttons().child(
                remove.on_click(cx.listener(move |desk, _, _, cx| desk.own(id.clone(), false, cx))),
            )
        } else {
            let add = main_button("add", IconName::Plus, self.words.get("add-to-shelf"), cx);
            buttons().child(
                add.on_click(cx.listener(move |desk, _, window, cx| desk.add(&id, window, cx))),
            )
        };
        let own = PaintId::of(paint);
        let refine = button(
            "refine-paint",
            IconName::Image,
            self.words.get("refine-paint"),
            cx,
        )
        .on_click(cx.listener(move |desk, _, window, cx| {
            desk.start_refining(Some(Swatch::Paint(own.clone())), window, cx);
        }));
        let correct = button(CORRECT, IconName::Pencil, self.words.get("correct"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.correct_paint(window, cx)));
        column()
            .gap(AROUND)
            .children(self.taken(cx))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(GROUP)
                    .child(colours::paint(&self.words, paint, None).flex_1())
                    .child(self.close_side(cx)),
            )
            .child(self.colour_of(paint))
            .child(change.child(refine).child(correct))
            .children(self.instead(paint, cx))
            .children(self.measurements(cx))
            .children(self.in_mixes(paint, cx))
    }

    /// The photos in which the opened paint was measured.
    fn measurements(&self, cx: &mut Context<Self>) -> Option<Div> {
        let words = &self.words;
        let measured = self.state.readings()?;
        let is_by_hand = measured.paint.colour_used == Some(ColourUsed::Measured);
        let by_hand = is_by_hand.then(|| normal(words.get("by-hand-wins")));
        let newest_first = measured.readings.iter().enumerate().rev();
        let rows = newest_first.map(|(index, reading)| {
            let marks = [(reading.odd, "reading-odd"), (reading.rough, "rough")];
            let marks = marks.iter().filter(|(applies, _)| *applies);
            let marks: Vec<_> = marks.map(|(_, key)| mark(words.get(key))).collect();
            let problem = reading.message.as_ref();
            let problem = problem.map(|p| normal(words.reading_problem(p)));
            let is_unused = !reading.used && !is_by_hand && reading.colour.is_some();
            let unused = is_unused.then(|| note(words.get("reading-unused")));
            let shown = Sample {
                colour: reading.colour,
                look: measured.paint.look,
            };
            let photo = reading.photo.clone();
            let name = [("photo", reading.file.as_str().into())];
            let remove = button_shown_as(
                format!("remove-reading-{index}"),
                IconName::Trash,
                words.with("remove-reading", name),
                words.get("remove-place"),
                cx,
            )
            .on_click(cx.listener(move |desk, _, _, cx| desk.remove_reading(photo.clone(), cx)));
            let about = column()
                .flex_1()
                .gap(TIGHT)
                .child(normal(reading.file.clone()))
                .child(small(words.date(&reading.added)))
                .child(buttons().children(marks))
                .children(unused)
                .children(problem)
                .child(row().pt(TIGHT).child(remove));
            div()
                .flex()
                .gap(GROUP)
                .child(colour(words, shown, COLOUR_MEDIUM, Surface::Panel))
                .child(about)
        });
        let part = column().gap(AROUND).child(line());
        Some(
            part.child(heading(words.get("measurements")))
                .children(by_hand)
                .children(rows),
        )
    }

    /// The measured mixes with this paint, and what they say about it.
    fn in_mixes(&self, paint: &ResolvedPaint, cx: &mut Context<Self>) -> Option<Div> {
        let words = &self.words;
        let mixes = self.state.mixes_of_paint();
        if mixes.is_empty() {
            return None;
        }
        let learned = paint.learned.as_ref().and_then(|l| l.in_words());
        let learned = learned.map(|word| {
            normal(words.get(match word {
                Strength::Stronger => "mixes-stronger",
                Strength::Weaker => "mixes-weaker",
                Strength::AsExpected => "mixes-as-expected",
            }))
        });
        let newest_first = mixes.iter().enumerate().rev();
        let rows: Vec<_> = newest_first
            .map(|(index, mix)| self.measured_in(index, mix, cx))
            .collect();
        Some(
            column()
                .gap(AROUND)
                .child(line())
                .child(heading(words.get("in-mixes")))
                .children(learned)
                .children(rows),
        )
    }

    fn measured_in(&self, index: usize, mix: &MixReading, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let parts = parts_of_mix(&mix.ingredients);
        let drops = self.in_drops(&parts);
        let shown = match (mix.expected, mix.colour) {
            (Some(expected), Some(own)) => {
                let halves = [(words.get("expected"), expected), (words.get("yours"), own)];
                Some(div().child(pair(words, halves, COLOUR_MEDIUM, Surface::Panel)))
            }
            (None, Some(own)) => {
                let own = wide_colour(words, own, COLOUR_MEDIUM, Surface::Panel);
                Some(div().child(own))
            }
            (_, None) => None,
        };
        let differs = mix.expected.and(mix.colour).map(|_| {
            let differs = words.than_expected(mix.difference().as_ref());
            normal(capitalised(&differs))
        });
        let fit = match mix.fit {
            Some(Fit::Apart) => Some("mix-apart"),
            Some(Fit::Alone) => Some("mix-alone"),
            Some(Fit::Fits) | None => None,
        };
        let problem = mix.message.as_ref();
        let problem = problem.map(|p| normal(words.reading_problem(p)));
        let is_unused = !mix.used && mix.colour.is_some();
        let unused = is_unused.then(|| note(words.get("reading-unused")));
        let rough = mix.rough.then(|| mark(words.get("rough")));
        let named = |key| {
            let args = [
                ("mix", drops.as_str().into()),
                ("photo", mix.file.as_str().into()),
            ];
            words.with(key, args)
        };
        let file = mix.file.clone();
        let correct = button_shown_as(
            format!("correct-mix-{index}"),
            IconName::Pencil,
            named("correct-mix"),
            words.get("correct"),
            cx,
        )
        .on_click(cx.listener(move |desk, _, window, cx| {
            desk.correct_photo(file.clone(), window, cx);
        }));
        let photo = mix.photo.clone();
        let remove = button_shown_as(
            format!("remove-mix-{index}"),
            IconName::Trash,
            named("remove-mix"),
            words.get("remove-place"),
            cx,
        )
        .on_click(cx.listener(move |desk, _, _, cx| {
            desk.remove_mix(photo.clone(), ingredients(&parts), cx);
        }));
        column()
            .gap(INSIDE)
            .child(normal(drops.clone()))
            .children(shown)
            .children(differs)
            .children(fit.map(|key| warning(words.get(key), vec![])))
            .children(problem)
            .children(unused)
            .child(buttons().children(rough))
            .child(
                column()
                    .gap(TIGHT)
                    .child(normal(mix.file.clone()))
                    .child(small(words.date(&mix.added))),
            )
            .child(buttons().child(correct).child(remove))
    }

    fn close_side(&self, cx: &mut Context<Self>) -> Pressable {
        bare_button("close-side", IconName::X, self.words.get("close"), cx)
            .on_click(cx.listener(|desk, _, _, cx| desk.open_side(None, cx)))
    }

    /// The colour, and where it comes from.
    fn colour_of(&self, paint: &ResolvedPaint) -> Div {
        let words = &self.words;
        let from = match paint.colour_used {
            Some(ColourUsed::Photo) => words.count("colour-photos", paint.photos),
            Some(ColourUsed::Measured) => words.get("colour-measured"),
            Some(ColourUsed::Estimated) => match &paint.estimated_from {
                Some(from) => words.with("estimated-from", [("paint", from.as_str().into())]),
                None => words.get("estimated-alone"),
            },
            Some(ColourUsed::Chart) => words.get("colour-chart"),
            None => words.get("colour-none"),
        };
        let own = paint.measured_colour.as_ref().map(Colour::lab);
        let (shown, compared) = match (paint.catalogue_colour().map(Colour::lab), own) {
            (Some(known), Some(own)) => (
                column().child(self.known_and_own(paint, [known, own], COLOUR_LARGE)),
                Some(self.compared_with_known(paint, [known, own])),
            ),
            _ => {
                let only = wide_colour(words, Sample::of(paint), COLOUR_LARGE, Surface::Panel);
                (only, None)
            }
        };
        let is_estimated = paint.colour_used == Some(ColourUsed::Estimated);
        let chart = paint.chart_colour.as_ref().filter(|_| is_estimated);
        let chart = chart.map(|chart| {
            let chart = Sample {
                colour: Some(chart.lab()),
                look: paint.look,
            };
            row()
                .gap(INSIDE)
                .child(colour(words, chart, COLOUR_SMALL, Surface::Panel))
                .child(small(words.get("chart")))
        });
        group()
            .child(shown)
            .children(compared)
            .child(note(from))
            .children(chart)
    }

    /// The colour of a paint in the catalogue, touching the one that was measured.
    pub(super) fn known_and_own(
        &self,
        paint: &ResolvedPaint,
        colours: [Lab; 2],
        height: Pixels,
    ) -> impl IntoElement + use<> {
        let words = &self.words;
        let [known, own] = colours.map(|colour| Sample {
            colour: Some(colour),
            look: paint.look,
        });
        let halves = [
            (words.get(known_as(paint)), known),
            (words.get("yours"), own),
        ];
        pair(words, halves, height, Surface::Panel)
    }

    pub(super) fn compared_with_known(
        &self,
        paint: &ResolvedPaint,
        [known, own]: [Lab; 2],
    ) -> impl IntoElement + use<> {
        let words = &self.words;
        let key = match paint.estimated_colour {
            Some(_) => "compared-with-estimate",
            None => "compared-with-chart",
        };
        let differs = words.difference(&difference(known, own));
        normal(words.with(key, [("difference", differs.into())]))
    }

    /// What to do without a paint that is not owned.
    fn instead(&self, paint: &ResolvedPaint, cx: &mut Context<Self>) -> Option<Div> {
        let without =
            (!paint.owned).then(|| self.cannot_get_it(paint, &ListFor::All, false, cx))?;
        Some(column().gap(AROUND).child(line()).child(without))
    }

    pub(crate) fn new_paint(
        &self,
        problem: Option<&FormProblem>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let words = &self.words;
        let form = &self.form;
        let is_missing = |what: Missing| match problem {
            Some(FormProblem::Missing(all)) => all.contains(&what),
            _ => false,
        };
        let told = |what: Missing| is_missing(what).then(|| normal(words.missing(what)));
        let field = |key, input, problem: Option<_>| {
            self.form_field(key, key, input, window, cx)
                .children(problem)
        };
        let range = field("field-range", &form.range, None);
        let vendor = field("field-vendor", &form.vendor, told(Missing::Vendor));
        let code = field("field-code", &form.code, told(Missing::Code));
        let name = field("field-name", &form.name, told(Missing::Name));
        let invalid = (problem == Some(&FormProblem::InvalidColour))
            .then(|| normal(words.get("colour-invalid")))
            .or_else(|| told(Missing::ChartColour));
        let colour = field("field-colour", &form.colour, invalid);
        let types = self.types(cx).children(told(Missing::ProductType));
        let taken = match problem {
            Some(FormProblem::Taken(paint)) => {
                let args = [("paint", paint.as_str().into())];
                Some(normal(words.with("code-taken", args)))
            }
            _ => None,
        };
        let add = main_button("add-new", IconName::Plus, words.get("add-to-shelf"), cx)
            .on_click(cx.listener(|desk, _, _, cx| desk.add_new(cx)));
        column()
            .gap(AROUND)
            .child(panel_heading(
                words.get("new-paint"),
                vec![self.close_side(cx)],
            ))
            .child(vendor)
            .child(range)
            .child(code)
            .child(name)
            .child(types)
            .child(colour)
            .children(taken)
            .child(row().child(add))
    }

    fn form_field(
        &self,
        id: &'static str,
        label: &str,
        input: &Entity<InputState>,
        window: &Window,
        cx: &App,
    ) -> Div {
        let label = self.words.get(label);
        let name = match id {
            "field-code" => IconName::Hash,
            "field-colour" => IconName::Palette,
            _ => IconName::Pencil,
        };
        named(label.clone(), field(id, label, name, input, window, cx))
    }

    fn types(&self, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let types = ProductType::ALL.map(|kind| {
            let label = capitalised(&words.product_type(kind));
            let is_chosen = self.form.kind == Some(kind);
            choice(format!("type-{}", kind.name()), label, is_chosen, cx).on_click(cx.listener(
                move |desk, _, _, cx| {
                    desk.form.kind = Some(kind);
                    cx.notify();
                },
            ))
        });
        column()
            .gap(TIGHT)
            .child(normal(words.get("field-type")))
            .child(row().child(choices(words.get("field-type"), types)))
    }

    pub(crate) fn correct_page(
        &self,
        paint: &ResolvedPaint,
        problem: Option<&FormProblem>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let words = &self.words;
        let form = &self.form;
        let is_missing = matches!(problem, Some(FormProblem::Missing(_)));
        let name = self
            .form_field("field-name", "field-name", &form.name, window, cx)
            .children(is_missing.then(|| normal(words.missing(Missing::Name))));
        let range = self.form_field("field-range", "field-range", &form.range, window, cx);
        let typed = read_code(&form.colour.read(cx).value());
        let typed = typed.map(|c| colour(words, Some(c.lab()), COLOUR_MEDIUM, Surface::Panel));
        let is_invalid = problem == Some(&FormProblem::InvalidColour);
        let colour = self
            .form_field(
                "field-colour",
                "field-hand-colour",
                &form.colour,
                window,
                cx,
            )
            .children(is_invalid.then(|| normal(words.get("colour-invalid"))))
            .child(note(words.get("hand-colour-how")))
            .children(typed);
        let changed = match problem {
            Some(FormProblem::Changed(paint)) => {
                let args = [("paint", paint.as_str().into())];
                Some(warning(words.with("paint-changed", args), vec![]))
            }
            _ => None,
        };
        let save = main_button("save-paint", IconName::Save, words.get("save"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.save_correction(window, cx)));
        let cancel = button("cancel", IconName::X, words.get("cancel"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.cancel_correction(window, cx)));
        column()
            .gap(AROUND)
            .child(heading(words.get("correct-paint")))
            .child(colours::paint(words, paint, None))
            .children(changed)
            .child(name)
            .child(range)
            .child(self.types(cx))
            .child(colour)
            .child(buttons().child(save).child(cancel))
    }
}
