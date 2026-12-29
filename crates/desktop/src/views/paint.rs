//! One paint, and the form for a paint that is not in the catalogue.

use gpui_kit::{Context, Div, Entity, Window, component::input::InputState, div, prelude::*};
use paint_core::{
    catalogue::{ColourUsed, ProductType, ResolvedPaint},
    colour::{Colour, difference},
    message::Missing,
};

use super::{column, row, shelf::capitalised};
use crate::{Desk, look, state::FormProblem, work::PaintId};

impl Desk {
    pub(crate) fn paint_page(&self, paint: &ResolvedPaint, cx: &mut Context<Self>) -> Div {
        let id = PaintId::of(paint);
        let change = if paint.owned {
            let remove = look::button("remove", self.words.get("remove"), cx);
            row().child(
                remove.on_click(cx.listener(move |desk, _, _, cx| desk.own(id.clone(), false, cx))),
            )
        } else {
            let add = look::main_button("add", self.words.get("add-to-shelf"), cx);
            row().child(
                add.on_click(cx.listener(move |desk, _, window, cx| desk.add(&id, window, cx))),
            )
        };
        column()
            .gap_4()
            .p_4()
            .child(self.close_side(cx))
            .child(look::paint_line(&self.words, paint, None))
            .child(self.colour_of(paint))
            .child(change)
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
