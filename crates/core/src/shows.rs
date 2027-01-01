//! Where the effects of a project show: on which areas, and why not on others.

use serde::Serialize;

use crate::{
    colour::{Lab, delta_e},
    effects::{Effect, Made, Unsuited, glaze_over},
    ground::below,
    plan::{AreaPlan, EffectPlan, PaintPlan, Step},
    project::{Project, ProjectArea, ProjectEffect, ProjectPicture},
    reference::{Outline, STEP_LIMIT, each_pixel},
    strokes::{Cover, Stroke, bounds},
    weathering::{Layer, Shows},
};

/// What lies below the strokes of an effect, as names of areas in the order of the project.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lies {
    pub on: Vec<String>,
    pub skipped: Vec<(String, Unsuited)>,
    /// Some of it lies on metal.
    pub on_metal: bool,
    /// Its first colour is nearly that of every area it lies on.
    pub hardly_differs: bool,
}

/// An area counts only if at least this share of it lies below strokes, or this many of about half
/// a million pixels.
const LEAST_SHARE: f64 = 0.01;
const LEAST_PIXELS: usize = 30;

impl ProjectPicture {
    /// How far from above the model is seen, in degrees.
    pub fn above(&self) -> f64 {
        self.model.as_ref().map_or(0.0, |m| m.turn[1])
    }
}

fn plan_of<'a>(plan: &'a PaintPlan, name: &str) -> Option<&'a AreaPlan> {
    plan.areas.iter().find(|p| p.name == name)
}

fn made(area: &ProjectArea, plan: &PaintPlan) -> Made {
    let own = plan_of(plan, area.name());
    own.map_or_else(Made::default, |own| Made::of(area.input.material, own))
}

/// The colours of an effect as it is planned, or else the usual ones.
fn colours(
    effect: Effect,
    planned: Option<&EffectPlan>,
    glaze: impl FnOnce() -> Option<Lab>,
) -> [Option<Lab>; 2] {
    let of = |step: Step| {
        let own = planned.and_then(|p| p.steps.iter().find(|s| s.step == step));
        match own {
            Some(own) => own.planned_colour.or(own.original_colour),
            // It was left out, because there is no paint for it.
            None if planned.is_some() => None,
            None if step == Step::Metal => Some(crate::effects::BARE_METAL.lab()),
            None => effect.usual_colour(step),
        }
    };
    let mut steps = effect.steps().iter();
    let first = steps.next().and_then(|s| of(*s)).or_else(glaze);
    [first, steps.next().and_then(|s| of(*s))]
}

impl Project {
    fn outlined(&self, label: &str) -> Vec<&ProjectArea> {
        let here = self.areas_in(label);
        let areas = self.areas.iter();
        areas.filter(|a| here.contains(&a.input.name)).collect()
    }

    /// Whether an effect shows on each area that `coats` has for this picture.
    fn shows(&self, plan: &PaintPlan, label: &str, effect: Effect) -> Vec<Shows> {
        let areas = self.outlined(label).into_iter();
        let painted =
            areas.filter(|a| plan_of(plan, a.name()).is_some_and(|p| p.tones().is_some()));
        painted
            .map(|area| {
                let made = made(area, plan);
                match effect.unsuited(made) {
                    Some(_) => Shows::No,
                    None if made.is_metal() => Shows::OnMetal,
                    None => Shows::Yes,
                }
            })
            .collect()
    }

    fn layer(
        &self,
        plan: &PaintPlan,
        label: &str,
        effect: Effect,
        strokes: Option<&[Stroke]>,
    ) -> Option<Layer> {
        let own = self.effects.iter().find(|e| e.effect == effect);
        let planned = plan.effects.iter().find(|p| p.effect == effect);
        // Only if it is not planned, because counting what lies below takes its time.
        let glaze = || {
            if effect != Effect::Glaze {
                return None;
            }
            let areas = self.outlined(label);
            let base = self.largest(plan, &areas, effect, strokes)?;
            Some(glaze_over(plan_of(plan, base)?.base_colour()?))
        };
        let [colour, second] = colours(effect, planned, glaze);
        Some(Layer {
            effect,
            how_much: own.map(|e| e.how_much).unwrap_or_default(),
            colour: colour?,
            second,
            shows: self.shows(plan, label, effect),
            strokes: strokes.map(<[_]>::to_vec),
        })
    }

    /// The effects in this picture, on the areas that `coats` has.
    pub fn layers(&self, plan: &PaintPlan, label: &str) -> Vec<Layer> {
        let here = self.effects.iter().filter_map(|own| {
            let strokes = own.strokes(label);
            if strokes.is_empty() {
                return None;
            }
            self.layer(plan, label, own.effect, Some(strokes))
        });
        here.collect()
    }

    /// An effect as if it was brushed on the whole picture. `None` if it suits nothing there.
    pub fn layer_everywhere(&self, plan: &PaintPlan, label: &str, effect: Effect) -> Option<Layer> {
        let layer = self.layer(plan, label, effect, None)?;
        layer.shows.iter().any(|s| *s != Shows::No).then_some(layer)
    }

    /// The area that an effect suits and that has the most below the strokes.
    fn largest<'a>(
        &self,
        plan: &PaintPlan,
        areas: &[&'a ProjectArea],
        effect: Effect,
        strokes: Option<&[Stroke]>,
    ) -> Option<&'a str> {
        let outlines: Vec<_> = areas.iter().map(|a| a.input.outlines.as_slice()).collect();
        let whole = [Stroke::whole()];
        let counts = below(&outlines, strokes.unwrap_or(&whole), SQUARE);
        let counted = areas.iter().zip(counts);
        let suited = counted.filter(|(a, _)| effect.unsuited(made(a, plan)).is_none());
        let most = suited.filter(|(_, n)| *n > 0).max_by_key(|(_, n)| *n);
        most.map(|(a, _)| a.name())
    }

    /// The area whose colour decides that of a glaze: the one with the most below the first stroke
    /// that lies on a bright one.
    pub fn glazed(&self, plan: &PaintPlan, label: &str, strokes: &[Stroke]) -> Option<&str> {
        let areas = self.outlined(label);
        let first = (1..=strokes.len())
            .find_map(|n| self.largest(plan, &areas, Effect::Glaze, Some(&strokes[..n])));
        first.and_then(|name| areas.iter().map(|a| a.name()).find(|own| *own == name))
    }

    /// What lies below strokes in this picture, whose size is needed for their thickness.
    pub fn below(
        &self,
        plan: &PaintPlan,
        label: &str,
        effect: Effect,
        strokes: &[Stroke],
        size: (u32, u32),
    ) -> Lies {
        let areas = self.outlined(label);
        let outlines: Vec<&[Outline]> = areas.iter().map(|a| a.input.outlines.as_slice()).collect();
        let whole = below(&outlines, &[Stroke::whole()], size);
        let counts = below(&outlines, strokes, size);
        let mut lies = Lies::default();
        for ((area, count), all) in areas.iter().zip(counts).zip(whole) {
            let least = LEAST_PIXELS.min((all as f64 * LEAST_SHARE) as usize).max(1);
            if count < least {
                continue;
            }
            let made = made(area, plan);
            match effect.unsuited(made) {
                None => {
                    lies.on.push(area.name().to_owned());
                    lies.on_metal |= made.is_metal();
                }
                Some(reason) => lies.skipped.push((area.name().to_owned(), reason)),
            }
        }
        lies
    }

    /// The highlights of an area that are not painted everywhere. `size` gives that of a picture.
    pub fn in_places(
        &self,
        area: &ProjectArea,
        size: impl Fn(&ProjectPicture) -> Option<(u32, u32)>,
    ) -> Vec<(Step, Spread)> {
        let picture = area.input.picture.as_deref();
        let picture = picture.and_then(|label| self.find_picture(label).ok());
        let size = || picture.and_then(&size).unwrap_or(SQUARE);
        let steps = area.steps.iter().map(|s| s.step);
        let steps = steps.filter(|s| !area.leave_out.of(*s).is_empty());
        let spread = steps.map(|step| {
            let spread = Spread::of(&area.input.outlines, area.leave_out.of(step), size());
            (step, spread)
        });
        spread.filter(|(_, s)| *s != Spread::Everywhere).collect()
    }

    /// The same for everything that was brushed on. `size` gives that of a picture.
    pub fn lies(
        &self,
        plan: &PaintPlan,
        own: &ProjectEffect,
        size: impl Fn(&ProjectPicture) -> Option<(u32, u32)>,
    ) -> Lies {
        let mut all = Lies::default();
        for here in &own.places {
            let Ok(picture) = self.find_picture(&here.picture) else {
                continue;
            };
            // Without its size, strokes are as thick as in a square.
            let size = size(picture).unwrap_or(SQUARE);
            let lies = self.below(plan, &here.picture, own.effect, &here.strokes, size);
            all.on.extend(lies.on);
            all.skipped.extend(lies.skipped);
            all.on_metal |= lies.on_metal;
        }
        let planned = plan.effects.iter().find(|p| p.effect == own.effect);
        let colour = planned.and_then(|p| p.steps.first()?.planned_colour);
        let is_alike = |name: &String| {
            let base = plan_of(plan, name).and_then(AreaPlan::base_colour);
            base.zip(colour)
                .is_some_and(|(a, b)| delta_e(a, b) < STEP_LIMIT)
        };
        all.hardly_differs = !all.on.is_empty() && all.on.iter().all(is_alike);
        all
    }
}

/// Where a highlight of an area is painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Spread {
    Everywhere,
    InPlaces,
    Nowhere,
}

impl Spread {
    /// `left_out` has the strokes without the highlight, in a picture of this size.
    pub fn of(outlines: &[Outline], left_out: &[Stroke], size: (u32, u32)) -> Self {
        let cover = Cover::of(left_out, size, bounds(left_out, size));
        let (mut with, mut without) = (false, false);
        each_pixel(outlines, size, |at| {
            let (x, y) = (at as u32 % size.0, at as u32 / size.0);
            let is_left_out = cover.at(x, y) >= 0.5;
            with |= !is_left_out;
            without |= is_left_out;
        });
        match (with, without) {
            (_, false) => Self::Everywhere,
            (true, true) => Self::InPlaces,
            (false, true) => Self::Nowhere,
        }
    }
}

const SQUARE: (u32, u32) = (1000, 1000);
