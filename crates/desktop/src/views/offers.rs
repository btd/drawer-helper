//! The steps that today's shelf would change, before and after.

use gpui_kit::{Context, Div, div, prelude::*};
use paint_core::{advice::Wanted, catalogue::ResolvedPaint, plan::PlanStep, replan::StepChange};

use super::{buttons, column, group, planned, row};
use crate::{
    Desk,
    buying::{KEEP, TAKE},
    icons::IconName,
    look::{
        colours::colour,
        elements::{button, line, main_button, mark, normal, note, small},
        foundation::*,
        paints::Sample,
    },
    state::{Open, waits_for_paint},
};

impl Desk {
    pub(super) fn offers(&self, open: &Open, cx: &mut Context<Self>) -> Option<Div> {
        let words = &self.words;
        let offers = open.offers();
        if offers.is_empty() {
            return None;
        }
        let about = normal(words.count("shelf-changed", offers.len()));
        let steps = offers.iter().map(|change| self.offer(change));
        let answers = buttons().min_h(PRESS);
        let answers = if open.is_compared() {
            let take = main_button(TAKE, IconName::RefreshCw, words.get("take-offers"), cx)
                .on_click(cx.listener(|desk, _, _, cx| desk.answer_offers(false, cx)));
            let keep = button(KEEP, IconName::X, words.get("keep-offers"), cx)
                .on_click(cx.listener(|desk, _, _, cx| desk.answer_offers(true, cx)));
            answers.child(take).child(keep)
        } else {
            answers.child(note(words.get("comparing")))
        };
        let all = column().gap(AROUND).child(about).children(steps);
        Some(all.child(answers).child(line()))
    }

    fn offer(&self, change: &StepChange) -> Div {
        let at = &change.at;
        let args = [
            ("area", self.words.owner(&at.of).into()),
            ("step", self.words.step(at.step).into()),
        ];
        let both = div().flex().gap(AROUND);
        group()
            .child(normal(self.words.with("area-step", args)))
            .child(
                both.child(self.side("before", change.before.as_ref(), "step-new"))
                    .child(self.side("after", change.after.as_ref(), "step-left-out")),
            )
    }

    fn side(&self, title: &str, step: Option<&PlanStep>, none: &str) -> Div {
        let words = &self.words;
        let side = column().flex_1().gap(GROUP).child(note(words.get(title)));
        let optional = step.filter(|s| s.optional);
        let optional = optional.map(|_| row().child(mark(words.get("optional"))));
        let side = side.children(optional);
        let Some(step) = step else {
            return side.child(normal(words.get(none)));
        };
        let result = &step.result;
        let sample = |shown: Sample| colour(words, shown, COLOUR_MEDIUM, Surface::Panel);
        if let Wanted::Paint(paint) = &result.target.wanted {
            let shown = sample(planned(step, paint));
            return side.child(shown).child(self.short(paint, None));
        }
        let helpful = result.suggested.as_ref().filter(|_| waits_for_paint(step));
        let recipe = result.recommended.as_ref();
        let shown = match (recipe, helpful) {
            (Some(recipe), _) => Sample::from(recipe.predicted),
            (None, Some(helpful)) => Sample::of(&helpful.paint),
            (None, None) => None.into(),
        };
        let none = (recipe.is_none() && helpful.is_none()).then(|| normal(words.get("no-recipe")));
        let mixed = recipe.iter().flat_map(|r| &r.ingredients);
        let mixed = mixed.map(|i| self.short(&i.paint, Some(i.drops)));
        let to_buy = helpful.map(|helpful| {
            let key = if recipe.is_some() {
                "on-list"
            } else {
                "to-buy"
            };
            let parts = result.suggested_mix.iter().flat_map(|r| &r.ingredients);
            let mut lines: Vec<_> = parts.map(|i| self.short(&i.paint, Some(i.drops))).collect();
            if lines.is_empty() {
                lines.push(self.short(&helpful.paint, None));
            }
            column().child(normal(words.get(key))).children(lines)
        });
        let measured = recipe.and_then(|recipe| self.measured_mark(recipe));
        side.child(sample(shown))
            .children(none)
            .children(measured)
            .children(mixed)
            .children(to_buy)
    }

    /// A paint in two short lines, for places with little width.
    fn short(&self, paint: &ResolvedPaint, drops: Option<u8>) -> Div {
        let drops = drops.map(|drops| normal(drops.to_string()).flex_none());
        let name = normal(paint.name.clone());
        let name = row().items_start().gap(GROUP).children(drops).child(name);
        let about = format!("{} · {}", paint.code, self.words.origin(paint));
        column().child(name).child(small(about))
    }
}
