//! Which highlights an area gets, and their colours. All values that decide this are here.

use serde::Serialize;

use crate::{
    colour::{Lab, delta_e, fits_screen},
    model::Shape,
    plan::{Size, Step, Surface, Tones},
    reference::{Outline, STEP_LIMIT, each_pixel},
    relief::Seen,
};

/// Areas with a smaller share of the miniature are small.
const SMALL_SHARE: f64 = 0.05;
/// The same in a picture of a 3D model, whose smaller parts are still clear enough for highlights.
const SMALL_SHARE_OF_MODEL: f64 = 0.015;
/// Shares that were given as decimal fractions are rounded.
pub(crate) const ROUNDING: f64 = 1e-9;

// How a surface is recognised. A bend is the difference between the directions of the surface on
// both sides of a place. Distances are pixels at zoom 1.
/// Every so many pixels are looked at.
const EVERY: usize = 3;
/// Places that are seen almost from the side say nothing.
const LEAST_FRONT: f32 = 0.25;
/// Distance, and the bend above which a place is sharp.
const SHARP: (f32, f32) = (2.0, 0.45);
/// Distance, and the bend above which a place is bent, or below which it is hollow.
const BENT: (f32, f32) = (8.0, 0.35);
/// The largest of these distances that fits on a part, and the bend below which a place is even.
const EVEN: ([f32; 5], f32) = ([70.0, 40.0, 24.0, 12.0, 6.0], 0.10);
/// With hard edges, more places are bent than this share, and this part of them is sharp.
const HARD_EDGES: (f64, f64) = (0.003, 0.10);
/// Share of hollow places of a textured surface, without and with hard edges.
const TEXTURED: [f64; 2] = [0.06, 0.30];
const FLAT: f64 = 0.50;

/// How much darker than the base a worked-out shadow is.
const SHADOW_BELOW: f64 = 15.0;
/// Chroma goes down with lightness plus this, as in CIELAB for the same surface in less light.
const SHADOW_CHROMA: f64 = 16.0;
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
            let lightness = (base.l - SHADOW_BELOW).max(0.0);
            let share = (lightness + SHADOW_CHROMA) / (base.l + SHADOW_CHROMA);
            let colour = with_lightness(with_chroma(base, share), lightness)?;
            return (delta_e(base, colour) >= STEP_LIMIT).then_some(colour);
        }
        Step::Highlight => LAYERS_ABOVE,
        Step::DryBrush => DRY_BRUSH_ABOVE,
        Step::Edges => EDGES_ABOVE,
        Step::Main | Step::Dark | Step::Metal | Step::Light => return None,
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

/// What the shape says about an area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    pub surface: Surface,
    pub has_hard_edges: bool,
    /// The part of the model that it covers, as at zoom 1.
    pub share: f64,
}

impl Found {
    /// `None` if nothing of the model is inside the outlines.
    pub fn of(shape: &Shape, zoom: f64, outlines: &[Outline]) -> Option<Self> {
        let (width, height) = (shape.width, shape.height);
        let seen = Seen { shape, zoom };
        let mut own = vec![false; width * height];
        each_pixel(outlines, (width as u32, height as u32), |at| own[at] = true);
        // The groove beside an area is not part of it.
        let is_within = |x: usize, y: usize| {
            let mut around = seen.around(x, y, BENT.0);
            around.all(|at| at.is_some_and(|at| own[at]))
        };
        let (mut pixels, mut looked_at, mut within) = (0, 0, 0);
        let (mut sharp, mut bent, mut hollow, mut even) = (0, 0, 0, 0);
        each_pixel(outlines, (width as u32, height as u32), |at| {
            if shape.depths[at].is_none() {
                return;
            }
            pixels += 1;
            let (x, y) = (at % width, at / width);
            let is_seen = shape.normals[at][2] >= LEAST_FRONT;
            if x % EVERY != 0 || y % EVERY != 0 || !is_seen {
                return;
            }
            looked_at += 1;
            let bend = |distance| seen.bend(x, y, distance).map(|b| b.most);
            let near = bend(BENT.0).unwrap_or(0.0);
            sharp += usize::from(bend(SHARP.0).is_some_and(|b| b > SHARP.1));
            bent += usize::from(near > BENT.1);
            if is_within(x, y) {
                within += 1;
                hollow += usize::from(near < -BENT.1);
            }
            let wide = EVEN.0.into_iter().find_map(bend);
            even += usize::from(wide.is_some_and(|b| b.abs() < EVEN.1));
        });
        if looked_at == 0 {
            return None;
        }
        let share = |count: usize| count as f64 / looked_at as f64;
        let hollow = hollow as f64 / within.max(1) as f64;
        let has_hard_edges =
            share(bent) > HARD_EDGES.0 && sharp as f64 >= HARD_EDGES.1 * bent as f64;
        let surface = if hollow >= TEXTURED[usize::from(has_hard_edges)] {
            Surface::Textured
        } else if share(even) > FLAT {
            Surface::Flat
        } else if has_hard_edges {
            Surface::HardEdges
        } else {
            Surface::Round
        };
        let model = shape.depths.iter().flatten().count();
        Some(Self {
            surface,
            has_hard_edges,
            share: f64::from(pixels) / model as f64 / (zoom * zoom),
        })
    }
}

/// The part of all outlined areas of a picture that one of them covers. `None` if it covers nothing.
pub fn share_in(size: (u32, u32), own: &[Outline], others: &[Vec<Outline>]) -> Option<f64> {
    let mut covered = vec![false; size.0 as usize * size.1 as usize];
    let mut count = |outlines: &[Outline]| {
        let mut new = 0_u32;
        each_pixel(outlines, size, |at| {
            new += u32::from(!std::mem::replace(&mut covered[at], true));
        });
        new
    };
    let own = count(own);
    let others: u32 = others.iter().map(|o| count(o)).sum();
    (own > 0).then(|| f64::from(own) / f64::from(own + others))
}

/// Why these highlights are suggested.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    /// It shines by itself.
    SpecialPaint,
    Small,
    Textured,
    HardEdges,
    Flat,
    Round,
    NotKnown,
}

/// What suits an area.
#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub size: Size,
    /// What the agent said, or what was found.
    pub surface: Option<Surface>,
    pub reason: Reason,
    pub suggested: Vec<Step>,
    /// The others are shown when the user asks for them.
    pub offered: Vec<Step>,
}

impl Suggestion {
    /// With the shadow, which comes with the first highlight.
    pub fn steps(&self) -> Vec<Step> {
        let shadow = (!self.suggested.is_empty()).then_some(Step::Shadow);
        shadow.into_iter().chain(self.suggested.clone()).collect()
    }

    /// `share` is that of the miniature, if it is known. `said` is what the agent says about the
    /// surface, and wins.
    pub fn of(
        is_special: bool,
        share: Option<f64>,
        said: Option<Surface>,
        found: Option<Found>,
    ) -> Self {
        const LAYERS: Step = Step::Highlight;
        const DRY: Step = Step::DryBrush;
        const EDGES: Step = Step::Edges;
        let share = share.or(found.map(|f| f.share));
        let limit = match found {
            Some(_) => SMALL_SHARE_OF_MODEL,
            None => SMALL_SHARE,
        };
        let is_small = share.is_some_and(|s| s < limit - ROUNDING);
        let surface = said.or(found.map(|f| f.surface));
        // Plates that someone calls flat have edges.
        let has_edges = said.is_some() || found.is_some_and(|f| f.has_hard_edges);
        let is_textured = surface == Some(Surface::Textured);
        let (reason, suggested, offered): (_, &[Step], &[Step]) = match surface {
            _ if is_special => (Reason::SpecialPaint, &[], &[]),
            _ if is_small && !is_textured => (Reason::Small, &[], &[]),
            Some(Surface::Textured) => (Reason::Textured, &[DRY], &[LAYERS, DRY]),
            Some(Surface::HardEdges) => (Reason::HardEdges, &[EDGES], &Step::HIGHLIGHTS),
            Some(Surface::Flat) if has_edges => (Reason::Flat, &[EDGES], &[LAYERS, EDGES]),
            Some(Surface::Flat) => (Reason::Flat, &[], &[LAYERS, EDGES]),
            Some(Surface::Round) => (Reason::Round, &[LAYERS], &[LAYERS, EDGES]),
            None => (Reason::NotKnown, &[LAYERS], &Step::HIGHLIGHTS),
        };
        Self {
            size: if is_small { Size::Small } else { Size::Normal },
            surface,
            reason,
            suggested: suggested.to_vec(),
            offered: offered.to_vec(),
        }
    }
}

/// The shadow and the highlights of an area in its colours, to choose from.
#[derive(Clone, Debug, PartialEq)]
pub struct Choices {
    /// With the shadow and all highlights that would show.
    pub tones: Tones,
    /// Steps that cannot be told apart from what is there before them.
    pub not_visible: Vec<Step>,
}

impl Choices {
    /// `known` has the colours of the area that are measured, given or planned.
    pub fn of(known: Tones) -> Self {
        let (tones, not_visible) = wanted(known, &Step::ALL);
        Self { tones, not_visible }
    }
}
