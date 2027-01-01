//! What the user does with effects: adding one, brushing it on, and its colours and materials.

use std::sync::Arc;

use gpui_kit::{Context, RenderImage, Window};
use image::RgbImage;
use paint_core::{
    effects::{Effect, HowMuch, Material},
    outline::Mark,
    plan::{PaintPlan, Step},
    project::{Project, ProjectPicture},
    strokes::{Form, Stroke},
    weathering::Layer,
};

use crate::{
    CANVAS, Desk,
    choosing::ADD_TO_MIX,
    drawing::EFFECT_BRUSH,
    look, on_screen,
    state::{Brushing, Choosing, EffectColour, Mixing, Place, Ready},
    work::{DrawnKey, EffectAsk, EffectLook, PaintId, PlanAsk, SmallPictures},
};

pub(crate) const ADD_EFFECT: &str = "add-effect";

pub(crate) fn effect_id(effect: Effect) -> String {
    format!("effect-{}", effect.name())
}

/// The lines of the brush after the first `count` strokes.
pub(crate) fn marks_after(strokes: &[Stroke], count: usize) -> Vec<Mark> {
    let new = strokes.iter().skip(count);
    let marks = new.filter_map(|stroke| match &stroke.form {
        Form::Line { points, radius } => Some(Mark {
            points: points.clone(),
            radius: *radius,
            adds: !stroke.erases,
        }),
        Form::Shape(_) => None,
    });
    marks.collect()
}

/// Small pictures of effects. The old ones stay until the new ones are there.
#[derive(Default)]
pub(crate) struct EffectPictures {
    asked: Option<EffectLook>,
    number: u64,
    is_answered: bool,
    /// What they show. `None` where nothing of it can be seen.
    pictures: Vec<(Layer, Option<Arc<RenderImage>>)>,
    /// Not shown any more, and to be released.
    old: Vec<Arc<RenderImage>>,
}

impl EffectPictures {
    fn clear(&mut self) {
        self.old
            .extend(self.pictures.drain(..).filter_map(|(_, p)| p));
    }

    /// Whether this effect suits anything in the picture. `None` as long as it is not known.
    pub fn suits(&self, effect: Effect) -> Option<bool> {
        match &self.asked.as_ref()?.wanted {
            SmallPictures::Each(layers) => Some(layers.iter().any(|l| l.effect == effect)),
            SmallPictures::Amounts(_) => None,
        }
    }

    /// The picture of an effect. `Some(None)` if there is nothing to show.
    pub fn of(
        &self,
        effect: Effect,
        how_much: Option<HowMuch>,
    ) -> Option<Option<&Arc<RenderImage>>> {
        let fits = |layer: &Layer| {
            layer.effect == effect && how_much.is_none_or(|own| layer.how_much == own)
        };
        let found = self.pictures.iter().find(|(layer, _)| fits(layer));
        match found {
            Some((_, picture)) => Some(picture.as_ref()),
            None => self.is_answered.then_some(None),
        }
    }
}

impl Desk {
    // Opening

    /// Shows what can be added, or closes it.
    pub fn choose_effect(&mut self, is_open: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.state.adds_effect = is_open;
        self.recipes.set_offset(Default::default());
        if !is_open {
            look::focus_of(&ADD_EFFECT.into(), cx).focus(window, cx);
        }
        self.shown_changed(window, cx);
    }

    pub fn open_effect(&mut self, effect: Effect, window: &mut Window, cx: &mut Context<Self>) {
        self.finish_note(window, cx);
        self.state.brush(effect);
        self.view.reset();
        self.effect_panel.set_offset(Default::default());
        self.shown_changed(window, cx);
        look::focus_of(&CANVAS.into(), cx).focus(window, cx);
    }

    /// Shows the pictures of the project with or without effects.
    pub fn show_clean(&mut self, is_clean: bool, cx: &mut Context<Self>) {
        self.state.is_clean = is_clean;
        self.ask_pictures();
        cx.notify();
    }

    // Brushing

    fn with_brushing(&mut self, cx: &mut Context<Self>, act: impl FnOnce(&mut Brushing)) {
        if let Some(own) = self.state.brushing_mut().filter(|o| o.saving.is_none()) {
            act(own);
            self.ask_pictures();
            cx.notify();
        }
    }

    pub(crate) fn brush_stroke(&mut self, points: &[[f64; 2]], cx: &mut Context<Self>) {
        let radius = self.view.radius(EFFECT_BRUSH);
        self.with_brushing(cx, |own| own.stroke(points, radius));
    }

    pub(crate) fn press_effect(
        &mut self,
        at: [f64; 2],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(own) = self.state.brushing() else {
            return;
        };
        if !own.is_pointing() {
            return self.brush_stroke(&[at], cx);
        }
        if let Some(picture) = self.outline_picture().map(|p| p.id.clone()) {
            self.take_effect_colour(EffectColour::Point(picture, at), window, cx);
        }
    }

    /// Chooses whether the brush takes the effect or the highlight away.
    pub fn erase(&mut self, erases: bool, cx: &mut Context<Self>) {
        if self.state.place == Place::Outline {
            return self.sketch(cx, |own| {
                own.erases = erases;
                None
            });
        }
        self.with_brushing(cx, |own| own.erases = erases);
    }

    pub fn undo_stroke(&mut self, cx: &mut Context<Self>) {
        if self.state.place == Place::Outline {
            self.sketch(cx, |own| {
                own.undo_brush();
                None
            });
            return self.ask_pictures();
        }
        self.with_brushing(cx, Brushing::undo);
    }

    pub fn choose_amount(&mut self, how_much: HowMuch, cx: &mut Context<Self>) {
        self.with_brushing(cx, |own| own.how_much = how_much);
    }

    /// The strokes that are not in the drawn picture yet.
    pub(crate) fn strokes_to_come(&self, own: &Brushing) -> Vec<Mark> {
        let drawn = self
            .drawn
            .iter()
            .map(|(key, _)| key)
            .find(|key| key.picture == own.picture);
        let of = |key: &DrawnKey| {
            let mut layers = key.layers.iter();
            let layer = layers.find(|l| l.effect == own.effect)?;
            layer.strokes.as_ref().map(Vec::len)
        };
        let count = drawn.and_then(of).unwrap_or(0);
        if !self.is_drawing() {
            return Vec::new();
        }
        marks_after(own.strokes(), count)
    }

    // Materials

    /// Opens the materials of an area, or closes them.
    pub fn open_material(&mut self, area: &str, cx: &mut Context<Self>) {
        self.with_brushing(cx, |own| {
            let is_open = own.area.as_deref() == Some(area);
            own.area = (!is_open).then(|| area.to_owned());
        });
    }

    pub fn say_material(&mut self, area: &str, material: Option<Material>, cx: &mut Context<Self>) {
        self.with_brushing(cx, |own| {
            own.materials.insert(area.to_owned(), material);
        });
    }

    // Colours

    /// Opens the ways to another colour of a step, or closes them.
    pub fn open_effect_step(&mut self, step: Step, cx: &mut Context<Self>) {
        self.with_brushing(cx, |own| {
            own.step = (own.step != Some(step)).then_some(step);
        });
    }

    pub(crate) fn choose_effect_colour(
        &mut self,
        choosing: Option<Choosing>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(own) = self.state.brushing_mut() else {
            return;
        };
        let mixing = (choosing == Some(Choosing::Mix)).then(|| {
            if let Some(EffectColour::Mix(parts, _)) = own.step.and_then(|s| own.colours.get(&s)) {
                return Mixing::new(parts.clone());
            }
            let steps = own.planned.iter().flat_map(|p| &p.plan.steps);
            let mut steps = steps.filter(|s| Some(s.step) == own.step);
            let from = steps.next().map(|s| Mixing::from(&s.result));
            from.unwrap_or_else(|| Mixing::new(Vec::new()))
        });
        let asks_paint =
            choosing == Some(Choosing::Paint) || mixing.as_ref().is_some_and(|m| m.is_choosing);
        own.problem = None;
        own.choosing.clone_from(&choosing);
        own.mixing = mixing;
        self.effect_panel.set_offset(Default::default());
        if asks_paint {
            self.ask_paint(window, cx);
        } else if choosing == Some(Choosing::Mix) {
            look::focus_of(&ADD_TO_MIX.into(), cx).focus(window, cx);
        } else {
            self.view.reset();
            self.focus_pointing(window, cx);
        }
        self.ask_pictures();
        cx.notify();
    }

    fn take_effect_colour(
        &mut self,
        colour: EffectColour,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.with_brushing(cx, |own| own.take_colour(colour));
        self.view.reset();
        self.effect_panel.set_offset(Default::default());
        look::focus_of(&CANVAS.into(), cx).focus(window, cx);
    }

    pub(crate) fn take_effect_paint(
        &mut self,
        paint: PaintId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.take_effect_colour(EffectColour::Paint(paint), window, cx);
    }

    pub(crate) fn take_effect_mix(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let own = self.state.brushing();
        let mix = own.and_then(|o| self.mix_of(o.mixing.as_ref()));
        let parts = own.and_then(|o| o.mixing.as_ref()).map(|m| m.parts.clone());
        if let Some((mix, parts)) = mix.zip(parts) {
            self.take_effect_colour(EffectColour::Mix(parts, mix.predicted), window, cx);
        }
    }

    // Saving and leaving

    pub fn save_effect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let Some(stored) = self.stored() else { return };
        let Some(own) = self.state.brushing_mut() else {
            return;
        };
        match own.ready(&stored) {
            Ready::No => {}
            Ready::Unchanged => self.go(Place::Project, window, cx),
            Ready::Save(change) => {
                let number = self.change_project(*change, cx);
                if let Some(own) = self.state.brushing_mut() {
                    own.saving = number;
                }
            }
        }
    }

    pub fn remove_effect(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let Some(stored) = self.stored() else { return };
        let own = self.state.brushing_mut();
        let Some(own) = own.filter(|o| o.saving.is_none()) else {
            return;
        };
        if let Some(change) = own.removal(&stored) {
            let number = self.change_project(change, cx);
            if let Some(own) = self.state.brushing_mut() {
                own.saving = number;
            }
        }
    }

    /// Escape: closes a choice, or leads back.
    pub(crate) fn leave_effect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let own = self.state.brushing();
        let mixing = own.and_then(|o| o.mixing.as_ref());
        if mixing.is_some_and(|m| m.is_choosing && !m.parts.is_empty()) {
            self.keep_mix(window, cx);
        } else if own.is_some_and(|o| o.choosing.is_some()) {
            self.choose_effect_colour(None, window, cx);
        } else {
            self.go(Place::Project, window, cx);
        }
    }

    // What is drawn and worked out in the background

    /// The project and its plan as they would be with what was brushed and chosen.
    fn brushed_world(&self, own: &Brushing) -> Option<(Project, PaintPlan)> {
        let loaded = self.state.open.as_ref()?.loaded.as_ref()?;
        let project = own.project(&loaded.stored.project);
        let mut plan = loaded.view.plan.clone();
        if let Some(planned) = &own.planned {
            plan.effects.retain(|e| e.effect != own.effect);
            plan.effects.push(planned.plan.clone());
        }
        let mixed = own.step.zip(self.mix_of(own.mixing.as_ref()));
        let mixed = mixed.map(|(step, mix)| (step, mix.predicted));
        let chosen = own.colours.iter().filter_map(|(step, colour)| {
            let colour = match colour {
                EffectColour::Paint(paint) => self.state.paint(paint)?.lab()?,
                EffectColour::Mix(_, colour) => *colour,
                EffectColour::Point(..) => return None,
            };
            Some((*step, colour))
        });
        let steps = plan.effects.iter_mut().filter(|e| e.effect == own.effect);
        for step in steps.flat_map(|e| &mut e.steps) {
            let all = chosen.clone().chain(mixed);
            if let Some((_, colour)) = all.filter(|(s, _)| *s == step.step).last() {
                step.planned_colour = Some(colour);
            }
        }
        Some((project, plan))
    }

    fn follow_brushing(&mut self) {
        let Some(stored) = self.stored() else { return };
        let number = self.state.next_number();
        let paints = match &self.state.shelf.paints {
            Some(Ok(paints)) => Some(paints.clone()),
            _ => None,
        };
        let Some(own) = self.state.brushing_mut() else {
            return;
        };
        let effect = own.effect;
        if let Some(paints) = paints
            && let Some(change) = own.wants_plan(&stored, number)
        {
            self.work.plan_effect(PlanAsk {
                number,
                stored: stored.clone(),
                paints,
                effect,
                change,
            });
        }
        let Some(own) = self.state.brushing() else {
            return;
        };
        let mut pictures = stored.project.pictures.iter();
        let label = pictures.find(|p| p.id == own.picture).map(|p| &p.label);
        let Some((label, (project, plan))) = label.zip(self.brushed_world(own)) else {
            return;
        };
        let layers = project.layers(&plan, label);
        let sample = layers.iter().find(|l| l.effect == effect).cloned();
        let sample = sample.or_else(|| project.layer_everywhere(&plan, label, effect));
        if let Some(own) = self.state.brushing_mut() {
            own.layers = layers;
            own.sample = sample.map(|layer| Layer {
                how_much: HowMuch::default(),
                ..layer
            });
        }
    }

    /// The picture that effects to add are shown in.
    fn sample_picture(&self) -> Option<&ProjectPicture> {
        let open = self.state.open.as_ref()?;
        let outlined = open.overview_pictures();
        let shown = open.picture();
        let own = outlined
            .iter()
            .find(|p| Some(&p.id) == shown.map(|s| &s.id));
        own.or(outlined.first()).copied()
    }

    fn effect_look(&self) -> Option<EffectLook> {
        let (picture, wanted) = match self.state.place {
            Place::Project if self.state.adds_effect => {
                let picture = self.sample_picture()?;
                let loaded = self.state.open.as_ref()?.loaded.as_ref()?;
                let (project, plan) = (&loaded.stored.project, &loaded.view.plan);
                let missing = self.effects_to_add().into_iter();
                let layers = missing
                    .filter_map(|effect| project.layer_everywhere(plan, &picture.label, effect));
                (picture, SmallPictures::Each(layers.collect()))
            }
            Place::Effect => {
                let own = self.state.brushing()?;
                let open = self.state.open.as_ref()?;
                let picture = open.pictures().iter().find(|p| p.id == own.picture)?;
                (picture, SmallPictures::Amounts(own.sample.clone()?))
            }
            _ => return None,
        };
        Some(EffectLook {
            picture: picture.clone(),
            coats: self.coats(picture),
            wanted,
        })
    }

    /// Those that the project does not have.
    pub(crate) fn effects_to_add(&self) -> Vec<Effect> {
        let stored = self.stored();
        let own = stored.iter().flat_map(|s| &s.project.effects);
        let own: Vec<_> = own.map(|e| e.effect).collect();
        let all = Effect::ALL.into_iter();
        all.filter(|effect| !own.contains(effect)).collect()
    }

    /// Asks for recipes, for what lies below and for small pictures, as soon as something changes that
    /// decides about them.
    pub(crate) fn ask_effects(&mut self) {
        if self.state.place == Place::Effect {
            self.follow_brushing();
        }
        let look = self.effect_look();
        let own = &mut self.effects;
        if look == own.asked {
            return;
        }
        let is_like = |a: &EffectLook, b: &EffectLook| match (&a.wanted, &b.wanted) {
            (SmallPictures::Amounts(a), SmallPictures::Amounts(b)) => a.effect == b.effect,
            (SmallPictures::Each(_), SmallPictures::Each(_)) => true,
            _ => false,
        };
        let before = own.asked.as_ref().zip(look.as_ref());
        if !before.is_some_and(|(a, b)| is_like(a, b) && a.picture == b.picture) {
            own.clear();
        }
        own.asked.clone_from(&look);
        own.number += 1;
        own.is_answered = look.is_none();
        let (number, stored) = (own.number, self.stored());
        if let Some((look, stored)) = look.zip(stored) {
            self.work.effects(EffectAsk {
                number,
                stored,
                look,
            });
        }
    }

    pub(crate) fn effects_drawn(&mut self, number: u64, drawn: Vec<Option<RgbImage>>) {
        let own = &mut self.effects;
        if number != own.number {
            return;
        }
        own.is_answered = true;
        own.clear();
        let layers = match own.asked.as_ref().map(|a| &a.wanted) {
            Some(SmallPictures::Each(layers)) => layers.clone(),
            Some(SmallPictures::Amounts(layer)) => {
                let of = |how_much| Layer {
                    how_much,
                    ..layer.clone()
                };
                HowMuch::ALL.map(of).to_vec()
            }
            None => Vec::new(),
        };
        let drawn = drawn
            .into_iter()
            .map(|p| p.map(|p| Arc::new(on_screen(&p))));
        own.pictures = layers.into_iter().zip(drawn).collect();
    }

    pub(crate) fn release_effects(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for image in self.effects.old.drain(..) {
            cx.drop_image(image, Some(window));
        }
    }

    pub(crate) fn is_working_on_effects(&self) -> bool {
        let own = self.state.brushing();
        let own = own.filter(|_| self.state.place == Place::Effect);
        let is_asked = self.effects.asked.is_some() && !self.effects.is_answered;
        is_asked || own.is_some_and(Brushing::is_planning)
    }
}
