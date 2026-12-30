//! One step: its ready recipes, and the ways to another colour or an own mix.

use gpui_kit::{AnyElement, Context, Div, SharedString, Window, div, prelude::*, px};
use paint_core::{
    advice::{Recipe, TargetResult, Wanted},
    colour::{Lab, difference},
    plan::PlanStep,
    solver::Verdict,
};

use super::{beside, column, row, told, warning};
use crate::{
    Desk,
    choosing::{MIX_OWN, POINT},
    icons::IconName,
    look,
    state::{Choosing, StepProblem, StepView, ready_recipes, waits_for_paint},
};

const CARD: f32 = 420.0;

impl Desk {
    /// The name of the opened step. A single step is called like its area.
    pub(super) fn step_name(&self) -> String {
        let Some(own) = &self.state.step else {
            return String::new();
        };
        if self.is_only_step() {
            own.at.area.clone()
        } else {
            self.words.step(own.at.step)
        }
    }

    pub(super) fn area_of_step(&self) -> String {
        let step = self.state.step.as_ref();
        step.map(|s| s.at.area.clone()).unwrap_or_default()
    }

    pub(super) fn is_only_step(&self) -> bool {
        let loaded = self.state.open.as_ref().and_then(|o| o.loaded.as_ref());
        let areas = loaded.map(|l| l.view.plan.areas.as_slice());
        let area = self.state.step.as_ref().map(|s| s.at.area.as_str());
        let mut areas = areas.unwrap_or_default().iter();
        areas.any(|a| Some(a.name.as_str()) == area && a.steps.len() == 1)
    }

    pub(crate) fn step_page(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some((own, step)) = self.state.step.as_ref().zip(self.state.plan_step()) else {
            return div().into_any_element();
        };
        let page = |content: Div| look::scroller("step", &self.step_page, content);
        match &own.choosing {
            Some(Choosing::Point(_)) => {
                let picture = column()
                    .gap_3()
                    .p_4()
                    .child(self.canvas(None, window, cx))
                    .child(self.canvas_pictures(cx));
                let panel = page(self.step_colour(own, true, window, cx));
                beside(picture, panel, window).into_any_element()
            }
            Some(Choosing::Paint) => page(self.step_colour(own, false, window, cx))
                .flex_1()
                .into_any_element(),
            None => page(self.step_recipes(own, step, cx))
                .flex_1()
                .into_any_element(),
        }
    }

    fn step_told(&self, own: &StepView) -> Option<Div> {
        let words = &self.words;
        let text = match own.problem.as_ref()? {
            StepProblem::Data(error) => words.data_error(error),
            StepProblem::File(problem) => self.file_told(problem),
            StepProblem::OnlyWholeArea(paint) => {
                let args = [("paint", paint.as_str().into())];
                words.with("only-whole-area", args).into()
            }
            StepProblem::NoColour(paint) => {
                let args = [("paint", paint.as_str().into())];
                words.with("no-paint-colour", args).into()
            }
        };
        Some(warning(told(text)))
    }

    /// The choice of another colour, by a place in a picture or by a paint.
    fn step_colour(
        &self,
        own: &StepView,
        is_point: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let words = &self.words;
        let (title, how) = if is_point {
            let how = self.outline_picture().map(|_| "point-how");
            ("point-title", how)
        } else {
            ("colour-from-paint", None)
        };
        let panel = column().gap_5().p_4().child(look::title(words.get(title)));
        if own.saving.is_some() {
            return panel.child(look::text(words.get("working-out")));
        }
        let cancel = look::button("cancel", words.get("cancel"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.choose_step_colour(None, window, cx)));
        panel
            .children(how.map(|how| look::text(words.get(how))))
            .children(self.step_told(own))
            .child(row().child(cancel))
            .when(!is_point, |d| {
                d.child(self.paint_chooser(window, cx).max_w(px(2.0 * CARD)))
            })
    }

    fn step_recipes(&self, own: &StepView, step: &PlanStep, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let open = self.state.open.as_ref();
        let last = open.and_then(|open| self.last_change(open, cx));
        let page = column().gap_5().p_4().children(last);
        if own.saving.is_some() {
            return page.child(look::text(words.get("working-out")));
        }
        let page = page
            .children(self.step_told(own))
            .children(self.no_paints(cx));
        let colour = self.another_colour(step, cx);
        if let Wanted::Paint(paint) = &step.result.target.wanted {
            let sample = look::sample(words, step.planned_colour, look::SAMPLE_BIG);
            let line = look::paint_line(words, paint, None);
            let as_it_is = look::dim(words.get("use-as-it-is"));
            let about = column().gap_3().flex_1().child(line).child(as_it_is);
            let both = div().flex().gap_4().child(sample).child(about);
            return page.child(both).child(colour);
        }
        let used = step.result.recommended.as_ref();
        let wanted = used.and_then(|recipe| self.not_reached(step, recipe));
        let wanted = wanted.map(|(wanted, reason)| {
            let label = look::dim(words.get("wanted"));
            let sample = look::sample(words, Some(wanted), look::SAMPLE_BIG);
            let text = column().gap_1().flex_1().child(label);
            let text = text.child(look::text(reason));
            div().flex().gap_4().child(sample).child(text)
        });
        let cards = ready_recipes(step).into_iter().enumerate();
        let cards = cards.map(|(index, (recipe, is_used))| {
            let key = if is_used { "recipe-used" } else { "recipe-use" };
            self.recipe_card(index, recipe, (key, is_used), cx)
                .on_click(cx.listener(move |desk, _, _, cx| desk.use_recipe(index, cx)))
        });
        let cards: Vec<_> = cards.collect();
        let ready = (!cards.is_empty()).then(|| {
            let title = look::text(words.get("recipes-ready"));
            let cards = div().flex().flex_wrap().gap_3().children(cards);
            column().gap_2().child(title).child(cards)
        });
        let none =
            (used.is_none() && !waits_for_paint(step)).then(|| look::text(words.get("no-recipe")));
        let mix = look::button(MIX_OWN, words.get("mix-own"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.start_mixing(window, cx)));
        page.children(wanted)
            .children(none)
            .children(self.helpful(step))
            .children(ready)
            .child(colour)
            .child(row().child(mix))
    }

    /// A recipe with its colour, which can be pressed. The key is of the name of the button.
    pub(super) fn recipe_card(
        &self,
        index: usize,
        recipe: &Recipe,
        (key, is_used): (&str, bool),
        cx: &mut Context<Self>,
    ) -> impl StatefulInteractiveElement + IntoElement + use<> {
        let words = &self.words;
        let paints = recipe.ingredients.iter().map(|i| {
            let drops = words.count("drops", i.drops.into());
            format!("{} {drops} {}", i.drops, i.paint.label())
        });
        let paints = words.list(&paints.collect::<Vec<_>>());
        let label = words.with(key, [("paints", paints.into())]);
        let used = is_used.then(|| {
            let bar = look::current_bar();
            row()
                .gap_2()
                .child(bar)
                .child(look::text(words.get("in-use")))
        });
        let sample = look::sample(words, Some(recipe.predicted), look::SAMPLE_BIG);
        let paints = look::paints(words, recipe).flex_1();
        let about = column().flex_1().gap_3().children(used).child(paints);
        look::control(SharedString::from(format!("recipe-{index}")), label, cx)
            .aria_selected(is_used)
            .flex()
            .w(px(CARD))
            .max_w_full()
            .when(is_used, |d| d.bg(look::grey(look::RAISED)))
            .child(
                look::framed()
                    .items_start()
                    .gap_4()
                    .p_3()
                    .child(sample)
                    .child(about),
            )
    }

    /// The colour of a done step stays, because it is on the miniature.
    fn another_colour(&self, step: &PlanStep, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        if step.done {
            return column().child(look::text(words.get("step-is-done")));
        }
        let point = look::icon_button(
            POINT,
            IconName::Pipette,
            words.get("colour-from-picture"),
            cx,
        )
        .on_click(cx.listener(|desk, _, window, cx| desk.point_for_step(window, cx)));
        let paint = look::icon_button(
            "step-paint",
            IconName::Palette,
            words.get("colour-from-paint"),
            cx,
        )
        .on_click(cx.listener(|desk, _, window, cx| {
            desk.choose_step_colour(Some(Choosing::Paint), window, cx);
        }));
        column()
            .gap_2()
            .child(look::text(words.get("another-colour")))
            .child(row().flex_wrap().gap_2().child(point).child(paint))
    }

    /// The wanted colour and what differs, if a recipe stays visibly away from it.
    pub(super) fn not_reached(&self, step: &PlanStep, recipe: &Recipe) -> Option<(Lab, String)> {
        let words = &self.words;
        let is_far = step.result.verdict == Some(Verdict::OutOfReach);
        let wanted = step.original_colour.filter(|_| step.less_vivid || is_far)?;
        let reason = if step.less_vivid {
            words.get("less-vivid")
        } else {
            let difference = words.difference(&difference(wanted, recipe.predicted));
            words.with("out-of-reach", [("difference", difference.into())])
        };
        Some((wanted, reason))
    }

    /// A paint that is not owned, if only it brings the wanted colour.
    pub(super) fn helpful(&self, step: &PlanStep) -> Option<Div> {
        if !waits_for_paint(step) {
            return None;
        }
        self.helpful_paint(&step.result)
    }

    pub(super) fn helpful_paint(&self, result: &TargetResult) -> Option<Div> {
        let words = &self.words;
        let paint = &result.suggested.as_ref()?.paint;
        let (key, side) = if result.recommended.is_some() {
            ("paint-helps", look::SAMPLE_SMALL)
        } else {
            ("to-buy", look::SAMPLE_BIG)
        };
        let sample = look::sample(words, paint.lab(), side);
        let line = look::paint_line(words, paint, None).flex_1();
        let both = div().flex().gap_4().child(sample).child(line);
        let title = look::text(words.get(key));
        Some(column().gap_2().pt_2().child(title).child(both))
    }
}
