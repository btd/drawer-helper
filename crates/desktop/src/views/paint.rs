//! One paint, and the form for a paint that is not in the catalogue.

use gpui_kit::{App, Context, Div, Entity, Window, component::input::InputState, div, prelude::*};
use paint_core::{
    advice::TargetResult,
    catalogue::{ColourUsed, ProductType, ResolvedPaint},
    colour::{Colour, difference},
    message::Missing,
    solver::Verdict,
};

use super::{column, row, shelf::capitalised, warning};
use crate::{
    CORRECT, Desk,
    icons::IconName,
    look,
    state::{FormProblem, read_code},
    work::PaintId,
};

impl Desk {
    pub(crate) fn paint_page(&self, paint: &ResolvedPaint, cx: &mut Context<Self>) -> Div {
        let id = PaintId::of(paint);
        let change = if paint.owned {
            let remove = look::icon_button("remove", IconName::Trash, self.words.get("remove"), cx);
            row().flex_wrap().gap_3().child(
                remove.on_click(cx.listener(move |desk, _, _, cx| desk.own(id.clone(), false, cx))),
            )
        } else {
            let add = look::main_button("add", IconName::Plus, self.words.get("add-to-shelf"), cx);
            row().flex_wrap().gap_3().child(
                add.on_click(cx.listener(move |desk, _, window, cx| desk.add(&id, window, cx))),
            )
        };
        let own = PaintId::of(paint);
        let refine = look::icon_button(
            "refine-paint",
            IconName::Image,
            self.words.get("refine-paint"),
            cx,
        )
        .on_click(cx.listener(move |desk, _, window, cx| {
            desk.start_refining(Some(own.clone()), window, cx);
        }));
        let correct = look::icon_button(CORRECT, IconName::Pencil, self.words.get("correct"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.correct_paint(window, cx)));
        column()
            .gap_4()
            .p_4()
            .child(self.close_side(cx))
            .child(look::paint_line(&self.words, paint, None))
            .child(self.colour_of(paint))
            .children(self.instead(paint))
            .child(change.child(refine).child(correct))
            .children(self.measurements(cx))
    }

    /// The photos in which the opened paint was measured.
    fn measurements(&self, cx: &mut Context<Self>) -> Option<Div> {
        let words = &self.words;
        let measured = self.state.readings()?;
        let is_by_hand = measured.paint.colour_used == Some(ColourUsed::Measured);
        let by_hand = is_by_hand.then(|| look::text(words.get("by-hand-wins")));
        let newest_first = measured.readings.iter().enumerate().rev();
        let rows = newest_first.map(|(index, reading)| {
            let marks = [(reading.odd, "reading-odd"), (reading.rough, "rough")];
            let marks = marks.iter().filter(|(applies, _)| *applies);
            let marks: Vec<_> = marks.map(|(_, key)| look::mark(words.get(key))).collect();
            let problem = reading.message.as_ref();
            let problem = problem.map(|p| look::text(words.reading_problem(p)));
            let is_unused = !reading.used && !is_by_hand && reading.colour.is_some();
            let unused = is_unused.then(|| look::dim(words.get("reading-unused")));
            let photo = reading.photo.clone();
            let name = [("photo", reading.file.as_str().into())];
            let remove = look::control(
                format!("remove-reading-{index}"),
                words.with("remove-reading", name),
                cx,
            )
            .flex()
            .child(look::icon_face(IconName::Trash, words.get("remove-place")))
            .on_click(cx.listener(move |desk, _, _, cx| desk.remove_reading(photo.clone(), cx)));
            let about = column()
                .flex_1()
                .gap_1()
                .child(look::text(reading.file.clone()))
                .child(look::dim(words.date(&reading.added)))
                .child(row().flex_wrap().gap_2().children(marks))
                .children(unused)
                .children(problem)
                .child(row().pt_1().child(remove));
            div()
                .flex()
                .gap_3()
                .child(look::sample(words, reading.colour, look::SAMPLE_SMALL))
                .child(about)
        });
        let part = column()
            .gap_4()
            .pt_3()
            .border_t_1()
            .border_color(look::grey(look::LINE));
        Some(
            part.child(look::title(words.get("measurements")))
                .children(by_hand)
                .children(rows),
        )
    }

    fn close_side(&self, cx: &mut Context<Self>) -> Div {
        let close = look::icon_button("close-side", IconName::X, self.words.get("close"), cx)
            .on_click(cx.listener(|desk, _, _, cx| desk.open_side(None, cx)));
        row().justify_end().child(close)
    }

    /// The colour, and where it comes from.
    fn colour_of(&self, paint: &ResolvedPaint) -> Div {
        let words = &self.words;
        let from = match paint.colour_used {
            Some(ColourUsed::Photo) => words.count("colour-photos", paint.photos),
            Some(ColourUsed::Measured) => words.get("colour-measured"),
            Some(ColourUsed::Chart) => words.get("colour-chart"),
            None => words.get("colour-none"),
        };
        let sample = |colour: Option<&Colour>, key: Option<&str>| {
            let square = look::sample(words, colour.map(Colour::lab), look::SAMPLE_BIG);
            let name = key.map(|key| look::dim(words.get(key)));
            column().gap_1().child(square).children(name)
        };
        let samples = div().flex().flex_wrap().gap_4();
        let (samples, compared) = match (&paint.chart_colour, &paint.measured_colour) {
            (Some(chart), Some(own)) => {
                let words_for = words.difference(&difference(chart.lab(), own.lab()));
                let args = [("difference", words_for.into())];
                (
                    samples
                        .child(sample(Some(chart), Some("chart")))
                        .child(sample(Some(own), Some("yours"))),
                    Some(look::text(words.with("compared-with-chart", args))),
                )
            }
            _ => (samples.child(sample(paint.colour(), None)), None),
        };
        column()
            .gap_2()
            .child(samples)
            .children(compared)
            .child(look::dim(from))
    }

    /// Whether owned paints can replace one that is not owned.
    fn instead(&self, paint: &ResolvedPaint) -> Option<Div> {
        let words = &self.words;
        let part = column()
            .gap_3()
            .pt_3()
            .border_t_1()
            .border_color(look::grey(look::LINE));
        if !paint.owned && !paint.mixable {
            return Some(part.child(look::text(words.get("not-mixable"))));
        }
        let title = look::title(words.get("mix-or-buy"));
        let content = match self.state.mix()? {
            Some(result) => self.mix(result),
            None => column().child(look::dim(words.get("loading"))),
        };
        Some(part.child(title).child(content))
    }

    fn mix(&self, result: &TargetResult) -> Div {
        let words = &self.words;
        let Some(recipe) = &result.recommended else {
            return column().child(look::text(words.get("nothing-to-mix")));
        };
        let advice = match result.verdict {
            Some(Verdict::Close) => "mix-close",
            Some(Verdict::Near) => "mix-near",
            Some(Verdict::OutOfReach) | None => "mix-far",
        };
        let compared = result.target.lab().map(|wanted| {
            let own = words.difference(&difference(wanted, recipe.predicted));
            let args = [("difference", own.into())];
            look::text(words.with("compared-with-paint", args))
        });
        column()
            .gap_3()
            .child(look::text(words.get(advice)))
            .child(look::sample(
                words,
                Some(recipe.predicted),
                look::SAMPLE_BIG,
            ))
            .children(compared)
            .child(look::paints(words, recipe))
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
        let told = |what: Missing| is_missing(what).then(|| look::text(words.missing(what)));
        let field = |key, input, problem: Option<_>| {
            self.form_field(key, key, input, window, cx)
                .children(problem)
        };
        let range = field("field-range", &form.range, None);
        let vendor = field("field-vendor", &form.vendor, told(Missing::Vendor));
        let code = field("field-code", &form.code, told(Missing::Code));
        let name = field("field-name", &form.name, told(Missing::Name));
        let invalid = (problem == Some(&FormProblem::InvalidColour))
            .then(|| look::text(words.get("colour-invalid")))
            .or_else(|| told(Missing::ChartColour));
        let colour = field("field-colour", &form.colour, invalid);
        let types = self.types(cx).children(told(Missing::ProductType));
        let taken = match problem {
            Some(FormProblem::Taken(paint)) => {
                let args = [("paint", paint.as_str().into())];
                Some(look::text(words.with("code-taken", args)))
            }
            _ => None,
        };
        let add = look::main_button("add-new", IconName::Plus, words.get("add-to-shelf"), cx)
            .on_click(cx.listener(|desk, _, _, cx| desk.add_new(cx)));
        column()
            .gap_4()
            .p_4()
            .child(
                row()
                    .child(look::title(words.get("new-paint")).flex_1())
                    .child(self.close_side(cx)),
            )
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
        column()
            .gap_1()
            .child(look::text(label.clone()))
            .child(look::field(id, label, input, window, cx))
    }

    fn types(&self, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let types = ProductType::ALL.map(|kind| {
            let label = capitalised(&words.product_type(kind));
            let is_chosen = self.form.kind == Some(kind);
            look::choice(format!("type-{}", kind.name()), label, is_chosen, cx).on_click(
                cx.listener(move |desk, _, _, cx| {
                    desk.form.kind = Some(kind);
                    cx.notify();
                }),
            )
        });
        column()
            .gap_1()
            .child(look::text(words.get("field-type")))
            .child(row().child(look::choices(words.get("field-type"), types)))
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
            .children(is_missing.then(|| look::text(words.missing(Missing::Name))));
        let range = self.form_field("field-range", "field-range", &form.range, window, cx);
        let typed = read_code(&form.colour.read(cx).value());
        let typed = typed.map(|c| look::sample(words, Some(c.lab()), look::SAMPLE_SMALL));
        let is_invalid = problem == Some(&FormProblem::InvalidColour);
        let colour = self
            .form_field(
                "field-colour",
                "field-hand-colour",
                &form.colour,
                window,
                cx,
            )
            .children(is_invalid.then(|| look::text(words.get("colour-invalid"))))
            .child(look::dim(words.get("hand-colour-how")))
            .children(typed);
        let changed = match problem {
            Some(FormProblem::Changed(paint)) => {
                let args = [("paint", paint.as_str().into())];
                Some(warning(look::text(words.with("paint-changed", args))))
            }
            _ => None,
        };
        let save = look::main_button("save-paint", IconName::Save, words.get("save"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.save_correction(window, cx)));
        let cancel = look::button("cancel", words.get("cancel"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.cancel_correction(window, cx)));
        column()
            .gap_4()
            .p_4()
            .child(look::title(words.get("correct-paint")))
            .child(look::paint_line(words, paint, None))
            .children(changed)
            .child(name)
            .child(range)
            .child(self.types(cx))
            .child(colour)
            .child(row().flex_wrap().gap_3().child(save).child(cancel))
    }
}
