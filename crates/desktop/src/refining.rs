//! What the user does while refining colours with a photo.

use std::{path::PathBuf, sync::Arc};

use gpui_kit::{Context, Focusable as _, RenderImage, Window, point, px};
use image::RgbImage;
use paint_core::{
    measure::Measurement, message::PictureProblem, project::OwnIngredient, swatches::Photo,
};

use crate::{
    Desk, look, on_screen,
    state::{
        Choice, Goal, Mixing, Named, Neutral, Next, Painted, Part as Drops, Place, Refine,
        RefineProblem, Said, State, Swatch, Task,
    },
    work::{Ask, Opened, Outcome, PaintId, Part},
};

/// Of the photo, where places are chosen.
pub const PHOTO: &str = "photo";

impl Desk {
    /// With a paint or a mix, only that is measured.
    pub fn start_refining(
        &mut self,
        only: Option<Swatch>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let from = match self.state.place {
            from @ (Place::Step | Place::Mixing) => from,
            _ => Place::Shelf,
        };
        self.state.refine = Some(Refine::new(only, from));
        self.state.go(Place::Refine);
        self.refining.set_offset(point(px(0.0), px(0.0)));
        look::focus_of(&"choose-photo".into(), cx).focus(window, cx);
        self.shown_changed(window, cx);
    }

    pub fn open_photo(&mut self, file: PathBuf, cx: &mut Context<Self>) {
        if let Some(refine) = &mut self.state.refine {
            refine.is_opening = true;
            refine.problem = None;
            self.work.ask(Ask::OpenPhoto(file));
            cx.notify();
        }
    }

    pub(crate) fn photo_opened(
        &mut self,
        opened: Result<Opened, PictureProblem>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(refine) = self.state.refine.as_mut().filter(|r| r.is_opening) else {
            return;
        };
        let is_ready = opened.is_ok();
        let next = refine.opened(opened);
        if is_ready {
            self.view.reset();
            self.show_uncorrected(window, cx);
            self.fill_naming(window, cx);
            look::focus_of(&PHOTO.into(), cx).focus(window, cx);
            self.then(next, window, cx);
        }
    }

    fn show(&mut self, picture: Option<&RgbImage>, window: &mut Window, cx: &mut Context<Self>) {
        let new = picture.map(|p| Arc::new(on_screen(p)));
        if let Some(old) = std::mem::replace(&mut self.photo, new) {
            cx.drop_image(old, Some(window));
        }
    }

    /// The photo as it is on screen.
    pub fn shown_photo(&self) -> Option<&Arc<RenderImage>> {
        self.photo.as_ref()
    }

    fn show_uncorrected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let refine = self.state.refine.as_ref();
        let view = refine.and_then(|r| Some(r.photo.as_ref()?.view.clone()));
        self.show(view.as_deref(), window, cx);
    }

    pub(crate) fn corrected(
        &mut self,
        picture: &RgbImage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let photo = self.state.refine.as_ref().and_then(|r| r.photo.as_ref());
        // A late answer after the last neutral area was removed is dropped.
        if photo.is_some_and(|p| !p.places.neutral.is_empty()) {
            self.show(Some(picture), window, cx);
        }
    }

    pub(crate) fn photo_measured(
        &mut self,
        number: u64,
        outcome: Outcome<Box<Measurement>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(refine) = &mut self.state.refine {
            let next = refine.measured(number, outcome);
            self.then(next, window, cx);
        }
    }

    /// Measures again if a change needs it.
    fn then(&mut self, next: Next, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let photo = self.state.refine.as_mut().and_then(|r| r.photo.as_mut());
        let Some(photo) = photo.filter(|_| next != Next::Nothing) else {
            return;
        };
        match photo.ask(next == Next::Correct) {
            Some(draft) => self.work.ask(Ask::Measure(Box::new(draft))),
            None => {
                self.work.ask(Ask::ClosePhoto);
                self.show_uncorrected(window, cx);
            }
        }
    }

    fn task(&self) -> Option<&Task> {
        Some(&self.state.refine.as_ref()?.photo.as_ref()?.task)
    }

    pub(crate) fn named(&self, cx: &gpui_kit::App) -> Named<'_> {
        let typed = self.naming.read(cx).value();
        self.state
            .named(&typed, |kind| self.words.product_type(kind))
    }

    /// How many paints fit what is typed, but are of types that the user does not use.
    pub(crate) fn left_out_of_naming(&self, cx: &gpui_kit::App) -> usize {
        let typed = self.naming.read(cx).value();
        self.state
            .left_out_of_naming(&typed, |kind| self.words.product_type(kind))
    }

    /// What the choice of a neutral area says, if that is settled.
    fn neutral(&self, cx: &gpui_kit::App) -> Option<Neutral> {
        match &self.state.refine.as_ref()?.photo.as_ref()?.choice {
            Choice::Is(neutral) => Some(neutral.clone()),
            Choice::Paint => match self.named(cx) {
                Named::One(paint) => Some(Neutral::Paint(PaintId::of(paint))),
                _ => None,
            },
        }
    }

    /// Fills the field for the paint of the opened place.
    fn fill_naming(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let photo = self.state.refine.as_ref().and_then(|r| r.photo.as_ref());
        let Some(photo) = photo else { return };
        let neutral = |at: Option<usize>| {
            let place = match at {
                Some(at) => photo.places.neutral.get(at),
                None => photo.places.neutral.last(),
            };
            match place.map(|n| &n.what) {
                Some(Neutral::Paint(paint)) => Some(paint),
                _ => None,
            }
        };
        let paint = match photo.task {
            Task::Which(_, at) => at.and_then(|at| photo.places.swatches[at].swatch.paint()),
            Task::ChangeNeutral(at) => neutral(Some(at)),
            Task::Neutral => neutral(None).or(photo.last_paint.as_ref()),
            Task::Swatch => return,
        };
        let text = paint.map(|p| format!("{} {}", p.vendor, p.code));
        let text = text.unwrap_or_default();
        self.naming
            .update(cx, |input, cx| input.set_value(text, window, cx));
    }

    /// A press on a place of the photo, as fractions of its sides.
    pub fn press_photo(&mut self, place: [f64; 2], window: &mut Window, cx: &mut Context<Self>) {
        let neutral = self.neutral(cx);
        let Some(refine) = &mut self.state.refine else {
            return;
        };
        let next = refine.press(place, neutral);
        let asks = refine.only.is_none() || next == Next::Nothing;
        self.fill_naming(window, cx);
        if asks && matches!(self.task(), Some(Task::Which(..))) {
            self.naming.focus_handle(cx).focus(window, cx);
        }
        self.refining.set_offset(point(px(0.0), px(0.0)));
        self.then(next, window, cx);
    }

    pub(crate) fn choose_neutral(
        &mut self,
        choice: Choice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(refine) = &mut self.state.refine else {
            return;
        };
        refine.problem = None;
        if let Some(photo) = &mut refine.photo {
            photo.choice = choice.clone();
        }
        let next = match choice {
            Choice::Is(neutral) => refine.is_neutral(neutral),
            Choice::Paint => {
                self.naming.focus_handle(cx).focus(window, cx);
                Next::Nothing
            }
        };
        self.then(next, window, cx);
    }

    /// Enter in the field for a paint, or its button.
    pub(crate) fn take_named(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Named::One(paint) = self.named(cx) {
            let paint = PaintId::of(paint);
            self.take(paint, window, cx);
        }
    }

    /// This paint is at the opened place, or gives its colour to the area or step, or is
    /// mixed in.
    pub fn take(&mut self, paint: PaintId, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.place == Place::Outline && self.state.mixing().is_none() {
            return self.take_area_paint(paint, window, cx);
        }
        if self.state.place == Place::Effect && self.state.mixing().is_none() {
            return self.take_effect_paint(paint, window, cx);
        }
        if self.state.place == Place::Step {
            return self.take_step_paint(&paint, cx);
        }
        let is_mixing = self.state.place == Place::Refine && self.state.mixing().is_some();
        if is_mixing
            || matches!(
                self.state.place,
                Place::Mixing | Place::Outline | Place::Effect
            )
        {
            return self.more_of(&paint, window, cx);
        }
        if self.state.place == Place::Colour {
            return self.want_paint(&paint, window, cx);
        }
        let Some(task) = self.task().cloned() else {
            return;
        };
        let text = format!("{} {}", paint.vendor, paint.code);
        self.naming
            .update(cx, |input, cx| input.set_value(text, window, cx));
        let Some(refine) = &mut self.state.refine else {
            return;
        };
        let next = match task {
            Task::Which(..) => refine.is_swatch(Swatch::Paint(paint)),
            Task::ChangeNeutral(_) => refine.is_neutral(Neutral::Paint(paint)),
            Task::Neutral | Task::Swatch => Next::Nothing,
        };
        if refine.problem.is_none() {
            look::focus_of(&PHOTO.into(), cx).focus(window, cx);
        }
        self.then(next, window, cx);
    }

    /// A paint or a mix is at the opened place.
    pub(crate) fn choose_painted(
        &mut self,
        painted: Painted,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let refine = self.state.refine.as_mut();
        let Some(photo) = refine.and_then(|r| r.photo.as_mut()) else {
            return;
        };
        photo.painted = painted;
        let asks_paint = match &photo.painted {
            Painted::Paint => true,
            Painted::Mix => false,
            Painted::OtherMix(mixing) => mixing.is_choosing,
        };
        if asks_paint {
            self.ask_paint(window, cx);
        }
        cx.notify();
    }

    /// Shows the mixes of the projects, or without any starts a new one.
    pub(crate) fn choose_mix(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let painted = if self.state.shelf.for_sheet.mixes.is_empty() {
            Painted::OtherMix(Mixing::new(Vec::new()))
        } else {
            Painted::Mix
        };
        self.choose_painted(painted, window, cx);
    }

    /// This mix is at the opened place.
    pub(crate) fn take_mix(
        &mut self,
        parts: Vec<Drops>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.refine(window, cx, |refine| refine.is_swatch(Swatch::Mix(parts)));
    }

    /// Changes the refining, and goes on with the photo.
    pub(crate) fn refine(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Refine) -> Next,
    ) {
        if let Some(refine) = &mut self.state.refine {
            let next = change(refine);
            self.fill_naming(window, cx);
            look::focus_of(&PHOTO.into(), cx).focus(window, cx);
            self.then(next, window, cx);
        }
    }

    pub(crate) fn save_photo(&mut self, cx: &mut Context<Self>) {
        let Some(refine) = self.state.refine.as_mut().filter(|r| !r.is_saving) else {
            return;
        };
        let _ = refine.rest();
        let Some(photo) = &mut refine.photo else {
            return;
        };
        let revision = photo.revision.clone();
        let ask = if photo.is_emptied() {
            Ask::RemoveReadings(photo.picture.id.clone(), Part::All { revision })
        } else {
            let Some(draft) = photo.draft(false) else {
                return;
            };
            Ask::SavePhoto(Box::new(draft), revision)
        };
        refine.is_saving = true;
        self.work.ask(ask);
        cx.notify();
    }

    pub(crate) fn photo_done(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        done: impl FnOnce(&mut State) -> bool,
    ) {
        let goal = self.state.refine.as_ref().and_then(|r| r.leaving);
        if done(&mut self.state) {
            self.show(None, window, cx);
            if let Some(goal) = goal {
                let said = self.state.shelf.said.take();
                self.reach(goal, window, cx);
                self.state.shelf.said = said;
            }
        }
    }

    pub(crate) fn load_saved(&mut self, cx: &mut Context<Self>) {
        let refine = self.state.refine.as_ref();
        if let Some(photo) = refine.and_then(|r| r.photo.as_ref()) {
            self.work.ask(Ask::LoadPhoto(photo.picture.id.clone()));
            cx.notify();
        }
    }

    pub(crate) fn photo_loaded(
        &mut self,
        outcome: Outcome<Option<Box<Photo>>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match outcome {
            Ok(saved) => self.refine(window, cx, |r| r.load(saved.as_deref())),
            Err(error) => {
                if let Some(refine) = &mut self.state.refine {
                    refine.problem = Some(RefineProblem::Data(error));
                }
            }
        }
    }

    // Leaving

    /// Whether nothing would be lost. Otherwise asks what to do.
    pub(crate) fn may_leave(
        &mut self,
        goal: Goal,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let is_here = self.state.place == Place::Refine && goal != Goal::Place(Place::Refine);
        let Some(refine) = self.state.refine.as_mut().filter(|_| is_here) else {
            return true;
        };
        if refine.is_saving {
            refine.leaving = Some(goal);
            return false;
        }
        if refine.is_unsaved() {
            refine.leaving = Some(goal);
            look::focus_of(&"save-changes".into(), cx).focus(window, cx);
            cx.notify();
            return false;
        }
        self.close_photo(window, cx);
        true
    }

    fn close_photo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.refine = None;
        self.work.ask(Ask::ClosePhoto);
        self.show(None, window, cx);
    }

    fn reach(&mut self, goal: Goal, window: &mut Window, cx: &mut Context<Self>) {
        match goal {
            Goal::Place(Place::Shopping) => self.open_shopping(window, cx),
            Goal::Place(place) => self.go(place, window, cx),
            Goal::Search => self.find(window, cx),
            Goal::Close => window.remove_window(),
        }
    }

    pub fn discard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let goal = self.state.refine.as_ref().and_then(|r| r.leaving);
        let goal = goal.unwrap_or(Goal::Place(self.state.before_refining()));
        self.close_photo(window, cx);
        self.reach(goal, window, cx);
    }

    /// Goes one step back: from the question, from an opened place, or to where the user came from.
    pub(crate) fn leave_place(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(refine) = &mut self.state.refine else {
            return;
        };
        let photo = refine.photo.as_ref();
        let is_place_open = photo.is_some_and(|p| {
            let is_open = matches!(p.task, Task::Which(..) | Task::ChangeNeutral(_));
            is_open || (p.task == Task::Neutral && !p.places.neutral.is_empty())
        });
        if refine.leaving.take().is_some() || is_place_open {
            self.refine(window, cx, Refine::rest);
        } else {
            self.go(self.state.before_refining(), window, cx);
        }
    }

    // On the shelf

    pub(crate) fn remove_reading(&mut self, photo: String, cx: &mut Context<Self>) {
        let paint = self.state.opened_paint().map(PaintId::of);
        if let Some(paint) = paint.filter(|_| !self.state.shelf.is_saving) {
            self.state.shelf.is_saving = true;
            let ask = Ask::RemoveReadings(photo, Part::Paint(paint));
            self.work.ask(ask);
            cx.notify();
        }
    }

    pub(crate) fn remove_mix(
        &mut self,
        photo: String,
        mix: Vec<OwnIngredient>,
        cx: &mut Context<Self>,
    ) {
        if !self.state.shelf.is_saving {
            self.state.shelf.is_saving = true;
            self.work.ask(Ask::RemoveReadings(photo, Part::Mix(mix)));
            cx.notify();
        }
    }

    /// Only the name of a saved photo is known, so the user has to choose it again.
    pub(crate) fn correct_photo(
        &mut self,
        file: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.start_refining(None, window, cx);
        if let Some(refine) = &mut self.state.refine {
            refine.correcting = Some(file);
        }
    }

    pub(crate) fn undo(&mut self, cx: &mut Context<Self>) {
        match &self.state.shelf.said {
            Some(Said::Removed(paint, _)) => self.own(paint.clone(), true, cx),
            Some(Said::Corrected(_)) => {
                if let Some(back) = self.state.undo_correction() {
                    self.work.ask(Ask::Correct(Box::new(back)));
                    cx.notify();
                }
            }
            Some(Said::Measured { saving, .. }) if !self.state.shelf.is_saving => {
                self.state.shelf.is_saving = true;
                self.work.ask(Ask::UndoSaving(saving.clone()));
                cx.notify();
            }
            Some(Said::ReadingsRemoved(removed)) if !self.state.shelf.is_saving => {
                self.state.shelf.is_saving = true;
                self.work.ask(Ask::Restore(removed.clone()));
                cx.notify();
            }
            _ => {}
        }
    }
}
