//! Plans the paints of a miniature: the steps of each area, a recipe for each, and what to buy.

use std::{collections::HashSet, path::PathBuf};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    advice::{
        self, Advice, Recipe, ShoppingList, Stock, Target, TargetResult, Wanted, confidence,
        find_paint, mixed_result, unmixable_result,
    },
    catalogue::{PaintRef, ResolvedPaint},
    colour::{Colour, Lab, delta_e, fits_screen},
    mixer::PigmentMixer,
    photo::Picture,
    reference::{Outline, Reading, STEP_LIMIT, read_areas},
    solver::{self, Choice, Verdict},
};

/// Areas with a smaller share of the miniature are small.
const SMALL_SHARE: f64 = 0.05;
/// How much darker or lighter a worked-out step is than the base.
const WORKED_OUT_LIGHTNESS: f64 = 15.0;
/// Less vivid versions of a colour that the shelf cannot reach, as shares of its chroma.
const LESS_VIVID: [f64; 4] = [0.85, 0.7, 0.55, 0.4];
/// Base colours closer than this in lightness are hard to tell apart.
const ALIKE_LIGHTNESS: f64 = 5.0;
/// Rounding of shares that were given as decimal fractions.
const ROUNDING: f64 = 1e-9;

const EXAMPLE: &str = r#"{"name": "cloak", "outlines": [[[0.2, 0.3], [0.4, 0.3], [0.4, 0.8]]]}"#;

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlanRequest {
    /// Full path of a JPEG, PNG or WebP file on the user's computer.
    pub picture: PathBuf,
    /// The parts of the miniature to plan. Where outlines overlap, a pixel belongs to the last
    /// area, so list a belt after the cloak it lies on.
    #[serde(default)]
    #[schemars(length(min = 1))]
    pub areas: Vec<PlanArea>,
}

/// Needs outlines, a base colour or a paint.
#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlanArea {
    /// A different name for each area, for example "cloak".
    #[serde(default)]
    pub name: String,
    /// One or more shapes. Each has at least 3 corners [x, y] as fractions from 0 to 1 of the
    /// upright picture. They need not follow the edges exactly, but stay inside rather than spill
    /// over.
    #[serde(default)]
    pub outlines: Vec<Outline>,
    /// Colours the user wants instead of those in the picture. Never your own estimate.
    #[serde(default)]
    pub colours: StepColours,
    /// A known paint to use. A mixable one is the base colour. One that cannot be mixed, such as a
    /// metallic, is used as it is. Not together with colours.
    #[serde(default)]
    pub paint: Option<PaintRef>,
    /// The user's miniature here: textured (fur, folds, scales) or flat (smooth plates).
    #[serde(default)]
    pub surface: Option<Surface>,
    /// Only if the user chose the steps. Wins over every default.
    #[serde(default)]
    pub steps: Option<Vec<Step>>,
    /// Share of the whole miniature, above 0 and at most 1. Give it when only part of the miniature
    /// is planned.
    #[serde(default)]
    pub share: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StepColours {
    #[serde(default)]
    #[schemars(with = "Option<Colour>")]
    pub shadow: Option<Value>,
    #[serde(default)]
    #[schemars(with = "Option<Colour>")]
    pub base: Option<Value>,
    #[serde(default)]
    #[schemars(with = "Option<Colour>")]
    pub highlight: Option<Value>,
}

/// In painting order.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Shadow,
    Base,
    Highlight,
}

impl Step {
    pub const ALL: [Self; 3] = [Self::Shadow, Self::Base, Self::Highlight];

    pub fn name(self) -> &'static str {
        match self {
            Self::Shadow => "shadow",
            Self::Base => "base",
            Self::Highlight => "highlight",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Surface {
    Textured,
    Flat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Size {
    Small,
    Normal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Measured,
    Given,
    WorkedOut,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanWarning {
    SeveralColours,
    /// Neighbouring steps that cannot be told apart in the planned colours.
    StepsAlike(Vec<Step>),
    /// Chosen steps that were left out, because they cannot be told apart from the base.
    StepsLeftOut(Vec<Step>),
    ShareEstimated,
}

#[derive(Clone, Debug)]
pub struct PlanStep {
    pub step: Step,
    pub source: Source,
    pub optional: bool,
    /// The measured, given or worked-out colour. For a paint that cannot be mixed, the colour in
    /// the picture.
    pub original_colour: Option<Lab>,
    /// The recipe aims for a less vivid version of the original colour.
    pub less_vivid: bool,
    /// From the predicted colour to the original one.
    pub original_delta_e: Option<f64>,
    /// How the step will look. Missing when it is not known.
    pub planned_colour: Option<Lab>,
    /// Its target is the colour that the recipe aims for.
    pub result: TargetResult,
}

#[derive(Clone, Debug)]
pub struct AreaPlan {
    pub name: String,
    pub surface: Option<Surface>,
    pub share: f64,
    pub size: Size,
    /// In painting order.
    pub steps: Vec<PlanStep>,
    /// Different owned paints it uses.
    pub paints: Vec<ResolvedPaint>,
    pub warnings: Vec<PlanWarning>,
}

impl AreaPlan {
    /// The planned colour of the base, or of the first step if there is no base.
    pub fn base_colour(&self) -> Option<Lab> {
        let base = self.steps.iter().find(|s| s.step == Step::Base);
        base.or(self.steps.first())?.planned_colour
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NotPlanned {
    pub name: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct TakeFromShelf {
    pub needed: Vec<ResolvedPaint>,
    pub optional: Vec<ResolvedPaint>,
}

/// An area as it is outlined in the picture.
#[derive(Clone, Debug)]
pub struct Outlined {
    pub name: String,
    pub outlines: Vec<Outline>,
    pub planned: bool,
}

#[derive(Clone, Debug)]
pub struct PaintPlan {
    pub picture: Picture,
    pub outlined: Vec<Outlined>,
    pub areas: Vec<AreaPlan>,
    pub not_planned: Vec<NotPlanned>,
    pub shopping_list: ShoppingList,
    pub take_from_shelf: TakeFromShelf,
    /// Names of areas whose planned base colours have nearly the same lightness.
    pub alike: Vec<Vec<String>>,
    /// How many paints the recipes could use.
    pub mixable_count: usize,
    /// Owned paints that could be mixed if they had a colour value.
    pub without_colour: Vec<ResolvedPaint>,
}

/// The same request and shelf always give the same plan.
pub fn plan<M: PigmentMixer>(
    mixer: &M,
    paints: &[ResolvedPaint],
    request: &PlanRequest,
) -> Result<PaintPlan, String> {
    check_names(&request.areas)?;
    let picture = Picture::open(&request.picture)?;
    let outlines: Vec<(&str, &[Outline])> = request
        .areas
        .iter()
        .map(|a| (a.name.trim(), a.outlines.as_slice()))
        .collect();
    let readings: Vec<Option<Result<Reading, String>>> = read_areas(&picture, &outlines)
        .into_iter()
        .zip(&request.areas)
        .map(|(reading, area)| (!area.outlines.is_empty()).then_some(reading))
        .collect();
    let shares = shares(&request.areas, &readings)?;

    let mut drafts = Vec::new();
    let mut not_planned = Vec::new();
    let mut outlined = Vec::new();
    for ((area, reading), share) in request.areas.iter().zip(readings).zip(shares) {
        let name = area.name.trim().to_owned();
        let visible = matches!(reading, Some(Ok(_)));
        let draft = Draft::new(area, reading, share, paints);
        if visible {
            outlined.push(Outlined {
                name: name.clone(),
                outlines: area.outlines.clone(),
                planned: draft.is_ok(),
            });
        }
        match draft {
            Ok(draft) => drafts.push(draft),
            Err(message) => not_planned.push(NotPlanned { name, message }),
        }
    }
    if drafts.is_empty() {
        let reasons: Vec<_> = not_planned
            .iter()
            .map(|n| format!("{}: {}", n.name, n.message))
            .collect();
        return Err(reasons.join("\n"));
    }

    let stock = Stock::new(paints);
    let mut results = solve(mixer, &stock, &drafts);
    let shopping_list = advice::shopping_list(&mut results, &stock);
    let mut results = results.into_iter();
    let areas: Vec<AreaPlan> = drafts
        .into_iter()
        .map(|draft| {
            let results = results.by_ref().take(draft.steps.len());
            draft.finish(results.collect(), paints)
        })
        .collect();
    Ok(PaintPlan {
        picture,
        outlined,
        alike: alike(&areas),
        take_from_shelf: take_from_shelf(&areas, paints),
        areas,
        not_planned,
        shopping_list,
        mixable_count: stock.usable.len(),
        without_colour: advice::without_colour(paints),
    })
}

fn check_names(areas: &[PlanArea]) -> Result<(), String> {
    let example = format!("Example of an area: {EXAMPLE}");
    if areas.is_empty() {
        return Err(format!("no areas given. {example}"));
    }
    let mut seen = HashSet::new();
    for (index, area) in areas.iter().enumerate() {
        let name = area.name.trim();
        if name.is_empty() {
            return Err(format!("area {} has no name. {example}", index + 1));
        }
        if !seen.insert(name.to_lowercase()) {
            return Err(format!(
                "the name \"{name}\" is used twice. Give each area its own name. {example}"
            ));
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
struct Share {
    value: f64,
    estimated: bool,
}

/// The part of the miniature that each area covers. An area that is not planned may have no
/// meaningful share.
fn shares(
    areas: &[PlanArea],
    readings: &[Option<Result<Reading, String>>],
) -> Result<Vec<Share>, String> {
    for area in areas {
        if let Some(share) = area.share
            && !(share > 0.0 && share <= 1.0)
        {
            return Err(format!(
                "the share of \"{}\" is {share}. Give a share of the whole miniature above 0 and at most 1, for example 0.03 for a belt",
                area.name.trim()
            ));
        }
    }
    let given: f64 = areas.iter().filter_map(|a| a.share).sum();
    if given > 1.0 + ROUNDING {
        return Err(format!(
            "the given shares add up to {given:.2}, but all areas together are at most 1. Lower them"
        ));
    }
    let pixels: Vec<Option<usize>> = areas
        .iter()
        .zip(readings)
        .map(|(area, reading)| match (area.share, reading) {
            (None, Some(Ok(reading))) => Some(reading.pixels),
            _ => None,
        })
        .collect();
    let without: Vec<_> = areas
        .iter()
        .zip(&pixels)
        .filter(|(_, pixels)| pixels.is_some())
        .map(|(area, _)| format!("\"{}\"", area.name.trim()))
        .collect();
    if given > 1.0 - ROUNDING && !without.is_empty() {
        return Err(format!(
            "the given shares add up to {given:.2}, so nothing is left for {}. Lower them, or give these areas a share too",
            without.join(", ")
        ));
    }
    let all: usize = pixels.iter().flatten().sum();
    let known: Vec<Option<f64>> = areas
        .iter()
        .zip(&pixels)
        .map(|(area, pixels)| {
            let measured = || Some((1.0 - given) * (*pixels)? as f64 / all as f64);
            area.share.or_else(measured)
        })
        .collect();
    let count = known.iter().flatten().count();
    let average = match count {
        0 => 1.0,
        _ => known.iter().flatten().sum::<f64>() / count as f64,
    };
    let share = |known: Option<f64>| Share {
        value: known.unwrap_or(average),
        estimated: known.is_none(),
    };
    Ok(known.into_iter().map(share).collect())
}

/// A step before its recipe is known.
struct Wish {
    step: Step,
    source: Source,
    optional: bool,
    original: Option<Lab>,
    wanted: Wanted,
}

/// An area whose steps are chosen.
struct Draft {
    name: String,
    surface: Option<Surface>,
    share: f64,
    size: Size,
    steps: Vec<Wish>,
    warnings: Vec<PlanWarning>,
    /// The colour in the picture.
    seen: Option<Lab>,
}

impl Draft {
    fn new(
        area: &PlanArea,
        reading: Option<Result<Reading, String>>,
        share: Share,
        paints: &[ResolvedPaint],
    ) -> Result<Self, String> {
        let reading = reading.transpose()?;
        let colours = area.colours.read()?;
        let paint = match &area.paint {
            Some(_) if colours.iter().any(Option::is_some) => {
                return Err("it has both colours and a paint. Remove one of them".into());
            }
            Some(paint) => Some(find_paint(paints, paint)?.clone()),
            None => None,
        };
        if reading.is_none() && paint.is_none() && colours[1].is_none() {
            return Err(format!(
                "it needs outlines, a base colour or a paint. For example {EXAMPLE}"
            ));
        }
        if area.steps.as_ref().is_some_and(Vec::is_empty) {
            return Err(
                "steps is empty. Name at least one of shadow, base and highlight, or leave it out"
                    .into(),
            );
        }
        let small = share.value < SMALL_SHARE - ROUNDING && !share.estimated;
        let mut draft = Self {
            name: area.name.trim().to_owned(),
            surface: area.surface,
            share: share.value,
            size: if small { Size::Small } else { Size::Normal },
            steps: Vec::new(),
            warnings: Vec::new(),
            seen: reading.as_ref().map(|r| r.base.colour),
        };
        match paint {
            Some(paint) if !paint.mixable => {
                if area.steps.is_some() {
                    return Err(format!(
                        "{} cannot be mixed, so it is the only step. Remove steps, or give a colour instead of the paint",
                        paint.label()
                    ));
                }
                draft.steps.push(Wish {
                    step: Step::Base,
                    source: Source::Given,
                    optional: false,
                    original: draft.seen,
                    wanted: Wanted::Paint(paint),
                });
            }
            paint => draft.choose_steps(area.steps.as_deref(), colours, paint, reading.as_ref())?,
        }
        if share.estimated {
            draft.warnings.push(PlanWarning::ShareEstimated);
        }
        Ok(draft)
    }

    fn choose_steps(
        &mut self,
        chosen: Option<&[Step]>,
        colours: [Option<Lab>; 3],
        paint: Option<ResolvedPaint>,
        reading: Option<&Reading>,
    ) -> Result<(), String> {
        let given_base = colours[1].or(paint.as_ref().and_then(ResolvedPaint::lab));
        let measured = reading.filter(|_| given_base.is_none());
        let base = given_base
            .or(measured.map(|r| r.base.colour))
            .ok_or("it has no base colour")?;
        let mut left_out = Vec::new();
        for (step, given) in Step::ALL.into_iter().zip(colours) {
            let wanted = match chosen {
                Some(chosen) => chosen.contains(&step),
                None => given.is_some() || self.has_by_default(step),
            };
            if !wanted {
                continue;
            }
            let seen = measured.and_then(|r| match step {
                Step::Shadow => r.shadow.map(|t| t.colour),
                Step::Base => Some(r.base.colour),
                Step::Highlight => r.highlight.map(|t| t.colour),
            });
            let may_work_out = chosen.is_some()
                || given_base.is_some()
                || (step == Step::Highlight && self.surface == Some(Surface::Textured));
            let given = given.or(given_base.filter(|_| step == Step::Base));
            let (source, original) = if let Some(colour) = given {
                (Source::Given, colour)
            } else if let Some(colour) = seen {
                (Source::Measured, colour)
            } else if let Some(colour) = worked_out(base, step).filter(|_| may_work_out) {
                (Source::WorkedOut, colour)
            } else {
                if chosen.is_some() {
                    left_out.push(step);
                }
                continue;
            };
            self.steps.push(Wish {
                step,
                source,
                optional: chosen.is_none()
                    && step != Step::Base
                    && self.surface == Some(Surface::Flat),
                original: Some(original),
                wanted: match &paint {
                    Some(paint) if step == Step::Base => Wanted::Paint(paint.clone()),
                    _ => Wanted::Colour(original),
                },
            });
        }
        if self.steps.is_empty() {
            return Err(format!(
                "its {} cannot be told apart from the base. Add base to steps",
                step_names(&left_out)
            ));
        }
        if self.steps.iter().any(|s| s.source == Source::Measured)
            && reading.is_some_and(|r| r.several_colours)
        {
            self.warnings.push(PlanWarning::SeveralColours);
        }
        if !left_out.is_empty() {
            self.warnings.push(PlanWarning::StepsLeftOut(left_out));
        }
        Ok(())
    }

    fn has_by_default(&self, step: Step) -> bool {
        match (step, self.size) {
            (Step::Base, _) | (_, Size::Normal) => true,
            (Step::Shadow, Size::Small) => false,
            (Step::Highlight, Size::Small) => self.surface == Some(Surface::Textured),
        }
    }

    fn finish(self, results: Vec<TargetResult>, paints: &[ResolvedPaint]) -> AreaPlan {
        let steps: Vec<PlanStep> = self
            .steps
            .into_iter()
            .zip(results)
            .map(|(wish, result)| {
                let predicted = result.recommended.as_ref().map(|r| r.predicted);
                let bought = || result.suggested.as_ref()?.paint.lab();
                let special = |paint: &ResolvedPaint| {
                    paint
                        .measured_colour
                        .as_ref()
                        .map(Colour::lab)
                        .or(self.seen)
                };
                let planned_colour = match &result.target.wanted {
                    Wanted::Paint(paint) if !paint.mixable => special(paint),
                    _ => predicted.or_else(bought),
                };
                let aim = result.target.lab();
                PlanStep {
                    step: wish.step,
                    source: wish.source,
                    optional: wish.optional,
                    original_colour: wish.original,
                    less_vivid: result.verdict.is_some() && aim != wish.original,
                    original_delta_e: wish.original.zip(predicted).map(|(a, b)| delta_e(a, b)),
                    planned_colour,
                    result,
                }
            })
            .collect();
        let mut warnings = self.warnings;
        warnings.extend(steps_alike(&steps));
        AreaPlan {
            name: self.name,
            surface: self.surface,
            share: self.share,
            size: self.size,
            paints: used_paints(steps.iter(), paints),
            steps,
            warnings,
        }
    }
}

impl StepColours {
    fn read(&self) -> Result<[Option<Lab>; 3], String> {
        let mut read = [None; 3];
        for (read, value) in read
            .iter_mut()
            .zip([&self.shadow, &self.base, &self.highlight])
        {
            if let Some(value) = value {
                *read = Some(Colour::parse(value).map_err(|e| e.to_string())?.lab());
            }
        }
        Ok(read)
    }
}

/// Step names for a sentence, for example "shadow, base and highlight".
pub fn step_names(steps: &[Step]) -> String {
    match steps {
        [] => String::new(),
        [one] => one.name().into(),
        [rest @ .., last] => {
            let rest: Vec<_> = rest.iter().map(|s| s.name()).collect();
            format!("{} and {}", rest.join(", "), last.name())
        }
    }
}

fn with_chroma(colour: Lab, share: f64) -> Lab {
    Lab::new(colour.l, colour.a * share, colour.b * share)
}

/// A darker or lighter version of the base. `None` if it cannot be told apart from it.
fn worked_out(base: Lab, step: Step) -> Option<Lab> {
    let change = match step {
        Step::Shadow => -WORKED_OUT_LIGHTNESS,
        Step::Base => return None,
        Step::Highlight => WORKED_OUT_LIGHTNESS,
    };
    let moved = Lab::new((base.l + change).clamp(0.0, 100.0), base.a, base.b);
    let colour = (0..=20)
        .map(|n| with_chroma(moved, 1.0 - f64::from(n) / 20.0))
        .find(|c| fits_screen(*c))?;
    (delta_e(base, colour) >= STEP_LIMIT).then_some(colour)
}

/// One result for each step of each area, in order.
fn solve<M: PigmentMixer>(mixer: &M, stock: &Stock<'_>, drafts: &[Draft]) -> Vec<TargetResult> {
    let mut goals: Vec<Vec<Goal>> = drafts
        .iter()
        .map(|draft| {
            let goal = |wish: &Wish| Goal {
                target: Target {
                    optional: wish.optional,
                    ..Target::new(
                        format!("{} {}", draft.name, wish.step.name()),
                        wish.wanted.clone(),
                    )
                },
                choice: None,
                step: wish.step,
                given: wish.source == Source::Given,
            };
            draft.steps.iter().map(goal).collect()
        })
        .collect();
    let colours = stock.colours();
    let mut open: Vec<&mut Goal> = goals.iter_mut().flatten().collect();
    open.retain(|g| !g.is_special());
    find_choices(mixer, &colours, &mut open);
    aim_less_vivid(mixer, stock, &colours, &mut open);
    let to_share: Vec<(Lab, &Choice)> = open.iter().filter_map(|g| g.mixed()).collect();
    let mut candidates = solver::candidates(mixer, &colours, &to_share).into_iter();
    for area in &mut goals {
        share_paints(area, &mut candidates);
    }
    goals
        .into_iter()
        .flatten()
        .map(|goal| {
            let mut result = goal.result(stock);
            result.confidence = confidence(&result);
            result
        })
        .collect()
}

/// A step while its recipe is searched.
#[derive(Clone)]
struct Goal {
    target: Target,
    choice: Option<Choice>,
    step: Step,
    given: bool,
}

impl Goal {
    fn is_special(&self) -> bool {
        matches!(&self.target.wanted, Wanted::Paint(paint) if !paint.mixable)
    }

    fn aim(&self) -> Lab {
        self.target.lab().unwrap_or_default()
    }

    /// Aims and recipes of steps that can be mixed.
    fn mixed(&self) -> Option<(Lab, &Choice)> {
        Some((self.aim(), self.choice.as_ref()?))
    }

    fn verdict(&self) -> Verdict {
        let error = self.choice.as_ref().map(|c| c.recommended.delta_e);
        Verdict::of(error.unwrap_or(f64::INFINITY))
    }

    fn result(self, stock: &Stock<'_>) -> TargetResult {
        if let Wanted::Paint(paint) = &self.target.wanted
            && !paint.mixable
        {
            let paint = paint.clone();
            return unmixable_result(self.target, Some(paint));
        }
        let aim = self.aim();
        mixed_result(self.target, aim, self.choice, stock)
    }
}

fn find_choices<M: PigmentMixer>(mixer: &M, colours: &[Lab], goals: &mut [&mut Goal]) {
    let aims: Vec<Lab> = goals.iter().map(|g| g.aim()).collect();
    let closest = solver::closest_recipes(mixer, colours, &aims);
    for (goal, closest) in goals.iter_mut().zip(closest) {
        goal.choice = solver::choose(closest);
    }
}

/// Render colours are often more vivid than paint. Where no recipe comes near, this aims for the
/// most vivid version with the same hue that can be mixed, or else for the most vivid one that a
/// paint to buy comes near.
fn aim_less_vivid<M: PigmentMixer>(
    mixer: &M,
    stock: &Stock<'_>,
    colours: &[Lab],
    goals: &mut [&mut Goal],
) {
    let mut out_of_reach: Vec<_> = goals
        .iter_mut()
        .filter(|g| !g.given && g.verdict() == Verdict::OutOfReach)
        .collect();
    let mut versions: Vec<Goal> = out_of_reach
        .iter()
        .flat_map(|goal| {
            LESS_VIVID.map(|share| Goal {
                target: Target {
                    wanted: Wanted::Colour(with_chroma(goal.aim(), share)),
                    ..goal.target.clone()
                },
                ..(***goal).clone()
            })
        })
        .collect();
    find_choices(mixer, colours, &mut versions.iter_mut().collect::<Vec<_>>());
    for (goal, versions) in out_of_reach
        .iter_mut()
        .zip(versions.as_chunks::<{ LESS_VIVID.len() }>().0)
    {
        let mixable = versions.iter().find(|v| v.verdict() != Verdict::OutOfReach);
        let buyable = |goal: &&Goal| (**goal).clone().result(stock).advice == Advice::Buy;
        if let Some(version) = mixable {
            let original = goal.aim();
            ***goal = version.clone();
            goal.target.buy_for = Some(original);
        } else if !buyable(&&***goal)
            && let Some(version) = versions.iter().find(buyable)
        {
            ***goal = version.clone();
        }
    }
}

/// Recommends recipes that use fewer different paints in one area. Takes the candidates of its
/// steps that can be mixed.
fn share_paints(area: &mut [Goal], candidates: &mut impl Iterator<Item = Vec<solver::Recipe>>) {
    let has_optional = area.iter().any(|g| g.target.optional);
    let mut open: Vec<(&mut Goal, Vec<solver::Recipe>)> = Vec::new();
    for goal in area.iter_mut().filter(|g| g.choice.is_some()) {
        let mut own = candidates.next().unwrap_or_default();
        // A poor match gets no worse, and a flat area is planned around its base.
        let fixed =
            goal.verdict() == Verdict::OutOfReach || (has_optional && goal.step == Step::Base);
        if fixed || own.is_empty() {
            own = goal.choice.iter().map(|c| c.recommended.clone()).collect();
        }
        open.push((goal, own));
    }
    if open.len() < 2 {
        return;
    }
    let anchor = open
        .iter()
        .position(|(g, _)| g.step == Step::Base)
        .unwrap_or(0);
    let sets: Vec<&[solver::Recipe]> = open.iter().map(|(_, own)| own.as_slice()).collect();
    let picked = fewest_paints(&sets, anchor);
    for ((goal, own), index) in open.into_iter().zip(picked) {
        if let Some(choice) = &mut goal.choice {
            choice.recommend(own[index].clone());
        }
    }
}

/// The index of a recipe for each step. For each recipe of the anchor, the other steps take the
/// recipe that adds the fewest paints. The fewest paints win, then the lowest total error, then
/// the first paints.
fn fewest_paints(steps: &[&[solver::Recipe]], anchor: usize) -> Vec<usize> {
    let mut best: Option<(usize, f64, Vec<usize>)> = None;
    for (index, recipe) in steps[anchor].iter().enumerate() {
        let mut paints: Vec<usize> = recipe.paints().collect();
        let mut error = recipe.delta_e;
        let mut picked = vec![index; steps.len()];
        for (step, recipes) in steps.iter().enumerate().filter(|(s, _)| *s != anchor) {
            let new = |r: &solver::Recipe| r.paints().filter(|p| !paints.contains(p)).count();
            // Recipes are sorted by error, so the first one with the fewest new paints is closest.
            let chosen = (0..recipes.len()).min_by_key(|i| new(&recipes[*i]));
            let chosen = chosen.unwrap_or_default();
            let added: Vec<usize> = recipes[chosen].paints().collect();
            error += recipes[chosen].delta_e;
            picked[step] = chosen;
            paints.extend(added);
        }
        paints.sort_unstable();
        paints.dedup();
        let wins = best.as_ref().is_none_or(|(count, lowest, _)| {
            paints.len() < *count || (paints.len() == *count && error < lowest - ROUNDING)
        });
        if wins {
            best = Some((paints.len(), error, picked));
        }
    }
    best.map_or_else(Vec::new, |(_, _, picked)| picked)
}

/// Groups of neighbouring steps that look the same when painted.
fn steps_alike(steps: &[PlanStep]) -> Vec<PlanWarning> {
    let alike = |a: &PlanStep, b: &PlanStep| {
        let colours = a.planned_colour.zip(b.planned_colour);
        colours.is_some_and(|(a, b)| delta_e(a, b) < STEP_LIMIT)
    };
    steps
        .chunk_by(alike)
        .filter(|group| group.len() > 1)
        .map(|group| PlanWarning::StepsAlike(group.iter().map(|s| s.step).collect()))
        .collect()
}

fn same(a: &ResolvedPaint, b: &ResolvedPaint) -> bool {
    a.vendor == b.vendor && a.code == b.code
}

/// Owned paints of recommended recipes and special paints used as they are, in catalogue order.
fn used_paints<'a>(
    steps: impl Iterator<Item = &'a PlanStep>,
    paints: &[ResolvedPaint],
) -> Vec<ResolvedPaint> {
    let mut used: Vec<&ResolvedPaint> = Vec::new();
    for step in steps {
        let recipe = step.result.recommended.iter();
        used.extend(recipe.flat_map(|r: &Recipe| r.ingredients.iter().map(|i| &i.paint)));
        if let (Advice::UseOwned, Wanted::Paint(paint)) =
            (step.result.advice, &step.result.target.wanted)
        {
            used.push(paint);
        }
    }
    let is_used = |p: &&ResolvedPaint| p.owned && used.iter().any(|u| same(u, p));
    paints.iter().filter(is_used).cloned().collect()
}

fn take_from_shelf(areas: &[AreaPlan], paints: &[ResolvedPaint]) -> TakeFromShelf {
    let used = |optional: bool| {
        let steps = areas.iter().flat_map(|a| &a.steps);
        used_paints(steps.filter(|s| s.optional == optional), paints)
    };
    let needed = used(false);
    let mut optional = used(true);
    optional.retain(|p| !needed.iter().any(|n| same(n, p)));
    TakeFromShelf { needed, optional }
}

fn alike(areas: &[AreaPlan]) -> Vec<Vec<String>> {
    let mut lightness: Vec<(f64, &str)> = areas
        .iter()
        .filter_map(|a| Some((a.base_colour()?.l, a.name.as_str())))
        .collect();
    lightness.sort_by(|a, b| a.0.total_cmp(&b.0));
    lightness
        .chunk_by(|a, b| b.0 - a.0 < ALIKE_LIGHTNESS)
        .filter(|group| group.len() > 1)
        .map(|group| group.iter().map(|(_, name)| (*name).to_owned()).collect())
        .collect()
}
