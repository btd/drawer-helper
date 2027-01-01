//! Brushing an effect onto the pictures, until it is saved.

use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use paint_core::{
    colour::Lab,
    effects::{Effect, HowMuch, Material},
    plan::Step,
    project::{Brushed, OwnRecipe, Owner, Project, ProjectEffect, ProjectPicture, StepAt, StepRef},
    projects::{DataError, Stored},
    replan::{EffectChange, Replan},
    strokes::{Stroke, adds_any, leaves_any},
    weathering::Layer,
};
use serde_json::json;

use super::{Choosing, Mixing, OutlineProblem, Part, Ready, ingredients, lab};
use crate::work::{Change, PaintId, Planned, ProjectChange, Touched};

/// The colour that the user gives a step of an effect.
#[derive(Clone, Debug, PartialEq)]
pub enum EffectColour {
    Paint(PaintId),
    /// An own mix, which gives this colour.
    Mix(Vec<Part>, Lab),
    /// At a place in the picture with this id.
    Point(String, [f64; 2]),
}

/// What the recipes of an effect are worked out from.
#[derive(Clone, Debug, PartialEq)]
pub struct Basis {
    /// Of the saved project.
    revision: String,
    places: Vec<Brushed>,
    materials: BTreeMap<String, Option<Material>>,
    colours: BTreeMap<Step, EffectColour>,
}

/// The folder of the project, and the effect.
pub type BrushingKey = (String, Effect);

#[derive(Debug)]
pub struct Brushing {
    pub effect: Effect,
    /// The project as it was when the effect was opened.
    seen: Arc<Stored>,
    /// `None` if it is not saved yet.
    pub opened: Option<ProjectEffect>,
    /// Id of the shown picture.
    pub picture: String,
    pub how_much: HowMuch,
    /// By the ids of the pictures.
    places: HashMap<String, Vec<Stroke>>,
    /// How many strokes each had when it was opened.
    started: HashMap<String, usize>,
    pub erases: bool,
    /// Of areas, where it was changed.
    pub materials: BTreeMap<String, Option<Material>>,
    pub colours: BTreeMap<Step, EffectColour>,
    /// The step whose colour can be changed.
    pub step: Option<Step>,
    pub choosing: Option<Choosing>,
    pub mixing: Option<Mixing>,
    /// The area whose material is chosen.
    pub area: Option<String>,
    pub problem: Option<OutlineProblem>,
    /// Number of the change that saves it.
    pub saving: Option<u64>,
    /// Someone else changed the effect.
    is_outdated: bool,
    /// Number of the recipes that were asked for last, and what for.
    asked: Option<(u64, Basis)>,
    is_answered: bool,
    /// Its recipes. The old ones stay until the new ones are there.
    pub planned: Option<Arc<Planned>>,
    /// Why there are none.
    pub not_planned: Option<String>,
    /// What is drawn on the shown picture.
    pub layers: Vec<Layer>,
    /// The effect as its amounts are shown: what was brushed, or everywhere as long as that is
    /// nothing.
    pub sample: Option<Layer>,
}

fn places_of(project: &Project, effect: &ProjectEffect) -> HashMap<String, Vec<Stroke>> {
    let places = effect.places.iter().filter_map(|here| {
        let picture = project.find_picture(&here.picture).ok()?;
        Some((picture.id.clone(), here.strokes.clone()))
    });
    places.collect()
}

fn saved(project: &Project, effect: Effect) -> Option<&ProjectEffect> {
    project.effects.iter().find(|e| e.effect == effect)
}

impl Brushing {
    pub fn new(effect: Effect, picture: &str, seen: &Arc<Stored>) -> Self {
        let opened = saved(&seen.project, effect).cloned();
        let places = opened.as_ref().map(|own| places_of(&seen.project, own));
        let places = places.unwrap_or_default();
        Self {
            effect,
            seen: seen.clone(),
            picture: picture.to_owned(),
            how_much: opened.as_ref().map(|e| e.how_much).unwrap_or_default(),
            started: places.iter().map(|(id, s)| (id.clone(), s.len())).collect(),
            places,
            opened,
            erases: false,
            materials: BTreeMap::new(),
            colours: BTreeMap::new(),
            step: None,
            choosing: None,
            mixing: None,
            area: None,
            problem: None,
            saving: None,
            is_outdated: false,
            asked: None,
            is_answered: true,
            planned: None,
            not_planned: None,
            layers: Vec::new(),
            sample: None,
        }
    }

    /// In the shown picture.
    pub fn strokes(&self) -> &[Stroke] {
        self.places.get(&self.picture).map_or(&[], Vec::as_slice)
    }

    /// A stroke or a dot of the brush. Nothing can be erased where nothing is.
    pub fn stroke(&mut self, points: &[[f64; 2]], radius: f64) {
        self.problem = None;
        let strokes = self.places.entry(self.picture.clone()).or_default();
        if self.erases && !adds_any(strokes) {
            return;
        }
        // Fails only for a stroke without points or without a width.
        strokes.extend(Stroke::line(points, radius, self.erases));
    }

    pub fn can_undo(&self) -> bool {
        let started = self.started.get(&self.picture).copied();
        self.strokes().len() > started.unwrap_or(0)
    }

    /// Takes back the last stroke of this visit in the shown picture.
    pub fn undo(&mut self) {
        if self.can_undo()
            && let Some(strokes) = self.places.get_mut(&self.picture)
        {
            strokes.pop();
        }
    }

    /// Whether nothing of it is left in any picture.
    pub fn is_empty(&self) -> bool {
        !self.places.values().any(|s| leaves_any(s))
    }

    /// Everything that was brushed, with the pictures as they are called now.
    pub fn brushed(&self, pictures: &[ProjectPicture]) -> Vec<Brushed> {
        let here = pictures.iter().filter_map(|picture| {
            let strokes = self.places.get(&picture.id)?;
            leaves_any(strokes).then(|| Brushed {
                picture: picture.label.clone(),
                strokes: strokes.clone(),
            })
        });
        here.collect()
    }

    /// What is an area made of: what was chosen here, or else what was said before.
    pub fn material(&self, project: &Project, area: &str) -> Option<Material> {
        if let Some(own) = self.materials.get(area) {
            return *own;
        }
        let mut areas = project.areas.iter();
        areas.find(|a| a.name() == area)?.input.material
    }

    /// The project as it is with what was chosen here. The steps are left out.
    pub fn project(&self, now: &Project) -> Project {
        let mut project = now.clone();
        for area in &mut project.areas {
            if let Some(own) = self.materials.get(area.name()) {
                area.input.material = *own;
            }
        }
        project.effects.retain(|e| e.effect != self.effect);
        let places = self.brushed(&project.pictures);
        if !places.is_empty() {
            project.effects.push(ProjectEffect {
                effect: self.effect,
                how_much: self.how_much,
                places,
                steps: Vec::new(),
            });
            project.effects.sort_by_key(|e| e.effect);
        }
        project
    }

    fn changed_materials(&self, now: &Project) -> Vec<(&String, Option<Material>)> {
        let changed = self.materials.iter().filter(|(name, own)| {
            let mut areas = now.areas.iter();
            let area = areas.find(|a| a.name() == *name);
            area.is_some_and(|a| a.input.material != **own)
        });
        changed.map(|(name, own)| (name, *own)).collect()
    }

    /// Its places, amount, colours and the changed materials as one change.
    fn replan(&self, now: &Project, places: Option<Vec<Brushed>>) -> Replan {
        let areas = self.changed_materials(now).into_iter();
        let areas = areas.map(|(name, own)| {
            let fields = json!({ "name": name, "material": own });
            serde_json::from_value(fields).expect("an object")
        });
        let effects = places.map(|places| {
            let mut change = EffectChange::new(self.effect);
            change.how_much = Some(self.how_much);
            change.brushed = Some(places);
            for (step, colour) in &self.colours {
                match colour {
                    EffectColour::Paint(paint) => {
                        change.paints.insert(*step, Some(paint.to_ref()));
                    }
                    EffectColour::Mix(_, colour) => {
                        change.colours.insert(*step, lab(*colour));
                    }
                    EffectColour::Point(id, at) => {
                        let mut pictures = now.pictures.iter();
                        if let Some(picture) = pictures.find(|p| p.id == *id) {
                            let place = json!({ "picture": picture.label, "at": at });
                            change.colours.insert(*step, place);
                        }
                    }
                }
            }
            change
        });
        Replan {
            areas: areas.collect(),
            effects: effects.into_iter().collect(),
            // A colour that the user gives here is not painted yet.
            lose_done: true,
            ..Default::default()
        }
    }

    // Recipes

    /// What to work out the recipes from, if they are not known for it yet. Before the first stroke,
    /// it is as if everything was brushed. A glaze has to wait, because its colour depends on the
    /// place.
    pub fn wants_plan(&mut self, now: &Stored, number: u64) -> Option<Replan> {
        let project = &now.project;
        let mut places = self.brushed(&project.pictures);
        if places.is_empty() && self.effect == Effect::Glaze {
            self.asked = None;
            self.is_answered = true;
            if self.opened.is_none() {
                self.planned = None;
            }
            self.not_planned = None;
            return None;
        }
        if places.is_empty() {
            let shown = project.pictures.iter().find(|p| p.id == self.picture)?;
            let corners = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
            let whole = corners.map(|c| c.to_vec()).to_vec();
            places.push(Brushed {
                picture: shown.label.clone(),
                strokes: vec![Stroke::shape(&whole, false).ok()?],
            });
        }
        let basis = Basis {
            revision: now.revision.clone(),
            places: places.clone(),
            materials: self.materials.clone(),
            colours: self.colours.clone(),
        };
        if self.asked.as_ref().is_some_and(|(_, old)| *old == basis) {
            return None;
        }
        self.asked = Some((number, basis));
        self.is_answered = false;
        Some(self.replan(project, Some(places)))
    }

    /// An answer that is not the newest one is dropped.
    pub fn planned(&mut self, number: u64, planned: Result<Box<Planned>, String>) {
        if self.asked.as_ref().is_none_or(|(own, _)| *own != number) {
            return;
        }
        self.is_answered = true;
        match planned {
            Ok(planned) => {
                self.planned = Some(Arc::new(*planned));
                self.not_planned = None;
            }
            Err(reason) => self.not_planned = Some(reason),
        }
    }

    /// The shelf changed, so all recipes may be different.
    pub fn forget_plan(&mut self) {
        self.asked = None;
    }

    pub fn is_planning(&self) -> bool {
        !self.is_answered
    }

    // Colour

    pub fn take_colour(&mut self, colour: EffectColour) {
        if let Some(step) = self.step {
            self.colours.insert(step, colour);
        }
        self.problem = None;
        self.choosing = None;
        self.mixing = None;
    }

    /// Whether a colour is being chosen in the picture.
    pub fn is_pointing(&self) -> bool {
        matches!(self.choosing, Some(Choosing::Point(_)))
    }

    // Saving

    fn is_brushed(&self) -> bool {
        let old = self.opened.as_ref().map(|e| {
            let places = places_of(&self.seen.project, e);
            places != self.places || e.how_much != self.how_much
        });
        old.unwrap_or_else(|| !self.is_empty())
    }

    /// Whether the user did something that would be missed.
    pub fn is_touched(&self) -> bool {
        self.is_brushed()
            || !self.colours.is_empty()
            || !self.changed_materials(&self.seen.project).is_empty()
    }

    /// Nothing was saved. `is_outdated` if someone else changed the effect.
    pub fn refused(&mut self, error: Arc<DataError>, is_outdated: bool) {
        self.saving = None;
        self.is_outdated |= is_outdated;
        self.problem = Some(OutlineProblem::Data(error));
    }

    /// After someone else changed the effect, the next attempt starts from its newest state.
    fn refresh(&mut self, now: &Arc<Stored>) {
        if std::mem::take(&mut self.is_outdated) {
            self.opened = saved(&now.project, self.effect).cloned();
            self.seen = now.clone();
        }
    }

    /// What has to be saved. An effect of which nothing is left is removed.
    pub fn ready(&mut self, now: &Arc<Stored>) -> Ready {
        if self.saving.is_some() {
            return Ready::No;
        }
        self.problem = None;
        self.refresh(now);
        let project = &now.project;
        let places = self.brushed(&project.pictures);
        let is_gone = places.is_empty() && self.opened.is_some();
        let is_changed = self.is_brushed() || !self.colours.is_empty();
        let places = Some(places).filter(|p| !p.is_empty() && is_changed);
        let mut plan = self.replan(project, places);
        if is_gone {
            plan.remove_effects.push(self.effect);
        }
        let areas = self.changed_materials(project).into_iter();
        let mut touches: Vec<_> = areas.map(|(name, _)| Touched::Area(name.clone())).collect();
        if is_gone || !plan.effects.is_empty() {
            touches.push(Touched::Effect(self.effect));
        }
        if touches.is_empty() {
            return Ready::Unchanged;
        }
        let of = || Owner::Effect(self.effect);
        let colours = self.colours.iter().filter(|_| !plan.effects.is_empty());
        let recipes = colours.clone().filter_map(|(step, colour)| match colour {
            EffectColour::Mix(parts, _) => Some(OwnRecipe {
                at: StepAt {
                    of: of(),
                    step: *step,
                },
                ingredients: ingredients(parts),
            }),
            _ => None,
        });
        let recipes = recipes.collect();
        let repainted = colours.map(|(step, _)| StepRef {
            of: of(),
            step: Some(*step),
        });
        let repainted = repainted.collect();
        Ready::Save(Box::new(ProjectChange {
            seen: self.seen.clone(),
            touches,
            change: Change::Paint {
                plan: Box::new(plan),
                repainted,
                recipes,
            },
        }))
    }

    /// Removes the effect. `None` if it is not saved.
    pub fn removal(&mut self, now: &Arc<Stored>) -> Option<ProjectChange> {
        self.refresh(now);
        self.opened.as_ref()?;
        let plan = Replan {
            remove_effects: vec![self.effect],
            lose_done: true,
            ..Default::default()
        };
        Some(ProjectChange {
            seen: self.seen.clone(),
            touches: vec![Touched::Effect(self.effect)],
            change: Change::Plan(Box::new(plan)),
        })
    }
}
