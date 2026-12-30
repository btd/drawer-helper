//! The steps that today's shelf would change, before and after.

use gpui_kit::{Context, Div, div, prelude::*, px};
use paint_core::{
    advice::Wanted, catalogue::ResolvedPaint, colour::Lab, plan::PlanStep, replan::StepChange,
};

use super::{column, row, warning};
use crate::{
    Desk,
    buying::{KEEP, TAKE},
    icons::IconName,
    look,
    state::{Open, waits_for_paint},
};

impl Desk {
    pub(super) fn offers(&self, open: &Open, cx: &mut Context<Self>) -> Option<Div> {
        let words = &self.words;
        let offers = open.offers();
        if offers.is_empty() {
            return None;
        }
        let about = look::text(words.count("shelf-changed", offers.len()));
        let steps = offers.iter().map(|change| self.offer(change));
        let answers = row().flex_wrap().gap_2().min_h(px(look::CONTROL));
        let answers = if open.is_compared() {
            let take = look::main_button(TAKE, IconName::RefreshCw, words.get("take-offers"), cx)
                .on_click(cx.listener(|desk, _, _, cx| desk.answer_offers(false, cx)));
            let keep = look::button(KEEP, words.get("keep-offers"), cx)
                .on_click(cx.listener(|desk, _, _, cx| desk.answer_offers(true, cx)));
            answers.child(take).child(keep)
        } else {
            answers.child(look::dim(words.get("comparing")))
        };
        let all = column().gap_4().child(about).children(steps);
        Some(warning(all.child(answers)))
    }

    fn offer(&self, change: &StepChange) -> Div {
        let at = &change.at;
        let args = [
            ("area", at.area.as_str().into()),
            ("step", self.words.step(at.step).into()),
        ];
        let both = div().flex().gap_4();
        column()
            .gap_2()
            .child(look::text(self.words.with("area-step", args)))
            .child(
                both.child(self.side("before", change.before.as_ref(), "step-new"))
                    .child(self.side("after", change.after.as_ref(), "step-left-out")),
            )
    }

    fn side(&self, title: &str, step: Option<&PlanStep>, none: &str) -> Div {
        let words = &self.words;
        let side = column().flex_1().gap_2().child(look::dim(words.get(title)));
        let optional = step.filter(|s| s.optional);
        let optional = optional.map(|_| row().child(look::mark(words.get("optional"))));
        let side = side.children(optional);
        let Some(step) = step else {
            return side.child(look::text(words.get(none)));
        };
        let result = &step.result;
        let sample = |colour: Option<Lab>| look::sample(words, colour, look::SAMPLE_SMALL);
        if let Wanted::Paint(paint) = &result.target.wanted {
            let paint = self.short(paint, None);
            return side.child(sample(step.planned_colour)).child(paint);
        }
        let helpful = result.suggested.as_ref().filter(|_| waits_for_paint(step));
        let recipe = result.recommended.as_ref();
        let colour = match (recipe, helpful) {
            (Some(recipe), _) => Some(recipe.predicted),
            (None, Some(helpful)) => helpful.paint.lab(),
            (None, None) => None,
        };
        let none =
            (recipe.is_none() && helpful.is_none()).then(|| look::text(words.get("no-recipe")));
        let mixed = recipe.iter().flat_map(|r| &r.ingredients);
        let mixed = mixed.map(|i| self.short(&i.paint, Some(i.drops)));
        let to_buy = helpful.map(|helpful| {
            let key = if recipe.is_some() {
                "paint-helps"
            } else {
                "to-buy"
            };
            let title = look::text(words.get(key));
            column()
                .child(title)
                .child(self.short(&helpful.paint, None))
        });
        side.child(sample(colour))
            .children(none)
            .children(mixed)
            .children(to_buy)
    }

    /// A paint in two short lines, for places with little width.
    fn short(&self, paint: &ResolvedPaint, drops: Option<u8>) -> Div {
        let drops = drops.map(|drops| look::text(drops.to_string()).flex_none());
        let name = look::text(paint.name.clone());
        let name = row().items_start().gap_2().children(drops).child(name);
        let about = format!("{} · {}", paint.code, self.words.origin(paint));
        column().child(name).child(look::dim(about))
    }
}
