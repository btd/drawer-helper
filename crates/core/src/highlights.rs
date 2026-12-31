//! Which highlights an area gets, and their colours. All values that decide this are here.

use crate::{
    colour::{Lab, delta_e, fits_screen},
    plan::{Step, Tones},
    reference::STEP_LIMIT,
};

/// How much darker than the base a worked-out shadow is.
const SHADOW_BELOW: f64 = 15.0;
/// How much lighter than the base each highlight is at least.
const LAYERS_ABOVE: f64 = 15.0;
const DRY_BRUSH_ABOVE: f64 = 20.0;
const EDGES_ABOVE: f64 = 28.0;
/// How much lighter it is at least than any step before it.
const ABOVE_STEP: f64 = 6.0;

pub(crate) fn with_chroma(colour: Lab, share: f64) -> Lab {
    Lab::new(colour.l, colour.a * share, colour.b * share)
}

/// The base with another lightness, as vivid as a screen can show it.
fn with_lightness(base: Lab, lightness: f64) -> Option<Lab> {
    let moved = Lab::new(lightness, base.a, base.b);
    let versions = (0..=20).map(|n| with_chroma(moved, 1.0 - f64::from(n) / 20.0));
    versions.into_iter().find(|c| fits_screen(*c))
}

/// The colour of a step that has none yet. `lightest` is the lightest of the base and the highlights
/// before it. `None` if the step cannot be told apart from what is there.
pub(crate) fn worked_out(base: Lab, lightest: Lab, step: Step) -> Option<Lab> {
    let above = match step {
        Step::Base => return None,
        Step::Shadow => {
            let colour = with_lightness(base, (base.l - SHADOW_BELOW).max(0.0))?;
            return (delta_e(base, colour) >= STEP_LIMIT).then_some(colour);
        }
        Step::Highlight => LAYERS_ABOVE,
        Step::DryBrush => DRY_BRUSH_ABOVE,
        Step::Edges => EDGES_ABOVE,
    };
    let mut lightness = (base.l + above).max(lightest.l + ABOVE_STEP).min(100.0);
    loop {
        let colour = with_lightness(base, lightness)?;
        if delta_e(lightest, colour) >= STEP_LIMIT && colour.l > lightest.l {
            return Some(colour);
        }
        // The same difference in lightness is seen less in a dark colour and in a light one.
        if lightness >= 100.0 {
            return None;
        }
        lightness = (lightness + 1.0).min(100.0);
    }
}

/// The colours of an area with these steps, before recipes are searched. `known` has those that are
/// known, and the others are worked out. Also names the steps that would not show.
pub fn wanted(known: Tones, steps: &[Step]) -> (Tones, Vec<Step>) {
    let mut tones = Tones::plain(known.base);
    let mut not_visible = Vec::new();
    let mut lightest = known.base;
    for step in Step::ALL {
        if step == Step::Base || !steps.contains(&step) {
            continue;
        }
        let colour = known
            .of(step)
            .or_else(|| worked_out(known.base, lightest, step));
        tones.set(step, colour);
        match colour {
            Some(colour) if step.is_highlight() && colour.l > lightest.l => lightest = colour,
            Some(_) => {}
            None => not_visible.push(step),
        }
    }
    (tones, not_visible)
}

/// What an area can get, to choose from.
#[derive(Clone, Debug, PartialEq)]
pub struct Choices {
    /// With all highlights that would show.
    pub tones: Tones,
    /// Highlights that cannot be told apart from what is there before them.
    pub not_visible: Vec<Step>,
}

impl Choices {
    /// `known` has the colours of the area that are measured, given or planned.
    pub fn of(known: Tones) -> Self {
        let (tones, mut not_visible) = wanted(known, &Step::ALL);
        not_visible.retain(|step| step.is_highlight());
        Self { tones, not_visible }
    }
}
