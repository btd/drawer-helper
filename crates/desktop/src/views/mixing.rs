//! A mix is put together drop by drop, with its colour beside the wanted one.

use gpui_kit::{Context, Div, Window, div, prelude::*};
use paint_core::{
    advice::TargetResult,
    colour::Lab,
    mix::{Mix, OneMore},
    solver::{MAX_DROPS, MAX_PAINTS},
};

use super::{buttons, cards, column, group, page, row, warning};
use crate::{
    Desk,
    choosing::{ADD_TO_MIX, plus_id},
    icons::IconName,
    look::{
        colours::{self, card, colour, pair, wide_colour},
        elements::{
            button, large, main_button, name, normal, note, panel, panel_heading, quiet_button,
            scrolled_panel, sign_button, small,
        },
        foundation::*,
        paints::Sample,
    },
    state::{Kin, Limit, MixProblem, Mixing, Part, Swatch, Unfit},
    words::Told,
    work::PaintId,
};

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
        let is_wide = window.viewport_size().width >= WIDE;
        let result = self.mix_result(mixing, mix.as_ref(), wanted, is_saving, is_wide, cx);
        let parts = if is_saving {
            column()
        } else {
            self.mix_parts(mixing, mix.as_ref(), window, cx)
        };
        let parts = column().gap(AROUND).children(self.said(cx)).child(parts);
        let parts = scrolled_panel("mix", &self.mix_page, parts).flex_1();
        if is_wide {
            let result = scrolled_panel("mix-result", &self.mix_panel, result)
                .flex_none()
                .w(SIDE_WIDE)
                .h_full();
            return page().child(parts.h_full()).child(result);
        }
        let result = panel().flex_none().child(result);
        page().flex_col().child(result).child(parts)
    }

    /// Opens the page for refining with this mix.
    pub(super) fn measure_mix(&self, parts: Vec<Part>, cx: &mut Context<Self>) -> Option<Div> {
        let label = self.words.get("measure-mix");
        (parts.len() > 1).then(|| {
            let measure = quiet_button("measure-mix", IconName::Image, label, cx);
            row().child(measure.on_click(cx.listener(move |desk, _, window, cx| {
                desk.start_refining(Some(Swatch::Mix(parts.clone())), window, cx);
            })))
        })
    }

    pub(super) fn part_in_drops(&self, part: &Part) -> String {
        let id = &part.paint;
        let paint = self.state.paint(id);
        let name = paint.map_or_else(|| format!("{} {}", id.vendor, id.code), |p| p.name.clone());
        let args = [("count", part.drops.into()), ("paint", name.into())];
        self.words.with("drops-of", args)
    }

    /// The paints of a mix with their drops, in one line.
    pub(super) fn in_drops(&self, parts: &[Part]) -> String {
        let parts: Vec<_> = parts.iter().map(|p| self.part_in_drops(p)).collect();
        self.words.mixed(&parts)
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
        let colours = self.mix_colours(mix.map(|m| m.predicted), wanted);
        let compared = mix.and_then(|m| m.compared.as_ref());
        let compared = compared.map(|compared| {
            normal(match &compared.difference {
                None => words.get("almost-wanted"),
                Some(difference) => {
                    let difference = words.difference(difference);
                    let args = [("difference", difference.into())];
                    words.with("compared-with-wanted", args)
                }
            })
        });
        let result = if self.state.is_free_mix() {
            self.state.any.as_ref().and_then(|any| any.result())
        } else {
            self.state.plan_step().map(|step| &step.result)
        };
        let is_far = result.is_some_and(TargetResult::is_far);
        let far = is_far.then(|| normal(words.get("nothing-close")));
        let saving = is_saving.then(|| normal(words.get("working-out")));
        let can_use = !is_saving && !self.state.is_free_mix();
        let own = mix.filter(|_| can_use).map(|_| {
            main_button("use-mix", IconName::Check, words.get("use-mix"), cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.use_mix(window, cx)))
        });
        let again = (mixing.is_changed() && !is_saving).then(|| {
            button(
                "start-again",
                IconName::RotateCcw,
                words.get("start-again"),
                cx,
            )
            .on_click(cx.listener(|desk, _, window, cx| desk.start_mix_again(window, cx)))
        });
        let measure = mix.filter(|_| !is_saving && !mixing.is_choosing);
        let measure = measure.and_then(|_| self.measure_mix(mixing.parts.clone(), cx));
        let buttons = buttons().children(own).children(again).children(measure);
        let about = group()
            .children(far)
            .children(compared)
            .children(saving)
            .child(buttons);
        if is_wide {
            return column().child(colours).child(about);
        }
        div()
            .flex()
            .flex_wrap()
            .gap(AROUND)
            .child(colours.flex_1().min_w(NAME))
            .child(about.flex_1().min_w(NAME))
    }

    /// The colour of the mix, and touching it the wanted one. Without one of them, the other alone.
    pub(super) fn mix_colours(&self, mix: Option<Lab>, wanted: Option<Lab>) -> Div {
        let words = &self.words;
        let (mix_name, wanted_name) = (words.get("your-mix"), words.get("wanted"));
        if let (Some(mix), Some(wanted)) = (mix, wanted) {
            let halves = [(mix_name, mix), (wanted_name, wanted)];
            return column().child(pair(words, halves, COLOUR_LARGE, Surface::Panel));
        }
        let name = if wanted.is_some() {
            wanted_name
        } else {
            mix_name
        };
        let only = wide_colour(words, mix.or(wanted), COLOUR_LARGE, Surface::Panel);
        column().gap(TIGHT).child(only).child(small(name))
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
        warning(text, vec![])
    }

    fn unfit(&self, unfit: &Unfit) -> String {
        let (key, paint) = match unfit {
            Unfit::NotOwned(paint) => ("unfit-not-owned", paint),
            Unfit::NotMixable(paint) => ("unfit-not-mixable", paint),
            Unfit::NoColour(paint) => ("no-paint-colour", paint),
            Unfit::OtherSeries(series) => {
                let args = [("series", series.as_str().into())];
                return self.words.with("only-series", args);
            }
            Unfit::NoRange(_) => return self.words.get("needs-range"),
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
        let page = column().gap(AROUND);
        let unread = match &self.state.shelf.paints {
            Some(Err(error)) => Some(warning(words.data_error(error), vec![])),
            _ => None,
        };
        let paints = match &self.state.shelf.paints {
            Some(Ok(paints)) => paints.as_slice(),
            _ => &[],
        };
        let gone = mixing.unfit(paints);
        let gone = gone.iter().map(|unfit| {
            let detail = Some(words.get("take-away-first"));
            let text = self.unfit(unfit);
            warning(Told { text, detail }, vec![])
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
            let cancel = (!mixing.parts.is_empty()).then(|| {
                button("cancel", IconName::X, words.get("cancel"), cx)
                    .on_click(cx.listener(|desk, _, window, cx| desk.keep_mix(window, cx)))
            });
            let only = match mixing.kin(paints) {
                Kin::Of(range) => Some(self.unfit(&Unfit::OtherSeries(range))),
                _ => None,
            };
            return page
                .children(self.no_paints(cx))
                .child(panel_heading(
                    words.get("add-to-mix"),
                    cancel.into_iter().collect(),
                ))
                .children(only.map(note))
                .child(self.paint_chooser(window, cx));
        }
        let add = match mixing.kin(paints) {
            Kin::Nothing(paint) => note(self.unfit(&Unfit::NoRange(paint))).into_any_element(),
            _ => button(ADD_TO_MIX, IconName::Plus, words.get("add-to-mix"), cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.choose_mix_paint(window, cx)))
                .into_any_element(),
        };
        let more = mix.map(|m| m.one_more.as_slice()).unwrap_or_default();
        let more = more.iter().map(|more| self.one_more(more, cx));
        let more: Vec<_> = more.collect();
        let more = (!more.is_empty()).then(|| {
            let title = normal(words.get("one-more"));
            group().child(title).child(cards(more))
        });
        page.child(row().child(add)).children(more)
    }

    fn mix_part(&self, part: &Part, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let id = &part.paint;
        let paint = self.state.paint(id);
        let name_of = paint.map_or_else(|| format!("{} {}", id.vendor, id.code), |p| p.label());
        let square = |key: &str, of: &str, id: String| {
            let label = words.with(of, [("paint", name_of.as_str().into())]);
            sign_button(id, label, words.get(key), cx)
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
            .w(DROPS)
            .items_center()
            .child(large(part.drops.to_string()))
            .child(small(words.count("drops", part.drops.into())));
        let about = match paint {
            Some(paint) => colours::paint(words, paint, None),
            None => column().child(name(name_of.clone())),
        };
        let sample = colour(
            words,
            paint.map_or(None.into(), Sample::of),
            COLOUR_MEDIUM,
            Surface::Panel,
        );
        row()
            .flex_wrap()
            .gap(AROUND)
            .child(sample)
            .child(about.flex_1().min_w(NAME))
            .child(
                row()
                    .flex_none()
                    .gap(GROUP)
                    .child(minus)
                    .child(drops)
                    .child(plus),
            )
    }

    /// The colour with one more drop. Pressing it adds the drop.
    fn one_more(&self, more: &OneMore, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let id = PaintId::of(&more.paint);
        let label = words.with("more-of", [("paint", more.paint.label().into())]);
        let key = format!("one-more-{}-{}", id.vendor, id.code);
        let about = column()
            .child(normal(more.paint.name.clone()))
            .child(small(more.paint.code.clone()));
        let shown = Some(more.predicted);
        let content = row()
            .gap(INSIDE)
            .child(colour(words, shown, COLOUR_MEDIUM, Surface::Control))
            .child(about);
        let card = card(key, label, false, content, cx)
            .flex_1()
            .on_click(cx.listener(move |desk, _, window, cx| desk.more_of(&id, window, cx)));
        div().flex().child(card)
    }
}
