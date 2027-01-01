//! Adds, changes and removes effects.

use std::collections::{BTreeMap, HashSet};

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use crate::{
    catalogue::{PaintRef, ProductType, ResolvedPaint},
    colour::{Lab, delta_e},
    effects::{BARE_METAL, COLOURED_METAL, Effect, HowMuch, NEAR_USUAL, glaze_over},
    mixer::PigmentMixer,
    plan::{PaintPlan, Pictures, PlanArea, Source, Step, same_name, step_names},
    point::{PointPicture, read_points},
    project::{Brushed, Owner, Project, ProjectEffect, ProjectPicture, ProjectStep, Shelf, StepAt},
    projects::Stored,
    reference::Outline,
    shows::Lies,
    solver::simplest_near,
    strokes::{Line, Stroke, USUAL_RADIUS, adds_any, leaves_any},
};

use super::{Open, Replan, StepChange, combine_step};

/// Places in a picture. Give one or more of areas, shapes and strokes.
#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Spots {
    /// Its label. Only needed with shapes or strokes when there are several pictures.
    #[serde(default)]
    pub picture: Option<String>,
    /// Names of areas: all that is outlined of them now.
    #[serde(default)]
    pub areas: Vec<String>,
    /// Outlines, as for areas.
    #[serde(default)]
    pub shapes: Vec<Outline>,
    /// Strokes of a brush.
    #[serde(default)]
    pub strokes: Vec<Line>,
}

/// What to change in an effect. An effect that the project does not have is added. Missing fields
/// stay.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EffectChange {
    pub effect: Effect,
    /// A new effect starts with some.
    #[serde(default)]
    pub how_much: Option<HowMuch>,
    /// Where to add it. Needed for a new effect.
    #[serde(default)]
    pub on: Vec<Spots>,
    /// Where to take it away, after on.
    #[serde(default)]
    pub not_on: Vec<Spots>,
    /// Instead of on and not_on: replaces everything in the pictures that are named here.
    #[serde(default)]
    pub only_on: Vec<Spots>,
    /// Colours by step, given as those of an area. Glaze, mud and blood have main, chips have dark,
    /// rust has dark and light. null returns to the usual colour.
    #[serde(default)]
    pub colours: BTreeMap<Step, Value>,
    /// Paints by step that are used as they are, such as an owned weathering paint, or another
    /// metallic for metal in chips. One that can be mixed and is not owned is matched from the
    /// owned paints, as for areas. null returns to the usual colour.
    #[serde(default)]
    pub paints: BTreeMap<Step, Option<PaintRef>>,
    /// Exactly what was brushed, in all pictures. Instead of the other places.
    #[serde(skip)]
    pub brushed: Option<Vec<Brushed>>,
}

impl EffectChange {
    /// One that changes nothing yet.
    pub fn new(effect: Effect) -> Self {
        Self {
            effect,
            how_much: None,
            on: Vec::new(),
            not_on: Vec::new(),
            only_on: Vec::new(),
            colours: BTreeMap::new(),
            paints: BTreeMap::new(),
            brushed: None,
        }
    }

    fn moves(&self) -> bool {
        !(self.on.is_empty() && self.not_on.is_empty() && self.only_on.is_empty())
    }

    fn check(&self) -> Result<(), String> {
        let name = self.effect.name();
        let all = self.effect.steps();
        let steps = self.colours.keys().chain(self.paints.keys());
        for step in steps.clone() {
            if !all.contains(step) {
                return Err(format!(
                    "{name} has no step {}. Its steps: {}",
                    step.name(),
                    step_names(all)
                ));
            }
        }
        if let Some(step) = self.colours.keys().find(|s| self.paints.contains_key(s)) {
            return Err(format!(
                "{name}: {} has both a colour and a paint. Give one of them",
                step.name()
            ));
        }
        if self.colours.get(&Step::Metal).is_some_and(|c| !c.is_null()) {
            return Err(format!(
                "{name}: metal is a metallic paint that is used as it is. Give it in paints"
            ));
        }
        if !self.only_on.is_empty() && !(self.on.is_empty() && self.not_on.is_empty()) {
            return Err(format!("{name}: give either only_on, or on and not_on"));
        }
        Ok(())
    }
}

/// What changes of effects are worked out from.
pub(super) struct World<'a, M> {
    pub mixer: &'a M,
    pub shelf: &'a Shelf<'a>,
    pub stored: &'a Stored,
    /// Former and new names of areas.
    pub renamed: &'a [(String, String)],
}

/// Steps of effects that are removed.
pub(super) fn removed(project: &Project, change: &Replan) -> Result<Vec<StepAt>, String> {
    let mut done = Vec::new();
    for effect in &change.remove_effects {
        if change.effects.iter().any(|e| e.effect == *effect) {
            return Err(format!(
                "{} is in both effects and remove_effects",
                effect.name()
            ));
        }
        let own = &project.effects[project.effect(*effect)?];
        let steps = own.steps.iter().filter(|s| s.done);
        done.extend(steps.map(|s| at(*effect, s.step)));
    }
    Ok(done)
}

fn at(effect: Effect, step: Step) -> StepAt {
    StepAt {
        of: Owner::Effect(effect),
        step,
    }
}

impl<M: PigmentMixer> World<'_, M> {
    fn size(&self, own: &ProjectPicture, pictures: &Pictures) -> Option<(u32, u32)> {
        let opened = pictures.list.iter().find(|p| p.id == own.id);
        let opened = opened.and_then(|p| p.picture.as_ref().ok());
        opened.map_or_else(
            || self.stored.picture_size(own),
            |p| Some(p.image().dimensions()),
        )
    }

    /// `project` has the changed areas already.
    pub fn apply(
        &self,
        project: &mut Project,
        change: &Replan,
        pictures: &mut Pictures,
        open: Open<'_>,
        changes: &mut Vec<StepChange>,
    ) -> Result<Vec<PointPicture>, String> {
        for effect in &change.remove_effects {
            let index = project.effect(*effect)?;
            let gone = project.effects.remove(index);
            for step in &gone.steps {
                let of = Owner::Effect(*effect);
                let (before, none) = (Some(step), None);
                combine_step(self.mixer, self.shelf, &of, (before, none), true, changes);
            }
        }
        let mut seen = HashSet::new();
        let mut points = Vec::new();
        for own in &change.effects {
            own.check()?;
            if !seen.insert(own.effect) {
                return Err(format!(
                    "{} is in effects twice. Put its changes together",
                    own.effect.name()
                ));
            }
        }
        let mut list: Vec<&EffectChange> = change.effects.iter().collect();
        list.sort_by_key(|e| e.effect);
        let size = |own: &ProjectPicture| self.size(own, pictures);
        let plan = project.view(self.mixer, self.shelf, &[]).plan;
        let mut wishes = Vec::new();
        for own in list {
            self.place(project, &plan, own, size)?;
            wishes.extend(Wish::all(own));
        }
        points.extend(read_wishes(&mut wishes, pictures, open)?);
        // Read again, because points may have added pictures.
        let size = |own: &ProjectPicture| self.size(own, pictures);
        for index in 0..project.effects.len() {
            let own = &project.effects[index];
            let wanted = |step: Step| {
                let mut wishes = wishes.iter();
                wishes.find(|w| w.effect == own.effect && w.step == step)
            };
            let again = change.use_shelf && own.steps.iter().any(|s| !s.done);
            let has_metal = own.effect == Effect::Chips && project.lies(&plan, own, size).on_metal;
            let mut steps = Vec::new();
            for step in own.effect.steps() {
                let old = own.steps.iter().find(|s| s.step == *step);
                let asks = wanted(*step);
                let goes = *step == Step::Metal && !has_metal;
                let settled = old.is_some() && asks.is_none() && !again && !goes;
                if settled {
                    steps.extend(old.cloned());
                    continue;
                }
                let new = match (goes, asks) {
                    (true, _) => None,
                    (_, Some(wish)) if wish.is_chosen() => Some(self.given(wish)?),
                    (_, wish) => {
                        let old = old.filter(|_| wish.is_none());
                        self.usual(project, &plan, own, *step, old)?
                    }
                };
                let of = Owner::Effect(own.effect);
                let pair = (old, new);
                steps.extend(combine_step(
                    self.mixer, self.shelf, &of, pair, false, changes,
                ));
            }
            project.effects[index].steps = steps;
        }
        Ok(points)
    }

    /// Writes down how much there is and where, and adds the effect if it is new.
    fn place(
        &self,
        project: &mut Project,
        plan: &PaintPlan,
        change: &EffectChange,
        size: impl Fn(&ProjectPicture) -> Option<(u32, u32)>,
    ) -> Result<(), String> {
        let effect = change.effect;
        let name = effect.name();
        let is_outlined = project.outlined_pictures().next().is_some();
        if !is_outlined {
            return Err(format!(
                "{name}: an effect needs something to lie on. First outline at least one area and give it a colour"
            ));
        }
        let old = project.effects.iter().find(|e| e.effect == effect);
        let has_places = change.brushed.is_some() || !change.on.is_empty();
        if old.is_none() && !has_places && change.only_on.is_empty() {
            return Err(format!(
                "{name} is new, so say where it goes in on: areas, shapes or strokes"
            ));
        }
        let mut places = old.map(|e| e.places.clone()).unwrap_or_default();
        if let Some(brushed) = &change.brushed {
            places.clone_from(brushed);
        }
        let only = self.strokes(project, name, &change.only_on, false)?;
        places.retain(|own| !only.iter().any(|new| same_name(&new.picture, &own.picture)));
        let added = self.strokes(project, name, &change.on, false)?;
        let taken = self.strokes(project, name, &change.not_on, true)?;
        for new in only.into_iter().chain(added).chain(taken) {
            let known = places
                .iter_mut()
                .find(|own| same_name(&own.picture, &new.picture));
            match known {
                Some(own) => own.strokes.extend(new.strokes),
                None => places.push(new),
            }
        }
        places.retain(|own| adds_any(&own.strokes) && leaves_any(&own.strokes));
        if places.is_empty() {
            return Err(format!(
                "nothing of {name} is left then. To remove it, use remove_effects"
            ));
        }
        let order = |own: &Brushed| {
            let mut pictures = project.pictures.iter();
            pictures.position(|p| same_name(&p.label, &own.picture))
        };
        places.sort_by_key(order);
        let new = ProjectEffect {
            effect,
            how_much: change
                .how_much
                .or(old.map(|e| e.how_much))
                .unwrap_or_default(),
            places,
            steps: old.map(|e| e.steps.clone()).unwrap_or_default(),
        };
        if change.moves() {
            check_lies(project, &new, &project.lies(plan, &new, size))?;
        }
        match project.effect(effect) {
            Ok(index) => project.effects[index] = new,
            Err(_) => {
                project.effects.push(new);
                project.effects.sort_by_key(|e| e.effect);
            }
        }
        Ok(())
    }

    /// Strokes from places, by picture.
    fn strokes(
        &self,
        project: &Project,
        name: &str,
        spots: &[Spots],
        erases: bool,
    ) -> Result<Vec<Brushed>, String> {
        let mut all: Vec<Brushed> = Vec::new();
        for spot in spots {
            if spot.areas.is_empty() && spot.shapes.is_empty() && spot.strokes.is_empty() {
                return Err(format!(
                    "{name}: a place needs areas (names), shapes (outlines) or strokes (points)"
                ));
            }
            let label = spot.picture.as_deref().map(|l| project.find_picture(l));
            let label = label.transpose()?.map(|p| p.label.as_str());
            let mut add = |picture: &str, stroke: Result<Stroke, String>| {
                let stroke = stroke.map_err(|e| format!("{name}: {e}"))?;
                let index = all.iter().position(|b| b.picture == picture);
                let index = index.unwrap_or_else(|| {
                    all.push(Brushed {
                        picture: picture.to_owned(),
                        strokes: Vec::new(),
                    });
                    all.len() - 1
                });
                all[index].strokes.push(stroke);
                Ok::<(), String>(())
            };
            for area in &spot.areas {
                let new = self.renamed.iter().find(|(old, _)| same_name(old, area));
                let own = &project.areas[project.area(new.map_or(area, |(_, new)| new))?];
                let input = &own.input;
                let Some(at) = input
                    .picture
                    .as_deref()
                    .filter(|_| !input.outlines.is_empty())
                else {
                    return Err(format!(
                        "{name}: {} is not outlined, so give shapes or strokes instead",
                        own.name()
                    ));
                };
                if let Some(label) = label.filter(|label| !same_name(label, at)) {
                    return Err(format!(
                        "{name}: {} is outlined in the picture {at}, not in {label}",
                        own.name()
                    ));
                }
                for outline in &input.outlines {
                    add(at, Stroke::shape(outline, erases))?;
                }
            }
            if spot.shapes.is_empty() && spot.strokes.is_empty() {
                continue;
            }
            let label = match (label, project.pictures.as_slice()) {
                (Some(label), _) => label,
                (None, [only]) => &only.label,
                (None, all) => {
                    let labels: Vec<_> = all.iter().map(|p| p.label.as_str()).collect();
                    return Err(format!(
                        "{name}: give the picture of the shapes and strokes. The pictures: {}",
                        labels.join(", ")
                    ));
                }
            };
            for outline in &spot.shapes {
                add(label, Stroke::shape(outline, erases))?;
            }
            for line in &spot.strokes {
                let radius = line.radius.unwrap_or(USUAL_RADIUS);
                add(label, Stroke::line(&line.points, radius, erases))?;
            }
        }
        Ok(all)
    }

    /// A step with the colour or paint that someone chose.
    fn given(&self, wish: &Wish) -> Result<ProjectStep, String> {
        let plan = crate::plan::plan_in(
            self.mixer,
            self.shelf.paints,
            std::slice::from_ref(&wish.area),
            &Pictures::default(),
        )?;
        let mut step = ProjectStep::of(&plan.areas[0].steps[0]);
        step.step = wish.step;
        if let Some(paint) = &step.paint {
            let known = self.shelf.find(paint).lab();
            let usual = usual_colour(wish.effect, wish.step);
            step.original_colour = known.or(usual).map(crate::project::saved_colour);
        }
        Ok(step)
    }

    /// A step as it usually is. An old one keeps its own colour.
    fn usual(
        &self,
        project: &Project,
        plan: &PaintPlan,
        own: &ProjectEffect,
        step: Step,
        old: Option<&ProjectStep>,
    ) -> Result<Option<ProjectStep>, String> {
        if let Some(old) = old.filter(|old| old.source != Source::Usual) {
            let given = match (&old.paint, &old.original_colour) {
                (Some(paint), _) => Wish::paint(own.effect, step, paint.to_ref()),
                (None, Some(colour)) => {
                    let colour = serde_json::to_value(colour).unwrap_or_default();
                    Wish::colour(own.effect, step, colour)
                }
                (None, None) => return Ok(Some(old.clone())),
            };
            return self.given(&given).map(Some);
        }
        if step == Step::Metal {
            let metal = bare_metal(self.shelf.paints);
            return Ok(metal.map(|paint| ProjectStep::as_it_is(step, paint)));
        }
        let saved = old.and_then(|o| o.original_colour.as_ref());
        let glaze = || {
            own.places.iter().find_map(|here| {
                let name = project.glazed(plan, &here.picture, &here.strokes)?;
                let area = plan.areas.iter().find(|a| a.name == name)?;
                Some(glaze_over(area.base_colour()?))
            })
        };
        let colour = saved
            .map(crate::colour::Colour::lab)
            .or_else(|| usual_colour(own.effect, step))
            .or_else(glaze);
        // A glaze whose areas have no known colour.
        let Some(colour) = colour else {
            return Err(format!(
                "the colour of a {} is worked out from that of an area, but none below it is known. Give colours.main",
                own.effect.name()
            ));
        };
        let owned = self.shelf.paints.iter().filter(|p| p.owned && p.mixable);
        let owned: Vec<_> = owned.filter_map(|p| Some((p, p.lab()?))).collect();
        let colours: Vec<Lab> = owned.iter().map(|(_, lab)| *lab).collect();
        if let Some(near) = simplest_near(self.mixer, &colours, colour, NEAR_USUAL) {
            let paints = near.ingredients.iter();
            let recipe = crate::advice::Recipe {
                ingredients: paints
                    .map(|(index, drops)| crate::advice::Ingredient {
                        paint: owned[*index].0.clone(),
                        drops: *drops,
                    })
                    .collect(),
                predicted: near.predicted,
                delta_e: 0.0,
            };
            return Ok(Some(ProjectStep::usual(step, colour, &recipe)));
        }
        let value = serde_json::to_value(crate::project::saved_colour(colour)).unwrap_or_default();
        let mut step = self.given(&Wish::colour(own.effect, step, value))?;
        step.source = Source::Usual;
        Ok(Some(step))
    }
}

fn usual_colour(effect: Effect, step: Step) -> Option<Lab> {
    match step {
        Step::Metal => Some(BARE_METAL.lab()),
        _ => effect.usual_colour(step),
    }
}

/// The owned metallic that is the nearest to bare metal and has no colour of its own.
pub(super) fn bare_metal(paints: &[ResolvedPaint]) -> Option<&ResolvedPaint> {
    let metallics = paints
        .iter()
        .filter(|p| p.owned && p.product_type == ProductType::Metallic);
    let plain = metallics.filter_map(|p| {
        let lab = p.lab()?;
        let chroma = lab.a.hypot(lab.b);
        (chroma < COLOURED_METAL).then(|| (p, delta_e(BARE_METAL.lab(), lab)))
    });
    let nearest = plain.min_by(|a, b| a.1.total_cmp(&b.1));
    nearest.map(|(paint, _)| paint)
}

fn check_lies(project: &Project, own: &ProjectEffect, lies: &Lies) -> Result<(), String> {
    let name = own.effect.name();
    if !lies.on.is_empty() {
        return Ok(());
    }
    if !lies.skipped.is_empty() {
        let reasons = lies.skipped.iter();
        let reasons: Vec<_> = reasons
            .map(|(area, reason)| reason.sentence(own.effect, area))
            .collect();
        return Err(format!("{}. Nothing was changed", reasons.join("\n")));
    }
    let here = own.places.iter().map(|here| {
        let areas = project.areas_in(&here.picture);
        let areas = if areas.is_empty() {
            "none".into()
        } else {
            areas.join(", ")
        };
        format!("{}: {areas}", here.picture)
    });
    Err(format!(
        "{name}: these places are outside of every area. The areas in each picture: {}. Nothing was changed",
        here.collect::<Vec<_>>().join("; ")
    ))
}

/// A step that someone gives a colour or a paint, or takes them away from.
struct Wish {
    effect: Effect,
    step: Step,
    /// With the colour or paint as its base, because areas can read both already.
    area: PlanArea,
}

impl Wish {
    fn of(effect: Effect, step: Step) -> Self {
        let area = PlanArea {
            name: format!("{} {}", effect.name(), step.name()),
            steps: Some(vec![Step::Base]),
            ..PlanArea::default()
        };
        Self { effect, step, area }
    }

    fn colour(effect: Effect, step: Step, colour: Value) -> Self {
        let mut wish = Self::of(effect, step);
        wish.area.colours.base = Some(colour).filter(|c| !c.is_null());
        wish
    }

    fn paint(effect: Effect, step: Step, paint: PaintRef) -> Self {
        let mut wish = Self::of(effect, step);
        wish.area.paint = Some(paint);
        wish
    }

    fn all(change: &EffectChange) -> Vec<Self> {
        let effect = change.effect;
        let colours = change.colours.iter();
        let colours = colours.map(|(step, c)| Self::colour(effect, *step, c.clone()));
        let paints = change.paints.iter().map(|(step, paint)| match paint {
            Some(paint) => Self::paint(effect, *step, paint.clone()),
            None => Self::of(effect, *step),
        });
        colours.chain(paints).collect()
    }

    fn is_chosen(&self) -> bool {
        self.area.paint.is_some() || self.area.colours.base.is_some()
    }
}

/// Reads colours that are given as places in a picture.
fn read_wishes(
    wishes: &mut [Wish],
    pictures: &mut Pictures,
    open: Open<'_>,
) -> Result<Vec<PointPicture>, String> {
    let mut areas: Vec<_> = wishes.iter().map(|w| w.area.clone()).collect();
    let points = read_points(&mut areas, pictures, open)?;
    for (wish, area) in wishes.iter_mut().zip(areas) {
        wish.area = area;
    }
    Ok(points)
}
