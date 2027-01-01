//! One step: its ready recipes, and the ways to another colour or an own mix.

use gpui_kit::{AnyElement, Context, Div, Window, div, prelude::*};
use paint_core::{
    advice::{Recipe, TargetResult, Wanted},
    colour::{Lab, delta_e, difference},
    plan::PlanStep,
    solver::Verdict,
};

use super::{beside, buttons, column, group, one_panel, outline::Hand, row, warning};
use crate::{
    Desk,
    choosing::{MIX_OWN, POINT},
    icons::IconName,
    look::{
        colours::{self, card, colour, pair},
        elements::{button, heading, mark, normal, note, scrolled_panel},
        foundation::*,
    },
    state::{Choosing, SAME_COLOUR, StepProblem, StepView, ready_recipes, waits_for_paint},
    work::ListFor,
};

impl Desk {
    /// The name of the opened step. A single step is called like its area.
    pub(super) fn step_name(&self) -> String {
        let Some(own) = &self.state.step else {
            return String::new();
        };
        if self.is_only_step() {
            self.words.owner(&own.at.of)
        } else {
            self.words.step(own.at.step)
        }
    }

    pub(super) fn area_of_step(&self) -> String {
        let step = self.state.step.as_ref();
        step.map(|s| self.words.owner(&s.at.of)).unwrap_or_default()
    }

    pub(super) fn is_only_step(&self) -> bool {
        let loaded = self.state.open.as_ref().and_then(|o| o.loaded.as_ref());
        let of = self.state.step.as_ref().map(|s| &s.at.of);
        loaded
            .zip(of)
            .is_some_and(|(l, of)| l.view.plan.steps_of(of).len() == 1)
    }

    pub(crate) fn step_page(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some((own, step)) = self.state.step.as_ref().zip(self.state.plan_step()) else {
            return div().into_any_element();
        };
        match &own.choosing {
            Some(Choosing::Point(_)) => {
                let picture = group()
                    .child(self.canvas(Hand::Point, window, cx))
                    .child(self.canvas_pictures(cx));
                let panel = self.step_colour(own, true, window, cx);
                let panel = scrolled_panel("step", &self.step_page, panel);
                beside(picture, panel, window).into_any_element()
            }
            Some(Choosing::Paint | Choosing::Mix) => {
                let content = self.step_colour(own, false, window, cx);
                one_panel("step", &self.step_page, content).into_any_element()
            }
            None => {
                let content = self.step_recipes(own, step, window, cx);
                one_panel("step", &self.step_page, content).into_any_element()
            }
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
        Some(warning(text, vec![]))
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
        let panel = column().gap(AROUND).child(heading(words.get(title)));
        if own.saving.is_some() {
            return panel.child(normal(words.get("working-out")));
        }
        let cancel = button("cancel", IconName::X, words.get("cancel"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.choose_step_colour(None, window, cx)));
        panel
            .children(how.map(|how| normal(words.get(how))))
            .children(self.step_told(own))
            .child(row().child(cancel))
            .when(!is_point, |d| d.child(self.paint_chooser(window, cx)))
    }

    fn step_recipes(
        &self,
        own: &StepView,
        step: &PlanStep,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let words = &self.words;
        let open = self.state.open.as_ref();
        let last = self.taken(cx);
        let last = last.or_else(|| open.and_then(|open| self.last_change(open, cx)));
        let of = open.map_or(ListFor::All, |o| ListFor::Project(o.folder.clone()));
        let is_wide = window.viewport_size().width >= MIDDLE;
        let page = column().gap(AROUND).children(last);
        if own.saving.is_some() {
            return page.child(normal(words.get("working-out")));
        }
        let page = page
            .children(self.step_told(own))
            .children(self.no_paints(cx));
        let another = self.another_colour(cx);
        if let Wanted::Paint(paint) = &step.result.target.wanted {
            let sample = colour(words, step.planned_colour, COLOUR_LARGE, Surface::Panel);
            let line = colours::paint(words, paint, None);
            let as_it_is = note(words.get("use-as-it-is"));
            let about = group().flex_1().child(line).child(as_it_is);
            let both = div().flex().gap(AROUND).child(sample).child(about);
            let without = (!paint.owned).then(|| self.cannot_get_it(paint, &of, is_wide, cx));
            return page.child(both).children(without).child(another);
        }
        let used = step.result.recommended.as_ref();
        let not_reached = used.and_then(|recipe| self.not_reached(step, recipe));
        let (wanted, reason) = not_reached.unzip();
        let wanted = wanted.or(step.result.target.lab());
        let cards = ready_recipes(step).into_iter().enumerate();
        let cards = cards.map(|(index, (recipe, is_used))| {
            let key = if is_used { "recipe-used" } else { "recipe-use" };
            self.recipe_card(index, recipe, wanted, (key, is_used), cx)
                .on_click(cx.listener(move |desk, _, _, cx| desk.use_recipe(index, cx)))
        });
        let ready = self.ready(cards.collect());
        let none =
            (used.is_none() && !waits_for_paint(step)).then(|| normal(words.get("no-recipe")));
        let mix = button(MIX_OWN, IconName::Droplets, words.get("mix-own"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.start_mixing(window, cx)));
        let missing: Vec<_> = if waits_for_paint(step) {
            let suggested = step.result.suggested.iter();
            let suggested = suggested.map(|s| self.cannot_get_it(&s.paint, &of, is_wide, cx));
            suggested.collect()
        } else {
            let used = used.iter().flat_map(|r| &r.ingredients).map(|i| &i.paint);
            let missing = used.filter(|p| !p.owned).map(|p| {
                let sample = colour(words, p.lab(), COLOUR_MEDIUM, Surface::Panel);
                let line = colours::paint(words, p, None).flex_1();
                let both = div().flex().gap(AROUND).child(sample).child(line);
                group()
                    .child(both)
                    .child(self.cannot_get_it(p, &of, is_wide, cx))
            });
            missing.collect()
        };
        page.children(reason.map(normal))
            .children(none)
            .children(self.helpful(step))
            .children(missing)
            .children(ready)
            .child(another)
            .child(row().child(mix))
    }

    /// Recipes below each other, all as high as the highest. `None` without one.
    pub(super) fn ready(&self, cards: Vec<impl IntoElement>) -> Option<Div> {
        let rows = u16::try_from(cards.len()).ok().filter(|rows| *rows > 0)?;
        let cards = div()
            .grid()
            .grid_cols(1)
            .grid_rows(rows)
            .gap(AROUND)
            .children(cards);
        let title = normal(self.words.get("recipes-ready"));
        Some(column().gap(AROUND).child(title).child(cards))
    }

    /// A recipe with its colour beside the wanted one, which can be pressed. The key is of the name of the button.
    pub(super) fn recipe_card(
        &self,
        index: usize,
        recipe: &Recipe,
        wanted: Option<Lab>,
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
        let used = is_used.then(|| row().child(mark(words.get("in-use"))));
        let shown = self.compared(recipe.predicted, wanted, Surface::Control);
        let about = group().flex_1().children(used).child(self.mixed(recipe));
        let content = div().flex().items_start().gap(AROUND);
        let content = content.child(shown).child(about);
        card(format!("recipe-{index}"), label, is_used, content, cx)
    }

    /// The colour of a mix, and touching it the wanted one if there is one.
    pub(super) fn compared(&self, mix: Lab, wanted: Option<Lab>, on: Surface) -> Div {
        let words = &self.words;
        let Some(wanted) = wanted.filter(|w| delta_e(mix, *w) >= SAME_COLOUR) else {
            return colour(words, Some(mix), COLOUR_LARGE, on);
        };
        let halves = [(words.get("predicted"), mix), (words.get("wanted"), wanted)];
        let both = pair(words, halves, COLOUR_LARGE, on);
        div().flex_none().w(COLOUR_LARGE).child(both)
    }

    fn another_colour(&self, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let point = button(
            POINT,
            IconName::Pipette,
            words.get("colour-from-picture"),
            cx,
        )
        .on_click(cx.listener(|desk, _, window, cx| desk.point_for_step(window, cx)));
        let paint = button(
            "step-paint",
            IconName::Palette,
            words.get("colour-from-paint"),
            cx,
        )
        .on_click(cx.listener(|desk, _, window, cx| {
            desk.choose_step_colour(Some(Choosing::Paint), window, cx);
        }));
        group()
            .child(normal(words.get("another-colour")))
            .child(buttons().child(point).child(paint))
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
            ("paint-helps", COLOUR_MEDIUM)
        } else {
            ("to-buy", COLOUR_LARGE)
        };
        let sample = colour(words, paint.lab(), side, Surface::Panel);
        let line = colours::paint(words, paint, None).flex_1();
        let both = div().flex().gap(AROUND).child(sample).child(line);
        let title = normal(words.get(key));
        Some(group().child(title).child(both))
    }
}
