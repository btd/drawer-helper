//! One paint, and the form for a paint that is not in the catalogue.

use gpui_kit::{Context, Div, Entity, Window, component::input::InputState, div, prelude::*};
use paint_core::{
    advice::TargetResult,
    catalogue::{ColourUsed, ProductType, ResolvedPaint},
    colour::{Colour, difference},
    message::Missing,
    solver::Verdict,
};

use super::{column, row, shelf::capitalised};
use crate::{Desk, look, state::FormProblem, work::PaintId};

impl Desk {
    pub(crate) fn paint_page(&self, paint: &ResolvedPaint, cx: &mut Context<Self>) -> Div {
        let id = PaintId::of(paint);
        let change = if paint.owned {
            let remove = look::button("remove", self.words.get("remove"), cx);
            row().flex_wrap().gap_3().child(
                remove.on_click(cx.listener(move |desk, _, _, cx| desk.own(id.clone(), false, cx))),
            )
        } else {
            let add = look::main_button("add", self.words.get("add-to-shelf"), cx);
            row().flex_wrap().gap_3().child(
                add.on_click(cx.listener(move |desk, _, window, cx| desk.add(&id, window, cx))),
            )
        };
        let own = PaintId::of(paint);
        let refine = look::button("refine-paint", self.words.get("refine-paint"), cx).on_click(
            cx.listener(move |desk, _, window, cx| {
                desk.start_refining(Some(own.clone()), window, cx);
            }),
        );
        column()
            .gap_4()
            .p_4()
            .child(self.close_side(cx))
            .child(look::paint_line(&self.words, paint, None))
            .child(self.colour_of(paint))
            .children(self.instead(paint))
            .child(change.child(refine))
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
            .child(look::framed().px_3().child(words.get("remove-place")))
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
            part.child(look::big(words.get("measurements")))
                .children(by_hand)
                .children(rows),
        )
    }

    fn close_side(&self, cx: &mut Context<Self>) -> Div {
        let close = look::button("close-side", self.words.get("close"), cx)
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
        let title = look::big(words.get("mix-or-buy"));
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
        let field = |key: &'static str, input: &Entity<InputState>, problem: Option<_>| {
            let label = words.get(key);
            column()
                .gap_1()
                .child(look::text(label.clone()))
                .child(look::field(key, label, input, window, cx))
                .children(problem)
        };
        let vendor = field("field-vendor", &form.vendor, told(Missing::Vendor));
        let code = field("field-code", &form.code, told(Missing::Code));
        let name = field("field-name", &form.name, told(Missing::Name));
        let invalid = (problem == Some(&FormProblem::InvalidColour))
            .then(|| look::text(words.get("colour-invalid")))
            .or_else(|| told(Missing::ChartColour));
        let colour = field("field-colour", &form.colour, invalid);
        let types = ProductType::ALL.map(|kind| {
            let label = capitalised(&words.product_type(kind));
            let is_chosen = form.kind == Some(kind);
            look::choice(format!("type-{}", kind.name()), label, is_chosen, cx).on_click(
                cx.listener(move |desk, _, _, cx| {
                    desk.form.kind = Some(kind);
                    cx.notify();
                }),
            )
        });
        let types = column()
            .gap_1()
            .child(look::text(words.get("field-type")))
            .child(row().flex_wrap().gap_1().children(types))
            .children(told(Missing::ProductType));
        let taken = match problem {
            Some(FormProblem::Taken(paint)) => {
                let args = [("paint", paint.as_str().into())];
                Some(look::text(words.with("code-taken", args)))
            }
            _ => None,
        };
        let add = look::main_button("add-new", words.get("add-to-shelf"), cx)
            .on_click(cx.listener(|desk, _, _, cx| desk.add_new(cx)));
        column()
            .gap_4()
            .p_4()
            .child(
                row()
                    .child(look::big(words.get("new-paint")).flex_1())
                    .child(self.close_side(cx)),
            )
            .child(vendor)
            .child(code)
            .child(name)
            .child(types)
            .child(colour)
            .children(taken)
            .child(row().child(add))
    }
}
