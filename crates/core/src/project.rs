//! The saved form of a paint plan, and what the user does with it: marks, own recipes and notes.
//! Knows nothing about files.

use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    sync::OnceLock,
};

use jiff::{Timestamp, civil::Date};
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;

use crate::{
    advice::{
        Advice, Ingredient, ListedPaint, Recipe, ShoppingList, Stock, Suggestion, Target,
        TargetResult, Wanted, confidence, predict, unmixable_result,
    },
    catalogue::{Lookup, PaintRef, ProductType, ResolvedPaint, look_up},
    colour::{Colour, Lab, delta_e, describe_difference},
    compromise::{add_closer, pure, to_buy},
    effects::{Effect, HowMuch, has_gloss},
    message::PictureProblem,
    mixer::{KubelkaMunk, PigmentMixer},
    model::{ModelView, Side},
    painting::Coat,
    photo::Picture,
    plan::{
        AreaPlan, EffectPlan, Labelled, Outlined, PaintPlan, PictureKind, Pictures, PlanArea,
        PlanPicture, PlanStep, PlanWarning, RecipeFrom, Size, Source, Step, check_label, same_name,
        step_names, steps_alike, used_paints,
    },
    projects::OpenedPicture,
    replacements::{Needed, With, best_mixes, others},
    shelf::{key, no_match},
    solver::{MAX_DROPS, MAX_PAINTS, NEAR_LIMIT, Verdict},
    strokes::{LeaveOut, Stroke, adds_any},
};

const VERSION: u64 = 1;
pub const LONGEST_NAME: usize = 80;
/// A recipe whose predicted colour moved at least this far looks different. Provisional.
pub const MOVED_LIMIT: f64 = 2.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub version: u64,
    pub name: String,
    pub created: String,
    pub changed: String,
    pub finished: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub pictures: Vec<ProjectPicture>,
    pub areas: Vec<ProjectArea>,
    /// In painting order, over all areas.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<ProjectEffect>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectPicture {
    pub label: String,
    pub kind: PictureKind,
    pub file: String,
    pub id: String,
    pub added: String,
    /// Only for a picture of a model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<ModelView>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectArea {
    pub input: PlanArea,
    pub share: f64,
    pub share_estimated: bool,
    pub size: Size,
    pub several_colours: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Steps that were left out, because they cannot be told apart from those before them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_visible: Vec<Step>,
    #[serde(default, skip_serializing_if = "LeaveOut::is_empty")]
    pub leave_out: LeaveOut,
    pub steps: Vec<ProjectStep>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectEffect {
    pub effect: Effect,
    #[serde(default)]
    pub how_much: HowMuch,
    pub places: Vec<Brushed>,
    pub steps: Vec<ProjectStep>,
}

/// What was brushed in a picture.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Brushed {
    /// Its label.
    pub picture: String,
    pub strokes: Vec<Stroke>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectStep {
    pub step: Step,
    pub done: bool,
    pub optional: bool,
    pub source: Source,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_colour: Option<Colour>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aim: Option<Colour>,
    /// Used as it is, because it cannot be mixed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paint: Option<SavedPaint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipe: Option<SavedRecipe>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alternatives: Vec<SavedRecipe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verdict: Option<Verdict>,
    pub advice: Advice,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested: Option<SavedPaint>,
    /// The user took the suggested paint instead of another one. Only with advice buy.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub suggested_by_user: bool,
    /// The suggested paint with one owned paint, if the user took it for this mix.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub suggested_mix: Vec<SavedIngredient>,
    /// What the shelf would change in the step, if the user kept the recipe instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub declined: Option<Declined>,
}

/// An offer for a step that was not taken. It has a recipe, a paint to buy, or both.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Declined {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ingredients: Vec<SavedIngredient>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested: Option<SavedPaint>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedPaint {
    pub vendor: String,
    pub code: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedRecipe {
    /// Missing for alternatives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<RecipeFrom>,
    pub ingredients: Vec<SavedIngredient>,
    pub predicted: Colour,
    pub delta_e: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedIngredient {
    pub paint: SavedPaint,
    pub drops: u8,
}

/// What a step belongs to.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Owner {
    /// The name of an area.
    Area(String),
    Effect(Effect),
}

impl Owner {
    pub fn is_area(&self, name: &str) -> bool {
        matches!(self, Self::Area(own) if own == name)
    }

    /// The name of the area, if it is one.
    pub fn area(&self) -> Option<&str> {
        match self {
            Self::Area(name) => Some(name),
            Self::Effect(_) => None,
        }
    }

    pub fn read(area: Option<String>, effect: Option<Effect>) -> Result<Self, String> {
        match (area, effect) {
            (Some(area), None) => Ok(Self::Area(area)),
            (None, Some(effect)) => Ok(Self::Effect(effect)),
            _ => Err("a step needs either area or effect".into()),
        }
    }

    fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Area(a), Self::Area(b)) => same_name(a, b),
            (a, b) => a == b,
        }
    }
}

impl std::fmt::Display for Owner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Area(name) => name,
            Self::Effect(effect) => effect.name(),
        })
    }
}

/// A step, or all steps of an area or effect.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(try_from = "StepInput")]
pub struct StepRef {
    pub of: Owner,
    /// `None` for all steps.
    pub step: Option<Step>,
}

/// The input of a type is described by what it is read from.
macro_rules! schema_from {
    ($to:ty, $from:ty) => {
        impl JsonSchema for $to {
            fn schema_name() -> Cow<'static, str> {
                stringify!($to).into()
            }

            fn json_schema(generator: &mut SchemaGenerator) -> Schema {
                <$from>::json_schema(generator)
            }
        }
    };
}

schema_from!(StepRef, StepInput);
schema_from!(OwnRecipe, RecipeInput);
schema_from!(ToBuy, BuyInput);

/// Give either area or effect.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct StepInput {
    #[serde(default)]
    area: Option<String>,
    #[serde(default)]
    effect: Option<Effect>,
    /// Leave it out for all steps of the area or effect.
    #[serde(default)]
    step: Option<Step>,
}

impl StepRef {
    pub fn area(name: &str, step: Option<Step>) -> Self {
        let of = Owner::Area(name.to_owned());
        Self { of, step }
    }

    pub fn is(&self, at: &StepAt) -> bool {
        self.of.is_same(&at.of) && self.step.is_none_or(|step| step == at.step)
    }
}

impl TryFrom<StepInput> for StepRef {
    type Error = String;

    fn try_from(input: StepInput) -> Result<Self, String> {
        Ok(Self {
            of: Owner::read(input.area, input.effect)?,
            step: input.step,
        })
    }
}

/// The recipe the user wants for a step: an offered alternative or their own.
#[derive(Clone, Debug, Deserialize)]
#[serde(try_from = "RecipeInput")]
pub struct OwnRecipe {
    pub at: StepAt,
    pub ingredients: Vec<OwnIngredient>,
}

/// Give either area or effect.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct RecipeInput {
    #[serde(default)]
    area: Option<String>,
    #[serde(default)]
    effect: Option<Effect>,
    step: Step,
    /// 1 to 3 owned paints that can be mixed.
    ingredients: Vec<OwnIngredient>,
}

impl TryFrom<RecipeInput> for OwnRecipe {
    type Error = String;

    fn try_from(input: RecipeInput) -> Result<Self, String> {
        let of = Owner::read(input.area, input.effect)?;
        Ok(Self {
            at: StepAt {
                of,
                step: input.step,
            },
            ingredients: input.ingredients,
        })
    }
}

/// A paint to buy that a step is to wait for.
#[derive(Clone, Debug, Deserialize)]
#[serde(try_from = "BuyInput")]
pub struct ToBuy {
    pub at: StepAt,
    pub paint: PaintRef,
    /// Without it, the paint is used pure.
    pub with: Option<MixWith>,
}

/// Give either area or effect.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct BuyInput {
    #[serde(default)]
    area: Option<String>,
    #[serde(default)]
    effect: Option<Effect>,
    step: Step,
    /// A paint that is not owned, for example one from closer.
    paint: PaintRef,
    /// To use it in a mix with one owned paint. Leave it out to use it pure.
    #[serde(default)]
    with: Option<MixWith>,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MixWith {
    /// Whole drops of the paint to buy.
    #[schemars(with = "u8")]
    pub drops: f64,
    /// One owned paint of the same series.
    pub paint: PaintRef,
    /// Whole drops of the owned paint. At most 6 drops together.
    #[schemars(with = "u8")]
    pub paint_drops: f64,
}

impl TryFrom<BuyInput> for ToBuy {
    type Error = String;

    fn try_from(input: BuyInput) -> Result<Self, String> {
        let of = Owner::read(input.area, input.effect)?;
        let at = StepAt {
            of,
            step: input.step,
        };
        Ok(Self {
            at,
            paint: input.paint,
            with: input.with,
        })
    }
}

impl ToBuy {
    /// Takes an offered paint or mix.
    pub fn offered(at: StepAt, recipe: &Recipe) -> Option<Self> {
        let paint = to_buy(recipe)?;
        let parts = || recipe.ingredients.iter();
        let drops = |own: &ResolvedPaint| {
            let own = parts().find(|i| i.paint.is_same(&own.vendor, &own.code));
            own.map_or(0.0, |i| f64::from(i.drops))
        };
        let partner = parts().find(|i| i.paint.owned);
        let to_ref = |p: &ResolvedPaint| SavedPaint::of(p).to_ref();
        Some(Self {
            at,
            paint: to_ref(paint),
            with: partner.map(|partner| MixWith {
                drops: drops(paint),
                paint: to_ref(&partner.paint),
                paint_drops: f64::from(partner.drops),
            }),
        })
    }

    /// The paint to buy, and its mix. Empty if it is used pure.
    fn read(&self, shelf: &Shelf<'_>) -> Result<(ResolvedPaint, Vec<Ingredient>), String> {
        let paint = match look_up(shelf.paints, &self.paint) {
            Lookup::One(paint) => paint,
            other => return Err(no_match(&self.paint, &other).to_string()),
        };
        let label = paint.label();
        let problem = if paint.owned {
            "is owned already. Choose its recipe with recipes instead"
        } else if paint.discontinued {
            "is not made any more"
        } else if paint.unavailable {
            "is marked as one that the user cannot get"
        } else if !paint.in_use {
            "is of a kind that the user does not use"
        } else if !paint.mixable {
            "is not a paint for plain colours. Plan the step with it instead, with project_replan"
        } else if paint.lab().is_none() {
            "has no colour value"
        } else {
            ""
        };
        if !problem.is_empty() {
            return Err(format!("{label} {problem}"));
        }
        let Some(with) = &self.with else {
            return Ok((paint.clone(), Vec::new()));
        };
        // Read as a recipe of owned paints, which has all its rules.
        let partner = OwnIngredient {
            paint: with.paint.clone(),
            drops: with.paint_drops,
        };
        let read = read_ingredients(&[partner], shelf)?;
        let [(partner, partner_drops)] = read.as_slice() else {
            return Err("with has no paint".into());
        };
        if !partner.mixes_with(paint) {
            return Err(two_series(paint, partner));
        }
        let drops = with.drops;
        if !(1.0..=f64::from(MAX_DROPS)).contains(&drops) || drops.fract() != 0.0 {
            return Err(format!(
                "{drops} drops of {label}. Drops are whole numbers from 1"
            ));
        }
        let divisor = common_divisor(drops as u64, *partner_drops);
        let parts = [drops as u64 / divisor, partner_drops / divisor];
        if parts.iter().sum::<u64>() > u64::from(MAX_DROPS) {
            return Err(format!("a mix has at most {MAX_DROPS} drops"));
        }
        let ingredient = |(paint, drops): (&ResolvedPaint, u64)| Ingredient {
            paint: paint.clone(),
            drops: drops as u8,
        };
        let mix = [paint, partner].into_iter().zip(parts).map(ingredient);
        Ok((paint.clone(), mix.collect()))
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OwnIngredient {
    pub paint: PaintRef,
    /// Whole drops, at most 6 in the whole recipe.
    #[schemars(with = "u8")]
    pub drops: f64,
}

/// The current shelf, for finding saved paints quickly.
pub struct Shelf<'a> {
    pub paints: &'a [ResolvedPaint],
    index: HashMap<(String, String), &'a ResolvedPaint>,
    stock: OnceLock<Stock<'a>>,
}

impl<'a> Shelf<'a> {
    pub fn new(paints: &'a [ResolvedPaint]) -> Self {
        let index = paints.iter().map(|p| (key(&p.vendor, &p.code), p));
        Self {
            paints,
            index: index.collect(),
            stock: OnceLock::new(),
        }
    }

    fn stock(&self) -> &Stock<'a> {
        self.stock.get_or_init(|| Stock::new(self.paints))
    }

    /// A paint that is no longer known counts as not owned.
    pub(crate) fn find(&self, saved: &SavedPaint) -> ResolvedPaint {
        let known = self.index.get(&key(&saved.vendor, &saved.code));
        known.map_or_else(|| saved.unknown(), |p| (*p).clone())
    }
}

impl SavedPaint {
    fn of(paint: &ResolvedPaint) -> Self {
        Self {
            vendor: paint.vendor.clone(),
            code: paint.code.clone(),
            name: paint.name.clone(),
        }
    }

    pub(crate) fn to_ref(&self) -> PaintRef {
        PaintRef {
            vendor: Some(self.vendor.clone()),
            code: Some(self.code.clone()),
            name: None,
        }
    }

    fn unknown(&self) -> ResolvedPaint {
        ResolvedPaint {
            vendor: self.vendor.clone(),
            code: self.code.clone(),
            name: self.name.clone(),
            range: None,
            product_type: ProductType::Other,
            owned: false,
            mixable: false,
            chart_colour: None,
            estimated_colour: None,
            estimated_from: None,
            look: Default::default(),
            measured_colour: None,
            colour_used: None,
            photos: 0,
            rough: false,
            discontinued: false,
            in_use: true,
            unavailable: false,
            learned: None,
        }
    }
}

fn rounded(value: f64) -> f64 {
    (value * 10_000.0).round() / 10_000.0
}

/// Short enough to be read back exactly, and never 0.
pub(crate) fn saved_share(share: f64) -> f64 {
    ((share * 1e8).round() / 1e8).max(1e-8)
}

pub(crate) fn saved_colour(lab: Lab) -> Colour {
    Colour::Lab([
        rounded(lab.l.clamp(0.0, 100.0)),
        rounded(lab.a),
        rounded(lab.b),
    ])
}

impl SavedIngredient {
    fn of(ingredient: &Ingredient) -> Self {
        Self {
            paint: SavedPaint::of(&ingredient.paint),
            drops: ingredient.drops,
        }
    }

    fn on(&self, shelf: &Shelf<'_>) -> Ingredient {
        Ingredient {
            paint: shelf.find(&self.paint),
            drops: self.drops,
        }
    }
}

impl SavedRecipe {
    fn of(recipe: &Recipe, from: Option<RecipeFrom>) -> Self {
        let ingredients = recipe.ingredients.iter();
        Self {
            from,
            ingredients: ingredients.map(SavedIngredient::of).collect(),
            predicted: saved_colour(recipe.predicted),
            delta_e: rounded(recipe.delta_e),
        }
    }

    pub(crate) fn on(&self, shelf: &Shelf<'_>) -> Recipe {
        Recipe {
            ingredients: self.ingredients.iter().map(|i| i.on(shelf)).collect(),
            predicted: self.predicted.lab(),
            delta_e: self.delta_e,
        }
    }

    /// Takes the real colour, if exactly this mix was measured. Says whether it was.
    fn take_measured(&mut self, aim: Lab, shelf: &Shelf<'_>) -> bool {
        let recipe = self.on(shelf);
        let Some(real) =
            predict(&KubelkaMunk, &recipe.ingredients).filter(|_| recipe.is_measured())
        else {
            return false;
        };
        self.predicted = saved_colour(real);
        self.delta_e = rounded(delta_e(aim, real));
        true
    }

    fn is_same(&self, other: &Self) -> bool {
        same_drops(&self.ingredients, &other.ingredients)
    }

    fn check(&self) -> Result<(), String> {
        check_drops(&self.ingredients)?;
        if self.delta_e.is_nan() || self.delta_e < 0.0 {
            return Err("delta_e must be 0 or more".into());
        }
        Ok(())
    }
}

/// The same drops of the same paints, in any order.
fn same_drops(a: &[SavedIngredient], b: &[SavedIngredient]) -> bool {
    let parts = |list: &[SavedIngredient]| {
        let part = |i: &SavedIngredient| (key(&i.paint.vendor, &i.paint.code), i.drops);
        list.iter().map(part).collect::<HashSet<_>>()
    };
    parts(a) == parts(b)
}

fn check_drops(ingredients: &[SavedIngredient]) -> Result<(), String> {
    let drops: u32 = ingredients.iter().map(|i| u32::from(i.drops)).sum();
    if !(1..=MAX_PAINTS).contains(&ingredients.len()) {
        return Err(format!("a recipe has 1 to {MAX_PAINTS} paints"));
    }
    if drops > u32::from(MAX_DROPS) || ingredients.iter().any(|i| i.drops == 0) {
        return Err(format!(
            "a recipe has at least 1 drop of each paint and at most {MAX_DROPS} in total"
        ));
    }
    let keys = ingredients.iter();
    let keys: HashSet<_> = keys.map(|i| key(&i.paint.vendor, &i.paint.code)).collect();
    if keys.len() < ingredients.len() {
        return Err("a recipe has the same paint twice".into());
    }
    Ok(())
}

impl Declined {
    /// What the step offers. `None` if there is nothing to paint it with.
    pub(crate) fn of(step: &ProjectStep) -> Option<Self> {
        let recipe = step.recipe.as_ref();
        let offer = Self {
            ingredients: recipe.map(|r| r.ingredients.clone()).unwrap_or_default(),
            suggested: step.suggested.clone(),
        };
        (!offer.ingredients.is_empty() || offer.suggested.is_some()).then_some(offer)
    }

    pub(crate) fn is_same(&self, other: &Self) -> bool {
        let paint = |offer: &Self| offer.suggested.as_ref().map(|p| key(&p.vendor, &p.code));
        same_drops(&self.ingredients, &other.ingredients) && paint(self) == paint(other)
    }
}

impl ProjectStep {
    /// For a usual colour. That of the recipe is then the wanted one.
    pub(crate) fn usual(step: Step, usual: Lab, recipe: &Recipe) -> Self {
        Self {
            step,
            done: false,
            optional: false,
            source: Source::Usual,
            original_colour: Some(saved_colour(usual)),
            aim: Some(saved_colour(recipe.predicted)),
            paint: None,
            recipe: Some(SavedRecipe::of(recipe, Some(RecipeFrom::Tool))),
            alternatives: Vec::new(),
            verdict: Some(Verdict::Close),
            advice: Advice::Mix,
            suggested: None,
            suggested_by_user: false,
            suggested_mix: Vec::new(),
            declined: None,
        }
    }

    /// An owned paint that is used as it is, because that is usual.
    pub(crate) fn as_it_is(step: Step, paint: &ResolvedPaint) -> Self {
        Self {
            step,
            done: false,
            optional: false,
            source: Source::Usual,
            original_colour: paint.lab().map(saved_colour),
            aim: None,
            paint: Some(SavedPaint::of(paint)),
            recipe: None,
            alternatives: Vec::new(),
            verdict: None,
            advice: Advice::UseOwned,
            suggested: None,
            suggested_by_user: false,
            suggested_mix: Vec::new(),
            declined: None,
        }
    }

    pub(crate) fn of(step: &PlanStep) -> Self {
        let result = &step.result;
        let special = match &result.target.wanted {
            Wanted::Paint(paint) if !paint.mixable => Some(SavedPaint::of(paint)),
            _ => None,
        };
        let mixed = special.is_none();
        let recipe = result.recommended.as_ref();
        let suggested = result.suggested.as_ref().filter(|_| mixed);
        Self {
            step: step.step,
            done: false,
            optional: step.optional,
            source: step.source,
            original_colour: step.original_colour.map(saved_colour),
            aim: result.target.lab().filter(|_| mixed).map(saved_colour),
            paint: special,
            recipe: recipe.map(|r| SavedRecipe::of(r, Some(RecipeFrom::Tool))),
            alternatives: result
                .alternatives
                .iter()
                .map(|r| SavedRecipe::of(r, None))
                .collect(),
            verdict: result.verdict.filter(|_| recipe.is_some()),
            advice: result.advice,
            suggested: suggested.map(|s| SavedPaint::of(&s.paint)),
            suggested_by_user: false,
            suggested_mix: Vec::new(),
            declined: None,
        }
    }

    pub fn is_chosen(&self) -> bool {
        let from = self.recipe.as_ref().and_then(|r| r.from);
        from.is_some_and(|from| from != RecipeFrom::Tool)
    }

    fn aim(&self) -> Lab {
        self.aim.as_ref().map(Colour::lab).unwrap_or_default()
    }

    /// Whether only the suggested paint helps.
    fn is_waiting(&self) -> bool {
        self.advice == Advice::Buy && !self.is_chosen()
    }

    /// The suggested paint, if the step waited for it and it is owned now.
    pub(crate) fn bought(&self, shelf: &Shelf<'_>) -> Option<ResolvedPaint> {
        let paint = shelf.find(self.suggested.as_ref().filter(|_| self.is_waiting())?);
        let has_partner = || self.partner(shelf).is_none_or(|p| p.owned);
        (paint.owned && paint.lab().is_some() && has_partner()).then_some(paint)
    }

    /// The owned paint that the suggested one is to be mixed with.
    pub(crate) fn partner(&self, shelf: &Shelf<'_>) -> Option<ResolvedPaint> {
        let suggested = self.suggested.as_ref()?;
        let mut paints = self.suggested_mix.iter().map(|i| &i.paint);
        let other = paints.find(|p| !shelf.find(suggested).is_same(&p.vendor, &p.code))?;
        Some(shelf.find(other))
    }

    pub(crate) fn suggested_mix(&self, shelf: &Shelf<'_>) -> Vec<Ingredient> {
        self.suggested_mix.iter().map(|i| i.on(shelf)).collect()
    }

    /// The mix that the suggested paint is for, with the colours of today.
    fn suggested_mix_on(&self, shelf: &Shelf<'_>) -> Option<Recipe> {
        let ingredients = self.suggested_mix(shelf);
        let predicted = predict(&KubelkaMunk, &ingredients)?;
        Some(Recipe {
            delta_e: delta_e(self.aim(), predicted),
            predicted,
            ingredients,
        })
    }

    /// Paints with the bought paint, if the step waited for one.
    pub(crate) fn use_bought(&mut self, shelf: &Shelf<'_>) {
        let Some(paint) = self.bought(shelf) else {
            return;
        };
        let mixed = self.suggested_mix_on(shelf);
        let Some(used) = mixed.or_else(|| pure(self.aim(), &paint)) else {
            return;
        };
        self.verdict = Some(Verdict::of(used.delta_e));
        self.advice = Advice::UseOwned;
        self.forget_suggested();
        self.replace_recipe(SavedRecipe::of(&used, Some(RecipeFrom::Tool)));
    }

    fn forget_suggested(&mut self) {
        self.suggested = None;
        self.suggested_by_user = false;
        self.suggested_mix.clear();
    }

    fn replace_recipe(&mut self, new: SavedRecipe) {
        self.alternatives.retain(|a| !a.is_same(&new));
        if let Some(mut former) = self.recipe.replace(new) {
            let is_new = self.recipe.as_ref().is_some_and(|r| r.is_same(&former));
            if !is_new {
                former.from = None;
                self.alternatives.insert(0, former);
                self.declined = None;
            }
        }
    }

    /// Makes a recipe that the user picked the recipe of the step.
    pub(crate) fn choose(&mut self, recipe: &Recipe, from: RecipeFrom, shelf: &Shelf<'_>) {
        self.choose_saved(SavedRecipe::of(recipe, None), from, shelf);
    }

    /// Without buying anything.
    fn advice_for(verdict: Verdict) -> Advice {
        match verdict {
            Verdict::Close => Advice::Mix,
            Verdict::Near => Advice::UsableMix,
            Verdict::OutOfReach => Advice::NotReachable,
        }
    }

    /// Judges the recipes that were measured by their real colour.
    fn take_measured(&mut self, shelf: &Shelf<'_>) {
        let aim = self.aim();
        for recipe in &mut self.alternatives {
            recipe.take_measured(aim, shelf);
        }
        let Some(recipe) = &mut self.recipe else {
            return;
        };
        if recipe.take_measured(aim, shelf) {
            let verdict = Verdict::of(recipe.delta_e);
            if self.verdict.map(Self::advice_for) == Some(self.advice) {
                self.advice = Self::advice_for(verdict);
            }
            self.verdict = Some(verdict);
        }
    }

    fn choose_saved(&mut self, mut recipe: SavedRecipe, from: RecipeFrom, shelf: &Shelf<'_>) {
        recipe.from = Some(from);
        let verdict = Verdict::of(recipe.delta_e);
        self.verdict = Some(verdict);
        self.advice = Self::advice_for(verdict);
        let predicted = recipe.predicted.lab();
        self.replace_recipe(recipe);
        let better = self.suggested.take().filter(|suggested| {
            let paint = shelf.find(suggested);
            let wanted = self.bought_for();
            let closer = |lab| {
                let distance = delta_e(wanted, lab);
                distance < delta_e(wanted, predicted) && distance <= NEAR_LIMIT
            };
            !paint.owned && !paint.unavailable && paint.lab().is_some_and(closer)
        });
        self.forget_suggested();
        self.suggested = better;
    }

    /// Waits for a paint that the user took, pure or for `mix`. Until then the best mix of owned
    /// paints stands beside it.
    pub(crate) fn wait_for(
        &mut self,
        paint: &ResolvedPaint,
        mix: &[Ingredient],
        best: Option<&Recipe>,
    ) {
        if let Some(best) = best {
            self.verdict = Some(Verdict::of(best.delta_e));
            self.replace_recipe(SavedRecipe::of(best, Some(RecipeFrom::Tool)));
        } else if let Some(recipe) = &mut self.recipe {
            recipe.from = Some(RecipeFrom::Tool);
        }
        self.advice = Advice::Buy;
        self.suggested = Some(SavedPaint::of(paint));
        self.suggested_by_user = true;
        self.suggested_mix = mix.iter().map(SavedIngredient::of).collect();
        self.declined = None;
    }

    /// Uses another paint as it is.
    fn use_as_it_is(&mut self, paint: &ResolvedPaint) {
        self.paint = Some(SavedPaint::of(paint));
        self.original_colour = paint
            .lab()
            .map(saved_colour)
            .or(self.original_colour.take());
        self.advice = if paint.owned {
            Advice::UseOwned
        } else {
            Advice::Buy
        };
    }

    /// Whether the step cannot be painted as it is planned without this paint, or would be closer
    /// with it.
    fn needs(&self, paint: &ResolvedPaint) -> bool {
        let is_it = |p: &SavedPaint| paint.is_same(&p.vendor, &p.code);
        let recipe = self.recipe.iter().filter(|_| !self.is_waiting());
        let mut mixed = recipe.flat_map(|r| &r.ingredients);
        let pure = self.paint.iter().chain(&self.suggested).any(is_it);
        let mut with_suggested = self.suggested_mix.iter();
        let pure = pure || with_suggested.any(|i| is_it(&i.paint));
        !self.done && (pure || mixed.any(|i| is_it(&i.paint)))
    }

    /// Whether both are painted with the same paints for the same colour.
    pub(crate) fn looks_like(&self, other: &Self) -> bool {
        let recipe = match (&self.recipe, &other.recipe) {
            (Some(a), Some(b)) => a.is_same(b),
            (a, b) => a.is_none() && b.is_none(),
        };
        let colour = match (&self.aim, &other.aim) {
            (Some(a), Some(b)) => delta_e(a.lab(), b.lab()) < 0.5,
            (a, b) => a.is_none() && b.is_none(),
        };
        let saved = |step: &Self| (step.paint.clone(), step.suggested.clone(), step.optional);
        let mix = same_drops(&self.suggested_mix, &other.suggested_mix);
        recipe && colour && mix && saved(self) == saved(other)
    }

    fn is_less_vivid(&self) -> bool {
        let is_other = self.aim.is_some() && self.aim != self.original_colour;
        is_other && self.source != Source::Usual
    }

    /// The colour that a suggested paint is compared with. As in a new plan, it is the original
    /// one if a less vivid version can be mixed.
    fn bought_for(&self) -> Lab {
        let mixable = self.verdict.is_some_and(|v| v != Verdict::OutOfReach);
        let original = self.original_colour.as_ref().filter(|_| mixable);
        original.map_or(self.aim(), Colour::lab)
    }

    /// The step as it is painted today: with a bought paint, and with what is owned now. `of` names
    /// its area or effect.
    pub(crate) fn on(&self, of: &str, shelf: &Shelf<'_>) -> PlanStep {
        let mut step = self.clone();
        if !step.done {
            step.use_bought(shelf);
            step.take_measured(shelf);
        }
        let name = format!("{of} {}", step.step.name());
        let original = step.original_colour.as_ref().map(Colour::lab);
        let target = |wanted| Target {
            optional: step.optional,
            ..Target::new(name, wanted)
        };
        if let Some(paint) = &step.paint {
            let mut paint = shelf.find(paint);
            paint.mixable = false;
            return PlanStep {
                step: step.step,
                source: step.source,
                optional: step.optional,
                original_colour: original,
                less_vivid: false,
                original_delta_e: None,
                planned_colour: paint.painted().or(original),
                result: unmixable_result(
                    target(Wanted::Paint(Box::new(paint.clone()))),
                    Some(paint),
                ),
                done: step.done,
                recipe_from: RecipeFrom::Tool,
            };
        }
        let aim = step.aim();
        let recommended = step.recipe.as_ref().map(|r| r.on(shelf));
        let verdict = step.verdict.unwrap_or(Verdict::OutOfReach);
        let suggested = step.suggested.as_ref().map(|s| shelf.find(s));
        let suggested = suggested.filter(|p| !p.owned).map(|paint| Suggestion {
            delta_e: paint
                .lab()
                .map_or(f64::INFINITY, |lab| delta_e(step.bought_for(), lab)),
            paint,
        });
        let predicted = recommended.as_ref().map(|r| r.predicted);
        let mut result = TargetResult {
            target: target(Wanted::Colour(aim)),
            verdict: Some(verdict),
            advice: step.advice,
            confidence: None,
            difference: predicted
                .filter(|_| verdict != Verdict::Close)
                .map(|p| describe_difference(aim, p)),
            alternatives: step.alternatives.iter().map(|r| r.on(shelf)).collect(),
            suggested,
            recommended,
            closest: None,
            suggested_mix: step.suggested_mix_on(shelf),
            closer: Vec::new(),
        };
        result.confidence = confidence(&result);
        if !step.done {
            add_closer(
                &KubelkaMunk,
                shelf.stock(),
                std::slice::from_mut(&mut result),
            );
        }
        let bought = || result.suggested.as_ref()?.paint.lab();
        PlanStep {
            step: step.step,
            source: step.source,
            optional: step.optional,
            original_colour: original,
            less_vivid: step.is_less_vivid(),
            original_delta_e: original.zip(predicted).map(|(a, b)| delta_e(a, b)),
            planned_colour: predicted.or_else(bought),
            done: step.done,
            recipe_from: step.recipe.and_then(|r| r.from).unwrap_or_default(),
            result,
        }
    }

    /// Paints of the step that are not owned, and whether it needs them.
    fn to_buy(&self, shelf: &Shelf<'_>) -> Vec<(ResolvedPaint, bool)> {
        if self.done {
            return Vec::new();
        }
        let mut wants = Vec::new();
        let mut want = |paint: ResolvedPaint, needed: bool| {
            if !paint.owned && !paint.discontinued {
                wants.push((paint, needed && !self.optional));
            }
        };
        if let Some(paint) = &self.paint {
            want(shelf.find(paint), true);
            return wants;
        }
        let waiting = self.is_waiting();
        if let Some(suggested) = &self.suggested {
            want(shelf.find(suggested), waiting);
        }
        if !waiting {
            for ingredient in self.recipe.iter().flat_map(|r| &r.ingredients) {
                want(shelf.find(&ingredient.paint), true);
            }
        }
        wants
    }

    fn shelf_changes<M: PigmentMixer>(&self, mixer: &M, shelf: &Shelf<'_>) -> Vec<ShelfChange> {
        if self.done {
            return Vec::new();
        }
        if let Some(saved) = &self.paint {
            let paint = shelf.find(saved);
            return match (self.advice == Advice::UseOwned, paint.owned) {
                (true, false) => vec![ShelfChange::PaintMissing(vec![paint])],
                (false, true) => vec![ShelfChange::PaintBought(Box::new(paint))],
                _ => Vec::new(),
            };
        }
        let mut changes = Vec::new();
        if let Some(paint) = self.suggested.as_ref().map(|s| shelf.find(s))
            && paint.owned
        {
            changes.push(ShelfChange::PaintBought(Box::new(paint)));
            if self.bought(shelf).is_some() {
                return changes;
            }
        }
        if let Some(partner) = self.partner(shelf).filter(|p| !p.owned) {
            changes.push(ShelfChange::PaintMissing(vec![partner]));
            return changes;
        }
        let Some(recipe) = self.recipe.as_ref().map(|r| r.on(shelf)) else {
            return changes;
        };
        let paints = recipe.ingredients.iter().map(|i| &i.paint);
        let missing: Vec<_> = paints.filter(|p| !p.owned).cloned().collect();
        if !missing.is_empty() {
            changes.push(ShelfChange::PaintMissing(missing));
        }
        if let Some(today) = predict(mixer, &recipe.ingredients) {
            let moved = delta_e(recipe.predicted, today);
            if moved >= MOVED_LIMIT {
                changes.push(ShelfChange::ColourMoved(moved));
            }
        }
        changes
    }

    fn check(&self) -> Result<(), String> {
        if self.paint.is_some() {
            let mixed = self.recipe.is_some() || self.aim.is_some() || self.verdict.is_some();
            if mixed || !self.alternatives.is_empty() {
                return Err(
                    "a paint that is used as it is has no recipe, alternatives, verdict or aim"
                        .into(),
                );
            }
        } else if self.aim.is_none() || self.original_colour.is_none() {
            return Err("aim and original_colour are missing".into());
        }
        if self.recipe.is_some() != self.verdict.is_some() {
            return Err("recipe and verdict belong together, but one is missing".into());
        }
        if let Some(recipe) = &self.recipe {
            recipe.check()?;
            if recipe.from.is_none() {
                return Err("from is missing in the recipe".into());
            }
        }
        for recipe in &self.alternatives {
            recipe.check()?;
            if recipe.from.is_some() {
                return Err("an alternative has no from".into());
            }
        }
        if self.suggested_by_user && (self.suggested.is_none() || self.advice != Advice::Buy) {
            return Err("suggested_by_user needs suggested and advice buy".into());
        }
        if !self.suggested_mix.is_empty() {
            check_drops(&self.suggested_mix).map_err(|e| format!("suggested_mix: {e}"))?;
            let mut paints = self.suggested_mix.iter().map(|i| &i.paint);
            let has_it = paints.any(|p| Some(p) == self.suggested.as_ref());
            if !self.suggested_by_user || self.suggested_mix.len() != 2 || !has_it {
                return Err(
                    "suggested_mix has the suggested paint and one more, and needs suggested_by_user"
                        .into(),
                );
            }
        }
        let declined = self.declined.as_ref();
        if let Some(offer) = declined {
            if !offer.ingredients.is_empty() {
                check_drops(&offer.ingredients).map_err(|e| format!("declined: {e}"))?;
            } else if offer.suggested.is_none() {
                return Err("declined has neither ingredients nor suggested".into());
            }
        }
        let own = self.recipe.iter().chain(&self.alternatives);
        let own = own.map(|r| &r.ingredients);
        let own = own.chain(declined.map(|d| &d.ingredients));
        let own = own.chain([&self.suggested_mix]);
        let paints = own.flat_map(|list| list.iter().map(|i| &i.paint));
        let paints = paints.chain(&self.paint).chain(&self.suggested);
        let mut paints = paints.chain(declined.and_then(|d| d.suggested.as_ref()));
        if paints.any(|p| p.vendor.trim().is_empty() || key("", &p.code).1.is_empty()) {
            return Err("vendor and code of a paint must not be empty".into());
        }
        Ok(())
    }
}

/// How a step is affected by a change of the shelf.
#[derive(Clone, Debug, PartialEq)]
pub enum ShelfChange {
    PaintMissing(Vec<ResolvedPaint>),
    PaintBought(Box<ResolvedPaint>),
    /// How far the predicted colour moved.
    ColourMoved(f64),
}

impl ProjectArea {
    pub fn of(input: &PlanArea, plan: &AreaPlan) -> Self {
        let mut input = input.clone();
        input.name = plan.name.clone();
        input.picture = plan.picture.clone();
        if let Some(steps) = &mut input.steps {
            steps.sort_unstable();
            steps.dedup();
        }
        Self {
            input,
            share: saved_share(plan.share),
            share_estimated: plan.warnings.contains(&PlanWarning::ShareEstimated),
            size: plan.size,
            several_colours: plan.warnings.contains(&PlanWarning::SeveralColours),
            note: None,
            not_visible: plan.not_visible.clone(),
            leave_out: LeaveOut::default(),
            steps: plan.steps.iter().map(ProjectStep::of).collect(),
        }
    }

    pub fn name(&self) -> &str {
        &self.input.name
    }

    fn on(&self, shelf: &Shelf<'_>) -> AreaPlan {
        let steps: Vec<_> = self
            .steps
            .iter()
            .map(|s| s.on(self.name(), shelf))
            .collect();
        let mut warnings = Vec::new();
        if self.several_colours {
            warnings.push(PlanWarning::SeveralColours);
        }
        let has = |step: &Step| self.steps.iter().any(|s| s.step == *step);
        let mut left_out = self.not_visible.clone();
        // Before they were saved, only chosen steps could be left out.
        left_out.extend(self.input.steps.iter().flatten());
        left_out.sort_unstable();
        left_out.dedup();
        left_out.retain(|step| !has(step));
        if !left_out.is_empty() {
            warnings.push(PlanWarning::StepsLeftOut(left_out.clone()));
        }
        if self.share_estimated {
            warnings.push(PlanWarning::ShareEstimated);
        }
        warnings.extend(steps_alike(&steps));
        AreaPlan {
            name: self.input.name.clone(),
            picture: self.input.picture.clone(),
            note: self.note.clone(),
            surface: self.input.surface,
            material: self.input.material,
            share: self.share,
            size: self.size,
            paints: used_paints(steps.iter(), shelf.paints),
            steps,
            not_visible: left_out,
            suggestion: None,
            is_chosen: self.input.steps.is_some(),
            warnings,
        }
    }

    fn check(&self) -> Result<(), String> {
        if !(self.share > 0.0 && self.share <= 1.0) {
            return Err("share must be above 0 and at most 1".into());
        }
        check_note(self.note.as_deref())?;
        if self.steps.is_empty() {
            return Err("it has no steps".into());
        }
        let is_known = self.steps.iter().all(|s| Step::ALL.contains(&s.step));
        if !is_known || !self.steps.is_sorted_by(|a, b| a.step < b.step) {
            return Err("each step may be there once, in the order shadow, base, highlight, dry_brush, edges".into());
        }
        for step in &self.steps {
            step.check()
                .map_err(|e| format!("step {}: {e}", step.step.name()))?;
        }
        Ok(())
    }
}

impl ProjectEffect {
    /// The strokes in the picture with this label.
    pub fn strokes(&self, label: &str) -> &[Stroke] {
        let here = self.places.iter().find(|b| same_name(&b.picture, label));
        here.map_or(&[], |b| &b.strokes)
    }

    fn on(&self, shelf: &Shelf<'_>) -> EffectPlan {
        let steps = self.steps.iter();
        EffectPlan {
            effect: self.effect,
            how_much: self.how_much,
            has_gloss: has_gloss(shelf.paints),
            steps: steps.map(|s| s.on(self.effect.name(), shelf)).collect(),
        }
    }

    fn check(&self, labels: &HashSet<String>) -> Result<(), String> {
        if self.places.is_empty() {
            return Err("places is empty".into());
        }
        let mut seen = HashSet::new();
        for here in &self.places {
            let label = here.picture.trim().to_lowercase();
            let place = |e: &str| format!("picture {}: {e}", here.picture);
            if !labels.contains(&label) {
                return Err(place("the project has no such picture"));
            }
            if !seen.insert(label) {
                return Err(place("it is there twice"));
            }
            if !adds_any(&here.strokes) {
                return Err(place("no stroke adds anything"));
            }
        }
        let steps: Vec<_> = self.steps.iter().map(|s| s.step).collect();
        let all = self.effect.steps();
        let is_known = steps.iter().all(|s| all.contains(s));
        if !is_known || steps.first() != all.first() || !steps.is_sorted_by(|a, b| a < b) {
            return Err(format!("its steps are {}", step_names(all)));
        }
        for step in &self.steps {
            step.check()
                .map_err(|e| format!("step {}: {e}", step.step.name()))?;
        }
        Ok(())
    }
}

fn no_step(of: &Owner, steps: &[ProjectStep], step: Step) -> String {
    let names: Vec<_> = steps.iter().map(|s| s.step.name()).collect();
    format!(
        "{of} has no step {}. Its steps: {}",
        step.name(),
        names.join(", ")
    )
}

fn check_note(note: Option<&str>) -> Result<(), String> {
    match note {
        Some(note) if note.trim().is_empty() => Err("note is empty".into()),
        _ => Ok(()),
    }
}

pub(crate) fn check_name(name: &str) -> Result<(), String> {
    let length = name.trim().chars().count();
    if length == 0 {
        return Err("the project has no name. Give one, for example \"Knight\"".into());
    }
    if length > LONGEST_NAME {
        return Err(format!(
            "the name is too long. Use at most {LONGEST_NAME} characters"
        ));
    }
    Ok(())
}

/// A place in a plan.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StepAt {
    #[serde(flatten)]
    pub of: Owner,
    pub step: Step,
}

impl StepAt {
    pub fn area(name: &str, step: Step) -> Self {
        let of = Owner::Area(name.to_owned());
        Self { of, step }
    }
}

impl std::fmt::Display for StepAt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", self.of, self.step.name())
    }
}

/// The first step that is neither done nor optional.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Next {
    #[serde(flatten)]
    pub at: StepAt,
    /// Open optional steps before it in the same area.
    pub optional_before: Vec<Step>,
    pub then: Option<StepAt>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Progress {
    pub done: usize,
    /// Without optional steps.
    pub total: usize,
    pub optional_done: usize,
}

/// A step that was marked, and its paints that are not owned.
#[derive(Clone, Debug)]
pub struct Marked {
    pub at: StepAt,
    pub not_owned: Vec<ResolvedPaint>,
}

/// A paint to buy for one step.
#[derive(Clone, Debug)]
pub struct Want {
    pub paint: ResolvedPaint,
    pub needed: bool,
    pub at: StepAt,
}

fn as_text<S: Serializer>(problem: &Option<PictureProblem>, to: S) -> Result<S::Ok, S::Error> {
    problem.as_ref().map(ToString::to_string).serialize(to)
}

/// A saved picture and what is wrong with its copy.
#[derive(Clone, Debug, Serialize)]
pub struct PictureState {
    pub label: String,
    pub kind: PictureKind,
    pub added: String,
    /// Areas that are measured in it.
    pub areas: Vec<String>,
    #[serde(serialize_with = "as_text")]
    pub problem: Option<PictureProblem>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<ModelState>,
}

/// What a picture of a model shows.
#[derive(Clone, Debug, Serialize)]
pub struct ModelState {
    pub side: Side,
    pub folder: String,
    /// Names of the hidden parts.
    pub hidden: Vec<String>,
}

impl ModelState {
    fn of(view: &ModelView) -> Self {
        let hidden = view.hidden_parts().into_iter();
        Self {
            side: view.side(),
            folder: view.folder.clone(),
            hidden: hidden.map(str::to_owned).collect(),
        }
    }
}

/// A project with everything that depends on the current shelf.
#[derive(Clone, Debug)]
pub struct View {
    pub name: String,
    pub finished: bool,
    pub note: Option<String>,
    pub plan: PaintPlan,
    pub progress: Progress,
    pub next: Option<Next>,
    /// Open optional steps, if nothing else is open.
    pub only_optional: Vec<StepAt>,
    pub shelf_changes: Vec<(StepAt, ShelfChange)>,
    pub pictures: Vec<PictureState>,
}

pub(crate) fn today() -> String {
    jiff::ZonedDateTime::now().date().to_string()
}

fn now() -> String {
    let now = Timestamp::now().as_second();
    Timestamp::from_second(now).map_or_else(|_| String::new(), |t| t.to_string())
}

impl ProjectPicture {
    /// The name of the file beside the picture that holds what is seen in it.
    pub(crate) fn shape_file(&self) -> Option<String> {
        self.model.as_ref()?;
        let (name, _) = self.file.split_once('.')?;
        Some(format!("{name}-shape.png"))
    }

    fn of(new: &Labelled, picture: &Picture) -> Self {
        let end = picture
            .format
            .extensions_str()
            .first()
            .copied()
            .unwrap_or("img");
        Self {
            label: new.label.clone(),
            kind: new.kind,
            model: new.model.as_ref().map(|m| m.view.clone()),
            file: format!("{}.{end}", &picture.id[..16]),
            id: picture.id.clone(),
            added: today(),
        }
    }
}

impl Project {
    /// All areas of the plan's request must be planned.
    pub fn new(
        name: &str,
        note: Option<&str>,
        inputs: &[PlanArea],
        pictures: &Pictures,
        plan: &PaintPlan,
    ) -> Result<Self, String> {
        let mut project = Self::without_areas(name, note, pictures)?;
        let areas = inputs.iter().zip(&plan.areas);
        project.areas = areas.map(|(i, area)| ProjectArea::of(i, area)).collect();
        Ok(project)
    }

    /// A project whose areas follow later.
    pub fn without_areas(
        name: &str,
        note: Option<&str>,
        pictures: &Pictures,
    ) -> Result<Self, String> {
        check_name(name)?;
        let mut project = Self {
            version: VERSION,
            name: name.trim().to_owned(),
            created: today(),
            changed: now(),
            finished: false,
            note: None,
            pictures: Vec::new(),
            areas: Vec::new(),
            effects: Vec::new(),
        };
        project.add_pictures(pictures);
        project.set_note(None, note.unwrap_or_default())?;
        Ok(project)
    }

    /// Adds the pictures that are not there yet. One of a model that was drawn again names the new
    /// place of the model.
    pub fn add_pictures(&mut self, pictures: &Pictures) {
        for new in &pictures.list {
            let Ok(picture) = &new.picture else { continue };
            match self.pictures.iter_mut().find(|p| p.id == new.id) {
                None => self.pictures.push(ProjectPicture::of(new, picture)),
                Some(known) => {
                    if let Some(drawn) = new.model.as_ref().filter(|m| m.shape.is_some()) {
                        known.model = Some(drawn.view.clone());
                    }
                }
            }
        }
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let file: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        match file.get("version") {
            Some(v) if v.as_u64() == Some(VERSION) => {}
            Some(v) => return Err(format!("version is {v}, but only {VERSION} is supported")),
            None => return Err(format!("\"version\": {VERSION} is missing")),
        }
        find_problem(&file)?;
        let project = Self::deserialize(&file).map_err(|e| e.to_string())?;
        project.check()?;
        Ok(project)
    }

    pub fn to_json(&self) -> String {
        let text = serde_json::to_string_pretty(self).expect("a project is always valid JSON");
        compact(&text)
    }

    fn check(&self) -> Result<(), String> {
        check_name(&self.name)?;
        check_note(self.note.as_deref())?;
        let is_date = |text: &str| text.len() == 10 && text.parse::<Date>().is_ok();
        if !is_date(&self.created) {
            return Err("created must be a date such as 2026-12-29".into());
        }
        if self.changed.parse::<Timestamp>().is_err() {
            return Err("changed must be a time such as 2026-12-30T19:12:04Z".into());
        }
        let mut labels = HashSet::new();
        let mut ids = HashSet::new();
        for (index, picture) in self.pictures.iter().enumerate() {
            let place = |e: String| format!("picture {} ({}): {e}", index + 1, picture.label);
            check_label(&picture.label).map_err(place)?;
            if !labels.insert(picture.label.trim().to_lowercase()) || !ids.insert(&picture.id) {
                return Err(place("the label or id is used twice".into()));
            }
            let plain = |c: char| c.is_ascii_alphanumeric() || c == '.';
            if !picture.file.chars().all(plain) || picture.file.starts_with('.') {
                return Err(place("file must be a file name without folder".into()));
            }
            if !is_date(&picture.added) {
                return Err(place("added must be a date such as 2026-12-29".into()));
            }
            if let Some(model) = &picture.model {
                model.check().map_err(|e| place(format!("model: {e}")))?;
            }
        }
        let mut names = HashSet::new();
        for (index, area) in self.areas.iter().enumerate() {
            let place = |e: String| format!("area {} ({}): {e}", index + 1, area.name());
            if area.name().trim().is_empty() || !names.insert(area.name().trim().to_lowercase()) {
                return Err(place("the name is empty or used twice".into()));
            }
            let picture = area.input.picture.as_deref();
            let known = picture.is_some_and(|p| labels.contains(&p.trim().to_lowercase()));
            if !area.input.outlines.is_empty() && !known {
                return Err(place("it does not name one of the pictures".into()));
            }
            area.check().map_err(place)?;
        }
        for effect in &self.effects {
            let place = |e: String| format!("effect {}: {e}", effect.effect.name());
            effect.check(&labels).map_err(place)?;
        }
        if !self.effects.is_sorted_by(|a, b| a.effect < b.effect) {
            return Err(
                "each effect may be there once, in the order glaze, chips, rust, mud, blood".into(),
            );
        }
        Ok(())
    }

    pub(crate) fn touch(&mut self) {
        self.changed = now();
    }

    pub fn area(&self, name: &str) -> Result<usize, String> {
        let found = self.areas.iter().position(|a| same_name(a.name(), name));
        found.ok_or_else(|| {
            if self.areas.is_empty() {
                return format!("\"{}\" has no areas yet", self.name);
            }
            let names: Vec<_> = self.areas.iter().map(ProjectArea::name).collect();
            format!(
                "\"{}\" has no area \"{name}\". Its areas: {}",
                self.name,
                names.join(", ")
            )
        })
    }

    pub fn effect(&self, effect: Effect) -> Result<usize, String> {
        let found = self.effects.iter().position(|e| e.effect == effect);
        found.ok_or_else(|| {
            let name = effect.name();
            if self.effects.is_empty() {
                return format!("\"{}\" has no effect {name}. It has none yet", self.name);
            }
            let names: Vec<_> = self.effects.iter().map(|e| e.effect.name()).collect();
            format!(
                "\"{}\" has no effect {name}. Its effects: {}",
                self.name,
                names.join(", ")
            )
        })
    }

    /// The area or effect as it is called in the project, and its steps.
    fn steps_of(&self, of: &Owner) -> Result<(Owner, &[ProjectStep]), String> {
        Ok(match of {
            Owner::Area(name) => {
                let area = &self.areas[self.area(name)?];
                (Owner::Area(area.name().to_owned()), &area.steps)
            }
            Owner::Effect(effect) => (of.clone(), &self.effects[self.effect(*effect)?].steps),
        })
    }

    /// All areas and then all effects, with their steps.
    fn all_steps(&self) -> impl Iterator<Item = (StepAt, &ProjectStep)> {
        let areas = self.areas.iter().flat_map(|area| {
            let steps = area.steps.iter();
            steps.map(|s| (StepAt::area(area.name(), s.step), s))
        });
        let effects = self.effects.iter().flat_map(|own| {
            let at = |step| StepAt {
                of: Owner::Effect(own.effect),
                step,
            };
            own.steps.iter().map(move |s| (at(s.step), s))
        });
        areas.chain(effects)
    }

    pub fn saved_step(&self, at: &StepAt) -> Option<&ProjectStep> {
        let (_, steps) = self.steps_of(&at.of).ok()?;
        steps.iter().find(|s| s.step == at.step)
    }

    pub fn step_mut(&mut self, at: &StepAt) -> Option<&mut ProjectStep> {
        let steps = match &at.of {
            Owner::Area(name) => {
                let index = self.area(name).ok()?;
                &mut self.areas[index].steps
            }
            Owner::Effect(effect) => {
                let index = self.effect(*effect).ok()?;
                &mut self.effects[index].steps
            }
        };
        steps.iter_mut().find(|s| s.step == at.step)
    }

    fn step(&mut self, at: &StepAt) -> Result<(StepAt, &mut ProjectStep), String> {
        let (of, steps) = self.steps_of(&at.of)?;
        let missing = no_step(&of, steps, at.step);
        let at = StepAt { of, step: at.step };
        let step = self.step_mut(&at).ok_or(missing)?;
        Ok((at, step))
    }

    /// A step with today's shelf.
    pub fn step_on(&self, at: &StepAt, shelf: &Shelf<'_>) -> Result<PlanStep, String> {
        let (of, steps) = self.steps_of(&at.of)?;
        let step = steps.iter().find(|s| s.step == at.step);
        let step = step.ok_or_else(|| no_step(&of, steps, at.step))?;
        Ok(step.on(&of.to_string(), shelf))
    }

    /// The colour that the recipe of a step comes as near to as possible.
    pub fn wanted_at(&self, at: &StepAt) -> Result<Lab, String> {
        let (of, steps) = self.steps_of(&at.of)?;
        let own = steps.iter().find(|s| s.step == at.step);
        let own = own.ok_or_else(|| no_step(&of, steps, at.step))?;
        match &own.paint {
            Some(paint) => Err(format!(
                "{of} {} uses {} {} as it is, so there is no colour to mix",
                at.step.name(),
                paint.code,
                paint.name
            )),
            None => Ok(own.aim()),
        }
    }

    fn picture(&self, label: &str) -> Result<usize, String> {
        let found = self
            .pictures
            .iter()
            .position(|p| same_name(&p.label, label));
        found.ok_or_else(|| {
            let labels: Vec<_> = self.pictures.iter().map(|p| p.label.as_str()).collect();
            match labels.as_slice() {
                [] => format!("\"{}\" has no pictures", self.name),
                labels => format!(
                    "\"{}\" has no picture \"{label}\". Its pictures: {}",
                    self.name,
                    labels.join(", ")
                ),
            }
        })
    }

    pub fn find_picture(&self, label: &str) -> Result<&ProjectPicture, String> {
        Ok(&self.pictures[self.picture(label)?])
    }

    /// Names of the areas that are outlined in this picture.
    pub fn areas_in(&self, label: &str) -> Vec<String> {
        let is_in = |a: &&ProjectArea| {
            let own = a.input.picture.as_deref();
            !a.input.outlines.is_empty() && own.is_some_and(|p| same_name(p, label))
        };
        let areas = self.areas.iter().filter(is_in);
        areas.map(|a| a.name().to_owned()).collect()
    }

    /// Pictures that areas are measured in.
    pub fn is_used(&self, picture: &ProjectPicture) -> bool {
        !self.areas_in(&picture.label).is_empty()
    }

    pub fn relabel_picture(
        &mut self,
        label: &str,
        new_label: Option<&str>,
        kind: Option<PictureKind>,
    ) -> Result<(), String> {
        let index = self.picture(label)?;
        if new_label.is_none() && kind.is_none() {
            return Err(format!(
                "nothing to change for the picture \"{label}\". Give new_label or kind"
            ));
        }
        if let Some(new) = new_label {
            check_label(new)?;
            let new = new.trim();
            let mut others = self.pictures.iter().enumerate();
            if others.any(|(i, p)| i != index && same_name(&p.label, new)) {
                return Err(format!(
                    "another picture already has the label \"{new}\". Choose another label"
                ));
            }
            for area in &mut self.areas {
                if area
                    .input
                    .picture
                    .as_deref()
                    .is_some_and(|p| same_name(p, label))
                {
                    area.input.picture = Some(new.to_owned());
                }
            }
            for here in self.effects.iter_mut().flat_map(|e| &mut e.places) {
                if same_name(&here.picture, label) {
                    new.clone_into(&mut here.picture);
                }
            }
            self.pictures[index].label = new.to_owned();
        }
        self.pictures[index].kind = kind.unwrap_or(self.pictures[index].kind);
        Ok(())
    }

    /// What was brushed in it goes too. Returns the effects that are gone then.
    pub fn remove_picture(&mut self, label: &str) -> Result<Vec<Effect>, String> {
        let index = self.picture(label)?;
        let areas = self.areas_in(label);
        if !areas.is_empty() {
            return Err(format!(
                "the picture \"{label}\" cannot be removed, because these areas are measured in it: {}. First take them from another picture or give them a colour with project_replan",
                areas.join(", ")
            ));
        }
        for effect in &mut self.effects {
            effect.places.retain(|b| !same_name(&b.picture, label));
        }
        let gone = self.effects.iter().filter(|e| e.places.is_empty());
        let gone = gone.map(|e| e.effect).collect();
        self.effects.retain(|e| !e.places.is_empty());
        self.pictures.remove(index);
        Ok(gone)
    }

    /// Replaces the note of the project or an area. Empty text removes it.
    pub fn set_note(&mut self, area: Option<&str>, text: &str) -> Result<(), String> {
        let note = Some(text.trim().to_owned()).filter(|t| !t.is_empty());
        match area {
            Some(area) => {
                let index = self.area(area)?;
                self.areas[index].note = note;
            }
            None => self.note = note,
        }
        Ok(())
    }

    pub fn mark(
        &mut self,
        wanted: &StepRef,
        done: bool,
        shelf: &Shelf<'_>,
    ) -> Result<Vec<Marked>, String> {
        let steps = match wanted.step {
            Some(step) => vec![step],
            None => {
                let (_, steps) = self.steps_of(&wanted.of)?;
                steps.iter().map(|s| s.step).collect()
            }
        };
        let mut marked = Vec::new();
        for step in steps {
            let of = wanted.of.clone();
            let (at, step) = self.step(&StepAt { of, step })?;
            if done && !step.done {
                step.use_bought(shelf);
            }
            step.done = done;
            let recipe = step.recipe.iter().flat_map(|r| &r.ingredients);
            let paints = recipe.map(|i| &i.paint).chain(&step.paint);
            let not_owned = paints.map(|p| shelf.find(p)).filter(|p| done && !p.owned);
            marked.push(Marked {
                not_owned: not_owned.collect(),
                at,
            });
        }
        Ok(marked)
    }

    /// Makes an offered recipe or the user's own the recipe of a step.
    pub fn choose_recipe<M: PigmentMixer>(
        &mut self,
        mixer: &M,
        shelf: &Shelf<'_>,
        own: &OwnRecipe,
    ) -> Result<StepAt, String> {
        let (at, step) = self.step(&own.at)?;
        let problem = |e: String| format!("the recipe for {at} cannot be used: {e}");
        if let Some(paint) = &step.paint {
            return Err(problem(format!(
                "the step uses {} {} as it is. Change it with project_replan instead",
                paint.code, paint.name
            )));
        }
        let ingredients = own.read(shelf).map_err(problem)?;
        let predicted = predict(mixer, &ingredients)
            .ok_or_else(|| problem("a paint has no colour value".into()))?;
        let recipe = Recipe {
            delta_e: delta_e(step.aim(), predicted),
            predicted,
            ingredients,
        };
        let recipe = SavedRecipe::of(&recipe, None);
        let current = step.recipe.iter().filter(|r| r.is_same(&recipe));
        if let Some(from) = current.filter_map(|r| r.from).next()
            && (from != RecipeFrom::Tool || step.advice != Advice::Buy)
        {
            return Ok(at);
        }
        let mut offered = step.recipe.iter().chain(&step.alternatives);
        let offered = offered.find(|r| r.is_same(&recipe)).cloned();
        match offered {
            Some(offered) => step.choose_saved(offered, RecipeFrom::Alternative, shelf),
            None => step.choose_saved(recipe, RecipeFrom::Own, shelf),
        }
        Ok(at)
    }

    /// The steps that are not done, each with the paints that it is mixed from now.
    pub fn open_mixes(&self) -> impl Iterator<Item = (StepAt, impl Iterator<Item = &SavedPaint>)> {
        let open = self
            .all_steps()
            .filter(|(_, step)| !step.done && !step.is_waiting());
        open.filter_map(|(at, step)| {
            let parts = &step.recipe.as_ref()?.ingredients;
            Some((at, parts.iter().map(|i| &i.paint)))
        })
    }

    /// Lets a step wait for a paint to buy. Until then it has the recipe that it has now.
    pub fn wait_for(&mut self, shelf: &Shelf<'_>, wanted: &ToBuy) -> Result<StepAt, String> {
        let (at, step) = self.step(&wanted.at)?;
        let problem = |e: String| format!("{at} cannot wait for this paint: {e}");
        if let Some(paint) = &step.paint {
            return Err(problem(format!(
                "the step uses {} {} as it is. Change it with project_replan instead",
                paint.code, paint.name
            )));
        }
        if step.done {
            return Err(problem("the step is done".into()));
        }
        let (paint, mix) = wanted.read(shelf).map_err(problem)?;
        step.wait_for(&paint, &mix, None);
        Ok(at)
    }

    /// The open steps that need a paint, with the colour that each is to have.
    pub fn needing(&self, paint: &ResolvedPaint) -> Vec<(StepAt, Needed)> {
        let steps = self.all_steps().filter(|(_, step)| step.needs(paint));
        let own = paint.lab().unwrap_or_default();
        let wanted = |s: &ProjectStep| {
            let colour = s.aim.as_ref().map_or(own, Colour::lab);
            let waits = s.is_waiting() || s.recipe.is_none();
            let recipe = s.recipe.as_ref().filter(|_| !waits);
            let off_by = recipe.map(|r| r.delta_e);
            // The colour of a paint that is for a mix says nothing about how near the mix is.
            let for_mix = s.recipe.as_ref().filter(|_| !s.suggested_mix.is_empty());
            let off_by = off_by.or_else(|| Some(for_mix?.delta_e));
            Needed {
                colour,
                off_by: off_by.unwrap_or_else(|| delta_e(colour, own)),
            }
        };
        steps.map(|(at, step)| (at, wanted(step))).collect()
    }

    /// Does without a paint in all open steps that need it, and names them.
    pub fn replace_paint<M: PigmentMixer>(
        &mut self,
        mixer: &M,
        shelf: &Shelf<'_>,
        paint: &ResolvedPaint,
        with: &With,
    ) -> Result<Vec<StepAt>, String> {
        let needing = self.needing(paint);
        if needing.is_empty() {
            return Err(format!("no open step needs {}", paint.label()));
        }
        let wanted: Vec<Needed> = needing.iter().map(|(_, w)| *w).collect();
        let mixes = best_mixes(mixer, &others(shelf.paints, paint), &wanted);
        for (index, (at, wanted)) in needing.iter().enumerate() {
            let (_, step) = self.step(at)?;
            let mix = mixes.get(index);
            let allows = |colour: Option<Lab>| colour.is_some_and(|c| wanted.allows(c));
            let only_mixed =
                |new: &ResolvedPaint| !allows(new.lab()) && allows(mix.map(|mix| mix.predicted));
            match (with, mix) {
                (With::Paint(new), _) if step.paint.is_some() => {
                    step.use_as_it_is(new);
                    if at.of.area().is_none() {
                        step.source = Source::Given;
                    }
                }
                (With::Paint(new), mix) if !only_mixed(new) => step.wait_for(new, &[], mix),
                (_, Some(mix)) if step.paint.is_none() => {
                    step.choose(mix, RecipeFrom::Alternative, shelf);
                    let gone = |s: &mut SavedPaint| paint.is_same(&s.vendor, &s.code);
                    step.suggested.take_if(gone);
                }
                _ => {
                    return Err(format!(
                        "{} cannot be mixed from owned paints for {at}",
                        paint.label()
                    ));
                }
            }
            let uses_it = |r: &SavedRecipe| {
                let mut all = r.ingredients.iter().map(|i| &i.paint);
                all.any(|p| paint.is_same(&p.vendor, &p.code))
            };
            step.alternatives.retain(|r| !uses_it(r));
            let planned = match (with, at.of.area()) {
                (With::Paint(new), Some(name)) if step.paint.is_some() => Some((new, name)),
                _ => None,
            };
            if let Some((new, name)) = planned {
                let index = self.area(name)?;
                self.areas[index].input.paint = Some(SavedPaint::of(new).to_ref());
            }
        }
        Ok(needing.into_iter().map(|(at, _)| at).collect())
    }

    pub fn progress(&self) -> Progress {
        let steps = || self.all_steps().map(|(_, step)| step);
        Progress {
            done: steps().filter(|s| s.done && !s.optional).count(),
            total: steps().filter(|s| !s.optional).count(),
            optional_done: steps().filter(|s| s.done && s.optional).count(),
        }
    }

    fn open_steps(&self, optional: bool) -> impl Iterator<Item = StepAt> {
        let steps = self.all_steps();
        let open = steps.filter(move |(_, s)| !s.done && s.optional == optional);
        open.map(|(at, _)| at)
    }

    pub fn next(&self) -> Option<Next> {
        let mut open = self.open_steps(false);
        let at = open.next()?;
        let before = |o: &StepAt| o.of == at.of && o.step < at.step;
        let optional = self.open_steps(true).filter(before);
        Some(Next {
            optional_before: optional.map(|o| o.step).collect(),
            then: open.next(),
            at,
        })
    }

    pub fn done_steps(&self) -> Vec<StepAt> {
        let done = self.all_steps().filter(|(_, s)| s.done);
        done.map(|(at, _)| at).collect()
    }

    /// Paints for open steps that are not owned, in the order of the plan.
    pub fn to_buy(&self, shelf: &Shelf<'_>) -> Vec<Want> {
        let mut wants = Vec::new();
        for (at, step) in self.all_steps() {
            let own = step.to_buy(shelf).into_iter();
            wants.extend(own.map(|(paint, needed)| Want {
                paint,
                needed,
                at: at.clone(),
            }));
        }
        wants
    }

    /// The pictures with areas, which together show the whole plan.
    pub fn outlined_pictures(&self) -> impl Iterator<Item = &ProjectPicture> {
        let pictures = self.pictures.iter();
        pictures.filter(|p| self.is_used(p))
    }

    /// The areas in this picture with their planned colours, the later ones on top, and the names of
    /// those whose colour is not known.
    pub fn coats(&self, plans: &[AreaPlan], label: &str) -> (Vec<(&str, Coat)>, Vec<String>) {
        let here = self.areas_in(label);
        let mut coats = Vec::new();
        let mut unknown = Vec::new();
        for area in self.areas.iter().filter(|a| here.contains(&a.input.name)) {
            let name = &area.input.name;
            let plan = plans.iter().find(|p| p.name == *name);
            match plan.and_then(AreaPlan::tones) {
                Some(tones) => {
                    let coat = Coat {
                        leave_out: area.leave_out.clone(),
                        ..Coat::new(tones, &area.input.outlines)
                    };
                    coats.push((name.as_str(), coat));
                }
                None => unknown.push(name.clone()),
            }
        }
        (coats, unknown)
    }

    /// The project with today's shelf. `pictures` has the opened copies.
    pub fn view<M: PigmentMixer>(
        &self,
        mixer: &M,
        shelf: &Shelf<'_>,
        pictures: &[OpenedPicture],
    ) -> View {
        let areas: Vec<_> = self.areas.iter().map(|a| a.on(shelf)).collect();
        let mut shown = Vec::new();
        let mut states = Vec::new();
        for picture in &self.pictures {
            let copy = pictures.iter().find(|(label, _)| *label == picture.label);
            let used = self.areas_in(&picture.label);
            if let Some((_, Ok(Some(copy)))) = copy
                && !used.is_empty()
            {
                let outlined = self.areas.iter().filter(|a| used.contains(&a.input.name));
                shown.push(PlanPicture {
                    label: picture.label.clone(),
                    picture: copy.clone(),
                    outlined: outlined
                        .map(|a| Outlined {
                            name: a.input.name.clone(),
                            outlines: a.input.outlines.clone(),
                            planned: true,
                        })
                        .collect(),
                    model: None,
                });
            }
            states.push(PictureState {
                label: picture.label.clone(),
                kind: picture.kind,
                added: picture.added.clone(),
                areas: used,
                problem: copy.and_then(|(_, copy)| copy.as_ref().err().cloned()),
                model: picture.model.as_ref().map(ModelState::of),
            });
        }
        let wants = self.to_buy(shelf).into_iter();
        let list = group(wants.map(|w| (w.paint, w.needed, w.at.to_string())));
        let listed = |group: Vec<(ResolvedPaint, Vec<String>)>| {
            let paints = group.into_iter();
            paints
                .map(|(paint, targets)| ListedPaint { paint, targets })
                .collect()
        };
        let [needed, optional] = list.map(listed);
        let mut shelf_changes = Vec::new();
        for (at, step) in self.all_steps() {
            let own = step.shelf_changes(mixer, shelf).into_iter();
            shelf_changes.extend(own.map(|change| (at.clone(), change)));
        }
        let next = self.next();
        View {
            name: self.name.clone(),
            finished: self.finished,
            note: self.note.clone(),
            plan: PaintPlan::new(
                shown,
                areas,
                self.effects.iter().map(|e| e.on(shelf)).collect(),
                ShoppingList { needed, optional },
                shelf.paints,
            ),
            progress: self.progress(),
            only_optional: match next {
                Some(_) => Vec::new(),
                None => self.open_steps(true).collect(),
            },
            next,
            shelf_changes,
            pictures: states,
        }
    }
}

/// Lists each paint once: first those that anything needs, then the others.
pub(crate) fn group<T>(
    wants: impl Iterator<Item = (ResolvedPaint, bool, T)>,
) -> [Vec<(ResolvedPaint, Vec<T>)>; 2] {
    let mut all: Vec<(ResolvedPaint, bool, Vec<T>)> = Vec::new();
    for (paint, needed, reason) in wants {
        match all
            .iter_mut()
            .find(|(p, ..)| p.is_same(&paint.vendor, &paint.code))
        {
            Some((_, is_needed, reasons)) => {
                *is_needed |= needed;
                reasons.push(reason);
            }
            None => all.push((paint, needed, vec![reason])),
        }
    }
    let (needed, optional): (Vec<_>, Vec<_>) = all.into_iter().partition(|(_, needed, _)| *needed);
    [needed, optional].map(|g| g.into_iter().map(|(paint, _, r)| (paint, r)).collect())
}

/// The paints with their whole drops. Each paint is owned and can be mixed.
pub(crate) fn read_ingredients(
    ingredients: &[OwnIngredient],
    shelf: &Shelf<'_>,
) -> Result<Vec<(ResolvedPaint, u64)>, String> {
    if !(1..=MAX_PAINTS).contains(&ingredients.len()) {
        return Err(format!(
            "it needs 1 to {MAX_PAINTS} paints. Save anything else as a note"
        ));
    }
    let find = |ingredient: &OwnIngredient| match look_up(shelf.paints, &ingredient.paint) {
        Lookup::One(paint) => Ok(paint),
        other => Err(no_match(&ingredient.paint, &other).to_string()),
    };
    let paints = ingredients
        .iter()
        .map(find)
        .collect::<Result<Vec<_>, _>>()?;
    // First of all, so that nobody is told to add a paint that cannot be in the mix anyway.
    let mut mixable = paints.iter().filter(|p| p.mixable);
    if let Some(first) = mixable.next()
        && let Some(other) =
            mixable.find(|p| !first.mixes_with(p) && !first.is_same(&p.vendor, &p.code))
    {
        return Err(two_series(first, other));
    }
    let mut read: Vec<(ResolvedPaint, u64)> = Vec::new();
    for (ingredient, paint) in ingredients.iter().zip(paints) {
        let label = paint.label();
        if !paint.owned {
            return Err(format!(
                "{label} is not owned. If the user has it, add it with shelf_add first"
            ));
        }
        if !paint.mixable {
            return Err(format!(
                "{label} is {} and cannot be mixed. Save it as a note",
                paint.product_type.name()
            ));
        }
        if paint.lab().is_none() {
            return Err(format!(
                "{label} has no colour value. Set its measured_colour with shelf_update"
            ));
        }
        if read
            .iter()
            .any(|(p, _)| p.is_same(&paint.vendor, &paint.code))
        {
            return Err(format!("{label} is there twice. Add its drops together"));
        }
        let drops = ingredient.drops;
        if !(1.0..=1000.0).contains(&drops) || drops.fract() != 0.0 {
            return Err(format!(
                "{drops} drops of {label}. Drops are whole numbers from 1. Save anything else as a note"
            ));
        }
        read.push((paint.clone(), drops as u64));
    }
    Ok(read)
}

pub(crate) fn two_series(first: &ResolvedPaint, second: &ResolvedPaint) -> String {
    let no_range = |paint: &ResolvedPaint| {
        format!(
            "{} has no range, and only paints of one range are mixed. Set its range with shelf_update",
            paint.label()
        )
    };
    match (first.series(), second.series()) {
        (Some(a), Some(b)) => format!(
            "{} is {a} and {} is {b}. Paints of different series are never mixed",
            first.name, second.name
        ),
        (None, _) => no_range(first),
        (_, None) => no_range(second),
    }
}

impl OwnRecipe {
    fn read(&self, shelf: &Shelf<'_>) -> Result<Vec<Ingredient>, String> {
        let read = read_ingredients(&self.ingredients, shelf)?;
        let divisor = read
            .iter()
            .fold(0, |all, (_, drops)| common_divisor(all, *drops));
        let total: u64 = read.iter().map(|(_, drops)| drops / divisor).sum();
        if total > u64::from(MAX_DROPS) {
            return Err(format!(
                "it has {total} drops, and at most {MAX_DROPS} are allowed. Save it as a note instead"
            ));
        }
        let ingredient = |(paint, drops): (ResolvedPaint, u64)| Ingredient {
            paint,
            drops: (drops / divisor) as u8,
        };
        Ok(read.into_iter().map(ingredient).collect())
    }
}

pub(crate) fn common_divisor(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { common_divisor(b, a % b) }
}

/// Finds the first area, step or picture that cannot be read, to name its place.
fn find_problem(file: &Value) -> Result<(), String> {
    let list = |value: &Value, name: &str| -> Vec<Value> {
        let list = value.get(name).and_then(Value::as_array);
        list.cloned().unwrap_or_default()
    };
    let text = |value: Option<&Value>| value.and_then(Value::as_str).unwrap_or("?").to_owned();
    for (index, picture) in list(file, "pictures").iter().enumerate() {
        ProjectPicture::deserialize(picture).map_err(|e| {
            format!(
                "picture {} ({}): {e}",
                index + 1,
                text(picture.get("label"))
            )
        })?;
    }
    for (index, area) in list(file, "areas").iter().enumerate() {
        let name = text(area.get("input").and_then(|i| i.get("name")));
        let place = format!("area {} ({name})", index + 1);
        for (index, step) in list(area, "steps").iter().enumerate() {
            let name = text(step.get("step"));
            ProjectStep::deserialize(step)
                .map_err(|e| format!("{place}: step {} ({name}): {e}", index + 1))?;
        }
        for (step, strokes) in area
            .get("leave_out")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            for (index, stroke) in strokes.as_array().into_iter().flatten().enumerate() {
                Stroke::deserialize(stroke)
                    .map_err(|e| format!("{place}: leave_out {step}: stroke {}: {e}", index + 1))?;
            }
        }
        ProjectArea::deserialize(area).map_err(|e| format!("{place}: {e}"))?;
    }
    for effect in &list(file, "effects") {
        let place = format!("effect {}", text(effect.get("effect")));
        for here in &list(effect, "places") {
            let place = format!("{place}: picture {}", text(here.get("picture")));
            for (index, stroke) in list(here, "strokes").iter().enumerate() {
                Stroke::deserialize(stroke)
                    .map_err(|e| format!("{place}: stroke {}: {e}", index + 1))?;
            }
        }
        for step in &list(effect, "steps") {
            let name = text(step.get("step"));
            ProjectStep::deserialize(step).map_err(|e| format!("{place}: step {name}: {e}"))?;
        }
        ProjectEffect::deserialize(effect).map_err(|e| format!("{place}: {e}"))?;
    }
    Ok(())
}

/// Puts short lists and objects on one line, so that colours and outlines stay readable.
fn compact(pretty: &str) -> String {
    const WIDTH: usize = 110;
    let lines: Vec<&str> = pretty.lines().collect();
    let indent = |line: &str| line.len() - line.trim_start().len();
    let mut out = String::new();
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        let mut joined = line.to_owned();
        let mut end = at;
        if line.ends_with(['[', '{']) {
            while joined.len() <= WIDTH {
                end += 1;
                let Some(next) = lines.get(end) else { break };
                let closes = indent(next) == indent(line);
                if !joined.ends_with('[') && !next.trim_start().starts_with(']') {
                    joined.push(' ');
                }
                joined.push_str(next.trim_start());
                if closes {
                    break;
                }
            }
        }
        if joined.len() <= WIDTH {
            out.push_str(&joined);
            at = end + 1;
        } else {
            out.push_str(line);
            at += 1;
        }
        out.push('\n');
    }
    out
}
