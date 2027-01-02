//! What to offer for a colour that no owned recipe comes near: owned recipes that are wrong in
//! different ways, and paints to buy that get closer. All values that decide this are here.

use crate::{
    advice::{Ingredient, Recipe, Stock, TargetResult},
    catalogue::ResolvedPaint,
    colour::{GREY, Lab, Uniform, chroma, delta_e, hue_turn, large_difference},
    mixer::PigmentMixer,
    solver::{self, Choice, MAX_PAINTS, Mixable, Verdict, each_recipe, ratios},
};

/// How far the hue may be from the wanted one, in degrees.
const SAME_HUE: f64 = 30.0;
/// How much closer a compromise must be to justify another paint, in the value that is compared.
const ANOTHER_PAINT: f64 = 4.0;
/// How much further away than the closest way another one may be, as a factor.
const STILL_NEAR: f64 = 1.25;
/// How much closer in lightness, or in chroma, another way is than the closest one.
const CLOSER_IN_LIGHTNESS: f64 = 2.0;
const CLOSER_IN_CHROMA: f64 = 3.0;
/// How much closer than every way a paint to buy is.
const WORTH_BUYING: f64 = 1.0;
/// How much closer than the pure paint its mix with an owned one is.
const WORTH_MIXING: f64 = 2.0;
/// From this lightness on, a colour is called bright instead of dark.
const BRIGHT: f64 = 50.0;

/// What a way to a colour is best in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BestIn {
    Overall,
    Darkness,
    Vividness,
}

impl BestIn {
    /// For a sentence or a picture, for example "closest in darkness".
    pub fn name(self, wanted: Lab) -> &'static str {
        match self {
            Self::Overall => "closest overall",
            Self::Darkness if is_bright(wanted) => "closest in brightness",
            Self::Darkness => "closest in darkness",
            Self::Vividness => "most vivid",
        }
    }
}

pub fn is_bright(wanted: Lab) -> bool {
    wanted.l >= BRIGHT
}

fn has_hue(wanted: Lab) -> bool {
    chroma(wanted) >= GREY
}

/// Whether the colour is of the wanted colour family. A grey has none.
fn is_same_hue(wanted: Lab, offered: Lab) -> bool {
    !has_hue(wanted) || (chroma(offered) >= GREY && hue_turn(wanted, offered).abs() <= SAME_HUE)
}

/// The smallest values for 1, 2 and 3 paints, with what has them.
struct Smallest<T>([Option<(f64, T)>; MAX_PAINTS]);

impl<T> Smallest<T> {
    fn new() -> Self {
        Self(std::array::from_fn(|_| None))
    }

    fn offer(&mut self, value: f64, paints: usize, item: impl FnOnce() -> T) {
        let best = &mut self.0[paints - 1];
        if best.as_ref().is_none_or(|(least, _)| value < least - 1e-9) {
            *best = Some((value, item()));
        }
    }

    /// The smallest value that is worth its paints.
    fn take(self) -> Option<(f64, T)> {
        let all = self.0.into_iter().flatten();
        all.reduce(|simple, more| {
            if simple.0 - more.0 >= ANOTHER_PAINT {
                more
            } else {
                simple
            }
        })
    }
}

fn apart_in_lightness(a: Lab, b: Lab) -> f64 {
    (a.l - b.l).abs()
}

fn apart_in_chroma(a: Lab, b: Lab) -> f64 {
    (chroma(a) - chroma(b)).abs()
}

/// Whether another way is worth showing beside the closest one.
fn is_closer_in_lightness(wanted: Lab, closest: Lab, other: Lab) -> bool {
    apart_in_lightness(wanted, closest) - apart_in_lightness(wanted, other) >= CLOSER_IN_LIGHTNESS
}

fn is_closer_in_chroma(wanted: Lab, closest: Lab, other: Lab) -> bool {
    has_hue(wanted)
        && chroma(closest) < chroma(wanted)
        && apart_in_chroma(wanted, closest) - apart_in_chroma(wanted, other) >= CLOSER_IN_CHROMA
}

/// One to three ways to each colour, the closest first. Empty without paints.
pub(crate) fn ways<M: PigmentMixer>(
    mixer: &M,
    paints: &[Mixable],
    targets: &[Lab],
) -> Vec<Vec<solver::Recipe>> {
    if targets.is_empty() {
        return Vec::new();
    }
    let uniform: Vec<Uniform> = targets.iter().map(|t| Uniform::of(*t)).collect();
    let recipe = |target: Lab, predicted: Lab, ingredients: &[(usize, u8)]| solver::Recipe {
        ingredients: ingredients.to_vec(),
        predicted,
        delta_e: delta_e(target, predicted),
    };

    let mut of_hue: Vec<_> = targets.iter().map(|_| Smallest::new()).collect();
    let mut of_any: Vec<_> = targets.iter().map(|_| Smallest::new()).collect();
    each_recipe(mixer, paints, |predicted, ingredients| {
        let own = Uniform::of(predicted);
        for (index, target) in targets.iter().enumerate() {
            let distance = uniform[index].distance(own);
            let item = || recipe(*target, predicted, ingredients);
            of_any[index].offer(distance, ingredients.len(), item);
            if is_same_hue(*target, predicted) {
                of_hue[index].offer(distance, ingredients.len(), item);
            }
        }
    });
    let closest: Vec<_> = of_hue.into_iter().map(Smallest::take).collect();

    let mut in_lightness: Vec<_> = targets.iter().map(|_| Smallest::new()).collect();
    let mut in_chroma: Vec<_> = targets.iter().map(|_| Smallest::new()).collect();
    each_recipe(mixer, paints, |predicted, ingredients| {
        let own = Uniform::of(predicted);
        for (index, target) in targets.iter().enumerate() {
            let Some((least, _)) = &closest[index] else {
                continue;
            };
            let is_near = uniform[index].distance(own) <= least * STILL_NEAR;
            if !is_near || !is_same_hue(*target, predicted) {
                continue;
            }
            let item = || recipe(*target, predicted, ingredients);
            let value = apart_in_lightness(*target, predicted);
            in_lightness[index].offer(value, ingredients.len(), item);
            let value = apart_in_chroma(*target, predicted);
            in_chroma[index].offer(value, ingredients.len(), item);
        }
    });

    let others = in_lightness.into_iter().zip(in_chroma);
    let all = targets.iter().zip(closest).zip(of_any).zip(others);
    all.map(|(((target, closest), of_any), (in_lightness, in_chroma))| {
        let Some((_, closest)) = closest else {
            return of_any
                .take()
                .into_iter()
                .map(|(_, recipe)| recipe)
                .collect();
        };
        let from = closest.predicted;
        let dark = in_lightness.take().map(|(_, recipe)| recipe);
        let dark = dark.filter(|r| is_closer_in_lightness(*target, from, r.predicted));
        let vivid = in_chroma.take().map(|(_, recipe)| recipe);
        let vivid = vivid.filter(|r| is_closer_in_chroma(*target, from, r.predicted));
        let vivid = vivid.filter(|v| dark.as_ref().is_none_or(|d| d.ingredients != v.ingredients));
        [Some(closest), dark, vivid].into_iter().flatten().collect()
    })
    .collect()
}

/// Replaces the choices that are not near with compromises.
pub(crate) fn settle<M: PigmentMixer>(
    mixer: &M,
    paints: &[Mixable],
    choices: Vec<(Lab, &mut Choice)>,
) {
    let mut far = choices;
    far.retain(|(_, choice)| Verdict::of(choice.recommended.delta_e) == Verdict::OutOfReach);
    let targets: Vec<Lab> = far.iter().map(|(target, _)| *target).collect();
    for ((_, choice), ways) in far.into_iter().zip(ways(mixer, paints, &targets)) {
        let mut ways = ways.into_iter();
        if let Some(closest) = ways.next() {
            choice.recommended = closest;
            choice.alternatives = ways.collect();
        }
    }
}

/// What each of these recipes for a colour that is not reached is best in, by colour and number of
/// paints. Not every one is best in something.
fn best_in(wanted: Lab, recipes: &[(Lab, usize)]) -> Vec<Vec<BestIn>> {
    let mut best = vec![Vec::new(); recipes.len()];
    let least = |value: &dyn Fn(Lab) -> f64| {
        let mut smallest = Smallest::new();
        for (index, (colour, paints)) in recipes.iter().enumerate() {
            smallest.offer(value(*colour), *paints, || index);
        }
        smallest.take().map(|(_, index)| index)
    };
    let Some(closest) = least(&|c| large_difference(wanted, c)) else {
        return best;
    };
    best[closest].push(BestIn::Overall);
    let from = recipes[closest].0;
    if let Some(index) = least(&|c| apart_in_lightness(wanted, c))
        && is_closer_in_lightness(wanted, from, recipes[index].0)
    {
        best[index].push(BestIn::Darkness);
    }
    if let Some(index) = least(&|c| apart_in_chroma(wanted, c))
        && is_closer_in_chroma(wanted, from, recipes[index].0)
    {
        best[index].push(BestIn::Vividness);
    }
    best
}

impl TargetResult {
    pub fn is_far(&self) -> bool {
        self.verdict == Some(Verdict::OutOfReach)
    }

    /// What the recommended recipe and the alternatives are best in, in this order. Empty for a
    /// colour that is reached.
    pub fn best_in(&self) -> Vec<Vec<BestIn>> {
        let Some(wanted) = self.target.lab().filter(|_| self.is_far()) else {
            return Vec::new();
        };
        let recipes = self.recommended.iter().chain(&self.alternatives);
        let recipes: Vec<_> = recipes
            .map(|r| (r.predicted, r.ingredients.len()))
            .collect();
        best_in(wanted, &recipes)
    }
}

impl TargetResult {
    /// What to call the recommended recipe and each alternative, in this order.
    pub fn labels(&self) -> Vec<String> {
        let recipes = self.recommended.iter().chain(&self.alternatives);
        let best = self.best_in();
        let label = |index: usize| {
            let wanted = self.target.lab();
            let best = best.get(index).map_or(&[][..], Vec::as_slice);
            let names = wanted
                .into_iter()
                .flat_map(|w| best.iter().map(move |b| b.name(w)));
            let names = names.collect::<Vec<_>>().join(" and ");
            match (names.as_str(), index) {
                ("", 0) if self.is_far() => "Best available mix".into(),
                ("", 0) => "Recommended".into(),
                ("", _) => format!("Alternative {index}"),
                _ => capitalised(&names),
            }
        };
        recipes.enumerate().map(|(index, _)| label(index)).collect()
    }
}

fn capitalised(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

/// The paint of a recipe that has to be bought.
pub fn to_buy(recipe: &Recipe) -> Option<&ResolvedPaint> {
    let mut paints = recipe.ingredients.iter().map(|i| &i.paint);
    paints.find(|p| !p.owned)
}

pub(crate) fn pure(wanted: Lab, paint: &ResolvedPaint) -> Option<Recipe> {
    let predicted = paint.lab()?;
    Some(Recipe {
        ingredients: vec![Ingredient {
            paint: paint.clone(),
            drops: 1,
        }],
        predicted,
        delta_e: delta_e(wanted, predicted),
    })
}

/// The closest paint to buy of the series of the user, pure or with one owned paint, and the
/// closest one of the other maker, if they are closer than all `ways`. `taken` is a match or what
/// the user took, and stands for its series, in the same place.
pub(crate) fn closer<M: PigmentMixer>(
    mixer: &M,
    stock: &Stock<'_>,
    wanted: Lab,
    ways: impl Iterator<Item = Lab>,
    taken: Option<Recipe>,
) -> Vec<Recipe> {
    let least = ways.map(|way| large_difference(wanted, way));
    let least = least.fold(f64::INFINITY, f64::min);
    let is_closer = |found: &(f64, Recipe)| least - found.0 >= WORTH_BUYING;
    let own = own_series(mixer, stock, wanted).filter(is_closer);
    let other = closest_pure(wanted, stock.for_sale_of_other()).filter(is_closer);
    let mut all: Vec<Recipe> = [own, other].into_iter().flatten().map(|(_, r)| r).collect();
    if let Some(taken) = taken {
        let series = |r: &Recipe| to_buy(r).and_then(ResolvedPaint::series);
        let own = series(&taken);
        match all.iter().position(|r| series(r) == own) {
            Some(index) => all[index] = taken,
            None if own.is_some_and(|own| own == stock.own) => {
                all.truncate(1);
                all.insert(0, taken);
            }
            None => {
                all.truncate(1);
                all.push(taken);
            }
        }
    }
    all
}

fn closest_pure<'a>(
    wanted: Lab,
    paints: impl Iterator<Item = (&'a ResolvedPaint, Lab)>,
) -> Option<(f64, Recipe)> {
    let near = paints.filter(|(_, colour)| is_same_hue(wanted, *colour));
    let near = near.map(|(paint, colour)| (large_difference(wanted, colour), paint));
    let (distance, paint) = near.min_by(|a, b| a.0.total_cmp(&b.0))?;
    Some((distance, pure(wanted, paint)?))
}

/// A paint to buy and an owned one, with their drops.
type Parts<'a> = [(&'a ResolvedPaint, u8); 2];

fn own_series<M: PigmentMixer>(mixer: &M, stock: &Stock<'_>, wanted: Lab) -> Option<(f64, Recipe)> {
    let unmixed = closest_pure(wanted, stock.for_sale());
    let uniform = Uniform::of(wanted);
    let owned: Vec<_> = stock
        .usable
        .iter()
        .map(|(paint, colour)| (*paint, mixer.pigment(*colour, paint.learned.as_ref())))
        .collect();
    let ratios = ratios(2);
    let mut best: Option<(f64, Lab, Parts<'_>)> = None;
    for (new, colour) in stock.for_sale() {
        let pigment = mixer.pigment(colour, new.learned.as_ref());
        for (paint, own) in owned.iter().filter(|(p, _)| p.mixes_with(new)) {
            for drops in &ratios {
                let mix = mixer.mix(&[(&pigment, drops[0]), (own, drops[1])]);
                let distance = uniform.distance(Uniform::of(mix));
                let wins = best
                    .as_ref()
                    .is_none_or(|(least, ..)| distance < least - 1e-9);
                if wins && is_same_hue(wanted, mix) {
                    best = Some((distance, mix, [(new, drops[0]), (paint, drops[1])]));
                }
            }
        }
    }
    let is_worth = |mixed: f64| {
        let unmixed = unmixed.as_ref().map(|(distance, _)| distance - mixed);
        unmixed.is_none_or(|closer| closer >= WORTH_MIXING)
    };
    match best {
        Some((distance, predicted, parts)) if is_worth(distance) => {
            let ingredients = parts.map(|(paint, drops)| Ingredient {
                paint: paint.clone(),
                drops,
            });
            let recipe = Recipe {
                ingredients: ingredients.to_vec(),
                predicted,
                delta_e: delta_e(wanted, predicted),
            };
            Some((distance, recipe))
        }
        _ => unmixed,
    }
}

/// Adds the paints to buy to each result that is not reached.
pub(crate) fn add_closer<M: PigmentMixer>(
    mixer: &M,
    stock: &Stock<'_>,
    results: &mut [TargetResult],
) {
    for result in results.iter_mut().filter(|r| r.is_far()) {
        let Some(wanted) = result.target.lab() else {
            continue;
        };
        let taken = result.suggested_mix.clone().or_else(|| {
            let suggested = result.suggested.as_ref()?;
            pure(wanted, &suggested.paint)
        });
        let ways = result.recommended.iter().chain(&result.alternatives);
        let ways = ways.map(|r| r.predicted);
        result.closer = closer(mixer, stock, wanted, ways, taken);
    }
}
