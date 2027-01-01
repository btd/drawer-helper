//! What the user does with one step: another recipe, another colour, or an own mix.

use gpui_kit::{Context, Focusable as _, Window};
use paint_core::project::{Owner, StepAt};

use crate::{
    Desk, look,
    state::{
        Choosing, Mixing, Part, Place, StepColour, StepProblem, StepView, Unfit, buy_change,
        closer_paints, colour_at, colour_change, colour_of, effect_colour_change, is_in_use,
        parts_of, recipe_change, recipes_of, waits_for_paint,
    },
    work::{PaintId, ProjectChange},
};

pub(crate) const POINT: &str = "step-point";
pub(crate) const MIX_OWN: &str = "mix-own";
pub(crate) const ADD_TO_MIX: &str = "add-to-mix";

pub(crate) fn plus_id(paint: &PaintId) -> String {
    format!("plus-{}-{}", paint.vendor, paint.code)
}

impl Desk {
    pub fn open_step(&mut self, at: StepAt, window: &mut Window, cx: &mut Context<Self>) {
        self.finish_note(window, cx);
        self.state.open_step(at);
        self.step_page.set_offset(Default::default());
        self.shown_changed(window, cx);
    }

    /// The step, unless its last change is still being saved.
    fn free_step(&mut self) -> Option<&mut StepView> {
        self.state.step.as_mut().filter(|s| s.saving.is_none())
    }

    /// Uses one of the ready recipes, by its place in the list.
    pub fn use_recipe(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(step) = self.state.plan_step() else {
            return;
        };
        let recipes = recipes_of(&step.result);
        let Some(ready) = recipes.get(index) else {
            return;
        };
        if !ready.is_recommended || waits_for_paint(step) {
            let parts = parts_of(ready.recipe);
            self.save_recipe(&parts, cx);
        }
    }

    /// Waits for one of the paints to buy, by its place in the list.
    pub fn wait_for_closer(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some((step, stored)) = self.state.plan_step().zip(self.stored()) else {
            return;
        };
        if waits_for_paint(step) && step.result.taken() == Some(index) {
            return;
        }
        let Some(closer) = closer_paints(step).and_then(|all| all.get(index)).cloned() else {
            return;
        };
        let Some(own) = self.free_step() else { return };
        own.problem = None;
        if let Some(change) = buy_change(&stored, &own.at, &closer) {
            self.save_step(change, cx);
        }
    }

    fn save_recipe(&mut self, parts: &[Part], cx: &mut Context<Self>) {
        let Some(stored) = self.stored() else { return };
        let Some(step) = self.free_step() else { return };
        step.problem = None;
        let change = recipe_change(&stored, &step.at, parts);
        self.save_step(change, cx);
    }

    fn save_step(&mut self, change: ProjectChange, cx: &mut Context<Self>) {
        let number = self.change_project(change, cx);
        if let Some(step) = &mut self.state.step {
            step.saving = number;
        }
    }

    // Another colour

    /// Starts to point at a colour, in the picture that belongs to the area.
    pub(crate) fn point_for_step(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = self.state.open.as_ref();
        let picture = open.and_then(|o| o.picture().or(o.pictures().first()));
        let id = self.colour_picture(picture.map(|p| p.id.as_str()));
        let id = id.unwrap_or_default();
        self.choose_step_colour(Some(Choosing::Point(id)), window, cx);
    }

    pub fn choose_step_colour(
        &mut self,
        choosing: Option<Choosing>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(step) = self.free_step() else { return };
        step.problem = None;
        step.choosing.clone_from(&choosing);
        match choosing {
            Some(Choosing::Paint | Choosing::Mix) => self.ask_paint(window, cx),
            Some(Choosing::Point(_)) => {
                self.view.reset();
                self.focus_pointing(window, cx);
            }
            None => look::focus_of(&POINT.into(), cx).focus(window, cx),
        }
        self.step_page.set_offset(Default::default());
        self.ask_pictures();
        cx.notify();
    }

    pub(crate) fn ask_paint(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.all_kinds = false;
        self.naming
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.naming.focus_handle(cx).focus(window, cx);
        look::follow_focus();
    }

    fn save_colour(&mut self, colour: StepColour, cx: &mut Context<Self>) {
        let Some(stored) = self.stored() else { return };
        let Some(step) = self.free_step() else { return };
        step.problem = None;
        let change = match (&step.at.of, colour) {
            (Owner::Effect(effect), colour) => {
                Some(effect_colour_change(&stored, *effect, &step.at, colour))
            }
            (Owner::Area(_), StepColour::Given(colour)) => colour_change(&stored, &step.at, colour),
            (Owner::Area(_), StepColour::Paint(_)) => None,
        };
        if let Some(change) = change {
            self.save_step(change, cx);
        }
    }

    /// The colour at this place of the shown picture.
    pub(crate) fn point_step_at(&mut self, at: [f64; 2], cx: &mut Context<Self>) {
        if let Some(colour) = self.outline_picture().map(|p| colour_at(p, at)) {
            self.save_colour(StepColour::Given(colour), cx);
        }
    }

    pub(crate) fn take_step_paint(&mut self, paint: &PaintId, cx: &mut Context<Self>) {
        if self.state.is_step_of_effect() {
            return self.save_colour(StepColour::Paint(paint.to_ref()), cx);
        }
        let Some(colour) = self.state.paint(paint).map(colour_of) else {
            return;
        };
        match colour {
            Ok(colour) => self.save_colour(StepColour::Given(colour), cx),
            Err(problem) => self.step_problem(Some(problem), cx),
        }
    }

    pub(crate) fn step_problem(&mut self, problem: Option<StepProblem>, cx: &mut Context<Self>) {
        if let Some(step) = &mut self.state.step {
            step.problem = problem;
            cx.notify();
        }
    }

    // An own mix

    pub fn start_mixing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(result) = self.state.plan_step().map(|s| Mixing::from(&s.result)) else {
            return;
        };
        let Some(step) = self.free_step() else { return };
        let is_choosing = result.is_choosing;
        step.mixing = Some(result);
        self.show_mix(is_choosing, window, cx);
    }

    pub(crate) fn show_mix(
        &mut self,
        is_choosing: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.mix_page.set_offset(Default::default());
        self.mix_panel.set_offset(Default::default());
        self.go(Place::Mixing, window, cx);
        if is_choosing {
            self.ask_paint(window, cx);
        }
    }

    pub(crate) fn choose_mix_paint(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(mixing) = self.state.mixing_mut() {
            mixing.choose_paint();
            if mixing.is_choosing {
                self.ask_paint(window, cx);
            }
            cx.notify();
        }
    }

    pub(crate) fn keep_mix(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(mixing) = self.state.mixing_mut() {
            mixing.is_choosing = false;
            mixing.problem = None;
            look::focus_of(&ADD_TO_MIX.into(), cx).focus(window, cx);
            look::follow_focus();
            cx.notify();
        }
    }

    /// One more drop of a paint, which may be a new one.
    pub fn more_of(&mut self, paint: &PaintId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Ok(paints)) = self.state.shelf.paints.clone() else {
            return;
        };
        let Some(known) = paint.find(&paints) else {
            return;
        };
        let Some(mixing) = self.state.mixing_mut() else {
            return;
        };
        let was_choosing = mixing.is_choosing;
        mixing.more(known, &paints);
        if was_choosing && !mixing.is_choosing {
            look::focus_of(&plus_id(paint).into(), cx).focus(window, cx);
            look::follow_focus();
        }
        self.ask_pictures();
        cx.notify();
    }

    pub fn less_of(&mut self, paint: &PaintId, window: &mut Window, cx: &mut Context<Self>) {
        let is_fit = self.state.paint(paint).and_then(Unfit::of).is_none();
        let Some(mixing) = self.state.mixing_mut() else {
            return;
        };
        let was_choosing = mixing.is_choosing;
        mixing.less(paint, is_fit);
        let is_there = mixing.parts.iter().any(|p| p.paint == *paint);
        let is_choosing = mixing.is_choosing;
        if is_choosing && !was_choosing {
            self.ask_paint(window, cx);
        } else if !is_there {
            look::focus_of(&ADD_TO_MIX.into(), cx).focus(window, cx);
            look::follow_focus();
        }
        self.ask_pictures();
        cx.notify();
    }

    pub(crate) fn start_mix_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(mixing) = self.state.mixing_mut() {
            mixing.start_again();
            if mixing.is_choosing {
                self.ask_paint(window, cx);
            }
            self.ask_pictures();
            cx.notify();
        }
    }

    pub fn use_mix(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.place == Place::Outline {
            return self.take_area_mix(window, cx);
        }
        if self.state.place == Place::Effect {
            return self.take_effect_mix(window, cx);
        }
        if self.state.is_free_mix() {
            return;
        }
        let Some(parts) = self.state.mixing().map(|m| m.parts.clone()) else {
            return;
        };
        if self.state.plan_step().is_some_and(|s| is_in_use(s, &parts)) {
            self.leave_mixing(window, cx);
        } else {
            self.save_recipe(&parts, cx);
        }
    }

    fn leave_mixing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let place = if self.state.is_free_mix() {
            Place::Colour
        } else {
            Place::Step
        };
        self.go(place, window, cx);
        look::focus_of(&MIX_OWN.into(), cx).focus(window, cx);
        look::follow_focus();
    }

    /// Escape: closes a choice, or leads back.
    pub(crate) fn leave_step(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let step = self.state.step.as_ref();
        if self.state.place == Place::Mixing {
            let is_open = self.state.mixing().is_some_and(|m| m.is_choosing);
            if is_open && self.state.mixing().is_some_and(|m| !m.parts.is_empty()) {
                self.keep_mix(window, cx);
            } else {
                self.leave_mixing(window, cx);
            }
        } else if step.is_some_and(|s| s.choosing.is_some()) {
            self.choose_step_colour(None, window, cx);
        } else {
            self.go(Place::Project, window, cx);
        }
    }
}
