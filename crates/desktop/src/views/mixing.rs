//! A mix is put together drop by drop, with its colour beside the wanted one.

use gpui_kit::{Context, Div, Window, div, prelude::*, px};
use paint_core::{
    colour::Lab,
    mix::{Mix, OneMore},
    solver::{MAX_DROPS, MAX_PAINTS},
};

use super::{column, row, told, warning};
use crate::{
    Desk,
    choosing::{ADD_TO_MIX, plus_id},
    icons::IconName,
    look::{self, grey},
    state::{Limit, MixProblem, Mixing, Part, Unfit},
    words::Told,
    work::PaintId,
};

const WIDE: f32 = 1100.0;
const PANEL: f32 = 420.0;
/// Plus and minus are pressed often, also with paint on the hands.
const DROP: f32 = 44.0;
/// A name has at least this space before the buttons go below it.
const NAME: f32 = 200.0;

impl Desk {
    pub(crate) fn mixing_page(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let Some(mixing) = self.state.mixing() else {
            return div();
        };
        let is_free = self.state.is_free_mix();
        let wanted = if is_free {
            let any = self.state.any.as_ref();
            any.and_then(|a| a.result()?.target.lab())
        } else {
            let step = self.state.plan_step();
            step.and_then(|s| s.result.target.lab())
        };
        let paints = match &self.state.shelf.paints {
            Some(Ok(paints)) => paints.as_slice(),
            _ => &[],
        };
        let step = self.state.step.as_ref().filter(|_| !is_free);
        let is_saving = step.is_some_and(|s| s.saving.is_some());
        let mix = mixing.result(paints, wanted);
        let is_wide = f32::from(window.viewport_size().width) >= WIDE;
        let result = self.mix_result(mixing, mix.as_ref(), wanted, is_saving, is_wide, cx);
        let parts = if is_saving {
            column()
        } else {
            self.mix_parts(mixing, mix.as_ref(), window, cx)
        };
        let parts = look::scroller("mix", &self.mix_page, parts).flex_1();
        let page = div().flex_1().min_h_0().flex();
        if is_wide {
            let result = look::scroller("mix-result", &self.mix_panel, result)
                .flex_none()
                .w(px(PANEL))
                .h_full()
                .bg(grey(look::PANEL))
                .border_l_1()
                .border_color(grey(look::LINE));
            return page.child(parts.h_full()).child(result);
        }
        let result = result
            .flex_none()
            .bg(grey(look::PANEL))
            .border_b_1()
            .border_color(grey(look::LINE));
        page.flex_col().child(result).child(parts)
    }

    /// Both colours, how they differ, and what can be done with the mix.
    fn mix_result(
        &self,
        mixing: &Mixing,
        mix: Option<&Mix>,
        wanted: Option<Lab>,
        is_saving: bool,
        is_wide: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let words = &self.words;
        let sample = |colour, key| {
            column()
                .flex_none()
                .gap_1()
                .child(look::sample(words, colour, look::SAMPLE_BIG))
                .child(look::text(words.get(key)))
        };
        let samples = div()
            .flex()
            .flex_none()
            .gap_4()
            .child(sample(mix.map(|m| m.predicted), "your-mix"))
            .children(wanted.map(|wanted| sample(Some(wanted), "wanted")));
        let compared = mix.and_then(|m| m.compared.as_ref());
        let compared = compared.map(|compared| {
            look::text(match &compared.difference {
                None => words.get("almost-wanted"),
                Some(difference) => {
                    let difference = words.difference(difference);
                    let args = [("difference", difference.into())];
                    words.with("compared-with-wanted", args)
                }
            })
        });
        let saving = is_saving.then(|| look::text(words.get("working-out")));
        let can_use = !is_saving && !self.state.is_free_mix();
        let own = mix.filter(|_| can_use).map(|_| {
            look::main_button("use-mix", IconName::Check, words.get("use-mix"), cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.use_mix(window, cx)))
        });
        let again = (mixing.is_changed() && !is_saving).then(|| {
            look::icon_button(
                "start-again",
                IconName::RotateCcw,
                words.get("start-again"),
                cx,
            )
            .on_click(cx.listener(|desk, _, window, cx| desk.start_mix_again(window, cx)))
        });
        let buttons = row().flex_wrap().gap_2().children(own).children(again);
        let about = column()
            .gap_3()
            .children(compared)
            .children(saving)
            .child(buttons);
        let part = div().flex().gap_4().p_4().min_w_0();
        if is_wide {
            part.flex_col().child(samples).child(about)
        } else {
            part.flex_wrap()
                .child(samples)
                .child(about.flex_1().min_w(px(NAME)))
        }
    }

    fn mix_told(&self, problem: &MixProblem) -> Div {
        let words = &self.words;
        let text: Told = match problem {
            MixProblem::Limit(Limit::Drops) => words
                .with("limit-drops", [("most", MAX_DROPS.into())])
                .into(),
            MixProblem::Limit(Limit::Paints) => words
                .with("limit-paints", [("most", MAX_PAINTS.into())])
                .into(),
            MixProblem::Limit(Limit::LastDrop) => words.get("limit-last").into(),
            MixProblem::Unfit(unfit) => self.unfit(unfit).into(),
            MixProblem::Data(error) => words.data_error(error),
        };
        warning(told(text))
    }

    fn unfit(&self, unfit: &Unfit) -> String {
        let (key, paint) = match unfit {
            Unfit::NotOwned(paint) => ("unfit-not-owned", paint),
            Unfit::NotMixable(paint) => ("unfit-not-mixable", paint),
            Unfit::NoColour(paint) => ("no-paint-colour", paint),
        };
        self.words.with(key, [("paint", paint.as_str().into())])
    }

    pub(super) fn mix_parts(
        &self,
        mixing: &Mixing,
        mix: Option<&Mix>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let words = &self.words;
        let page = column().gap_5().p_4();
        let unread = match &self.state.shelf.paints {
            Some(Err(error)) => Some(warning(told(words.data_error(error)))),
            _ => None,
        };
        let paints = match &self.state.shelf.paints {
            Some(Ok(paints)) => paints.as_slice(),
            _ => &[],
        };
        let gone = mixing.unfit(paints);
        let gone = gone.iter().map(|unfit| {
            let how = look::text(words.get("take-away-first"));
            warning(column().child(look::text(self.unfit(unfit))).child(how))
        });
        let gone: Vec<_> = gone.collect();
        let rows = mixing.parts.iter().map(|part| self.mix_part(part, cx));
        let rows: Vec<_> = rows.collect();
        let page = page
            .children(unread)
            .children(gone)
            .children(mixing.problem.as_ref().map(|p| self.mix_told(p)))
            .children(rows);
        if mixing.is_choosing {
            let title = look::title(words.get("add-to-mix")).flex_1();
            let cancel = (!mixing.parts.is_empty()).then(|| {
                look::button("cancel", words.get("cancel"), cx)
                    .on_click(cx.listener(|desk, _, window, cx| desk.keep_mix(window, cx)))
            });
            return page
                .children(self.no_paints(cx))
                .child(row().gap_3().child(title).children(cancel))
                .child(self.paint_chooser(window, cx));
        }
        let add = look::icon_button(ADD_TO_MIX, IconName::Plus, words.get("add-to-mix"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.choose_mix_paint(window, cx)));
        let more = mix.map(|m| m.one_more.as_slice()).unwrap_or_default();
        let more = more.iter().map(|more| self.one_more(more, cx));
        let more: Vec<_> = more.collect();
        let more = (!more.is_empty()).then(|| {
            let title = look::text(words.get("one-more"));
            let more = div().flex().flex_wrap().gap_3().children(more);
            column().gap_2().child(title).child(more)
        });
        page.child(row().child(add)).children(more)
    }

    fn mix_part(&self, part: &Part, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let id = &part.paint;
        let paint = self.state.paint(id);
        let name = paint.map_or_else(|| format!("{} {}", id.vendor, id.code), |p| p.label());
        let square = |key: &str, of: &str, control_id: String| {
            let label = words.with(of, [("paint", name.as_str().into())]);
            let face = look::framed()
                .justify_center()
                .text_size(px(look::BIG_TEXT))
                .child(words.get(key));
            look::control(control_id, label, cx)
                .flex_none()
                .size(px(DROP))
                .child(face)
        };
        let (more, less) = (id.clone(), id.clone());
        let plus = square("plus", "more-of", plus_id(id))
            .on_click(cx.listener(move |desk, _, window, cx| desk.more_of(&more, window, cx)));
        let minus = square(
            "minus",
            "less-of",
            format!("minus-{}-{}", id.vendor, id.code),
        )
        .on_click(cx.listener(move |desk, _, window, cx| desk.less_of(&less, window, cx)));
        let drops = column()
            .flex_none()
            .w(px(64.0))
            .items_center()
            .child(look::big(part.drops.to_string()))
            .child(look::dim(words.count("drops", part.drops.into())));
        let about = match paint {
            Some(paint) => look::paint_line(words, paint, None),
            None => column().child(look::title(name.clone())),
        };
        let sample = look::sample(words, paint.and_then(|p| p.lab()), look::SAMPLE_SMALL);
        row()
            .flex_wrap()
            .gap_4()
            .child(sample)
            .child(about.flex_1().min_w(px(NAME)))
            .child(
                row()
                    .flex_none()
                    .gap_2()
                    .child(minus)
                    .child(drops)
                    .child(plus),
            )
    }

    /// The colour with one more drop. Pressing it adds the drop.
    fn one_more(&self, more: &OneMore, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let words = &self.words;
        let id = PaintId::of(&more.paint);
        let label = words.with("more-of", [("paint", more.paint.label().into())]);
        let key = format!("one-more-{}-{}", id.vendor, id.code);
        let about = column()
            .child(look::text(more.paint.name.clone()))
            .child(look::dim(more.paint.code.clone()));
        look::control(key, label, cx)
            .flex()
            .max_w_full()
            .child(
                look::framed()
                    .p_2()
                    .gap_3()
                    .child(look::sample(
                        words,
                        Some(more.predicted),
                        look::SAMPLE_SMALL,
                    ))
                    .child(about),
            )
            .on_click(cx.listener(move |desk, _, window, cx| desk.more_of(&id, window, cx)))
    }
}
