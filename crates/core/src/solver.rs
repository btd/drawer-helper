//! Finds the closest whole-drop recipes and chooses which to offer.

use std::sync::Arc;

use crate::{
    colour::{Lab, delta_e},
    compromise::settle,
    learning::Learned,
    mixer::PigmentMixer,
};

pub const MAX_DROPS: u8 = 6;
pub const MAX_PAINTS: usize = 3;

/// How much closer a recipe must be to justify another paint. Provisional: not yet tested with
/// real paint.
pub const THIRD_PAINT_MARGIN: f64 = 1.5;

/// Largest delta E of a close match. Provisional.
pub const CLOSE_LIMIT: f64 = 2.0;
/// Largest delta E of a near match. Provisional.
pub const NEAR_LIMIT: f64 = 5.0;

/// Differences this small are rounding, so such recipes count as equally close.
const EQUAL: f64 = 1e-9;

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Close,
    Near,
    OutOfReach,
}

impl Verdict {
    pub fn of(delta_e: f64) -> Self {
        if delta_e <= CLOSE_LIMIT {
            Self::Close
        } else if delta_e <= NEAR_LIMIT {
            Self::Near
        } else {
            Self::OutOfReach
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Recipe {
    /// Index of each paint in the list given to `closest_recipes`, and its drops.
    pub ingredients: Vec<(usize, u8)>,
    pub predicted: Lab,
    pub delta_e: f64,
}

impl Recipe {
    pub fn drops(&self) -> u8 {
        self.ingredients.iter().map(|(_, drops)| drops).sum()
    }

    pub fn paints(&self) -> impl Iterator<Item = usize> {
        self.ingredients.iter().map(|(paint, _)| *paint)
    }
}

/// A paint that recipes can use. Only paints of one series are mixed.
#[derive(Clone, Debug, PartialEq)]
pub struct Mixable {
    pub colour: Lab,
    pub learned: Option<Arc<Learned>>,
    pub series: usize,
}

/// The closest recipe for 1, 2 and 3 paints.
pub type Closest = [Option<Recipe>; MAX_PAINTS];

/// Checks every allowed recipe for every target. Between equally close recipes, fewer drops win,
/// then the paint that comes first in `paints`.
pub fn closest_recipes<M: PigmentMixer>(
    mixer: &M,
    paints: &[Mixable],
    targets: &[Lab],
) -> Vec<Closest> {
    let mut search = Search {
        targets,
        found: vec![Closest::default(); targets.len()],
    };
    each_recipe(mixer, paints, |mix, ingredients| {
        search.offer(mix, ingredients);
    });
    search.found
}

pub(crate) fn each_recipe<M: PigmentMixer>(
    mixer: &M,
    paints: &[Mixable],
    mut offer: impl FnMut(Lab, &[(usize, u8)]),
) {
    let pigment = |p: &Mixable| mixer.pigment(p.colour, p.learned.as_ref());
    let pigments: Vec<_> = paints.iter().map(pigment).collect();
    let same_series = |a: usize, b: usize| paints[a].series == paints[b].series;
    let ratios = [ratios(1), ratios(2), ratios(3)];
    for (a, first) in pigments.iter().enumerate() {
        offer(mixer.mix(&[(first, 1)]), &[(a, 1)]);
        for (b, second) in pigments.iter().enumerate().skip(a + 1) {
            if !same_series(a, b) {
                continue;
            }
            for r in &ratios[1] {
                let mix = mixer.mix(&[(first, r[0]), (second, r[1])]);
                offer(mix, &[(a, r[0]), (b, r[1])]);
            }
            for (c, third) in pigments.iter().enumerate().skip(b + 1) {
                if !same_series(a, c) {
                    continue;
                }
                for r in &ratios[2] {
                    let mix = mixer.mix(&[(first, r[0]), (second, r[1]), (third, r[2])]);
                    offer(mix, &[(a, r[0]), (b, r[1]), (c, r[2])]);
                }
            }
        }
    }
}

/// CIEDE2000 divides the lightness difference by at most 1.75, so mixes further away in lightness
/// cannot be within the limit.
fn too_far(target: Lab, mix: Lab, limit: f64) -> bool {
    (mix.l - target.l).abs() / 1.75 > limit + EQUAL
}

struct Search<'a> {
    targets: &'a [Lab],
    found: Vec<Closest>,
}

impl Search<'_> {
    fn offer(&mut self, predicted: Lab, ingredients: &[(usize, u8)]) {
        for (target, found) in self.targets.iter().zip(&mut self.found) {
            let best = &mut found[ingredients.len() - 1];
            if best
                .as_ref()
                .is_some_and(|b| too_far(*target, predicted, b.delta_e))
            {
                continue;
            }
            let delta_e = delta_e(*target, predicted);
            let drops: u8 = ingredients.iter().map(|(_, d)| d).sum();
            let wins = best.as_ref().is_none_or(|best| {
                delta_e < best.delta_e - EQUAL
                    || (delta_e <= best.delta_e + EQUAL && drops < best.drops())
            });
            if wins {
                *best = Some(Recipe {
                    ingredients: ingredients.to_vec(),
                    predicted,
                    delta_e,
                });
            }
        }
    }
}

/// The recipe with the fewest paints that is at most `limit` away, and of those the closest.
pub fn simplest_near<M: PigmentMixer>(
    mixer: &M,
    paints: &[Mixable],
    target: Lab,
    limit: f64,
) -> Option<Recipe> {
    let found = closest_recipes(mixer, paints, &[target]).pop()?;
    found.into_iter().flatten().find(|r| r.delta_e <= limit)
}

/// Every way to share up to `MAX_DROPS` between `paints` paints, in lowest terms.
pub(crate) fn ratios(paints: usize) -> Vec<Vec<u8>> {
    fn fill(left: usize, drops: u8, current: &mut Vec<u8>, all: &mut Vec<Vec<u8>>) {
        if left == 0 {
            if current.iter().copied().reduce(gcd) == Some(1) {
                all.push(current.clone());
            }
            return;
        }
        for own in 1..=drops.saturating_sub(left as u8 - 1) {
            current.push(own);
            fill(left - 1, drops - own, current, all);
            current.pop();
        }
    }
    let mut all = Vec::new();
    fill(paints, MAX_DROPS, &mut Vec::new(), &mut all);
    all.sort_by_key(|r| r.iter().sum::<u8>());
    all
}

pub(crate) fn gcd(a: u8, b: u8) -> u8 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// More recipes for one colour are not looked through.
pub const MAX_RECIPES: usize = 4;

#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub recommended: Recipe,
    /// Made of clearly different paints, closest first.
    pub alternatives: Vec<Recipe>,
    /// Delta E of the closest recipe that is worth its paints, and of the closest one with at most
    /// two paints.
    pub closest: f64,
    pub simpler: f64,
}

impl Choice {
    /// Offers further recipes from `near`, which has the closest first.
    pub(crate) fn offer_different(&mut self, near: &[Recipe]) {
        let mut taken = vec![self.recommended.clone()];
        for recipe in near {
            if taken.len() == MAX_RECIPES {
                break;
            }
            if taken.iter().all(|t| is_different(t, recipe)) {
                taken.push(recipe.clone());
            }
        }
        self.alternatives = taken.split_off(1);
    }
}

/// Whether two recipes are different ways to a colour: each has another main paint, and they share
/// at most half of the paints of the smaller one.
pub fn is_different(a: &Recipe, b: &Recipe) -> bool {
    let shared = a.paints().filter(|p| b.paints().any(|q| q == *p)).count();
    main_paint(a) != main_paint(b) && shared * 2 <= a.ingredients.len().min(b.ingredients.len())
}

/// The paint with the most drops, and of several the first one.
fn main_paint(recipe: &Recipe) -> Option<usize> {
    let most = recipe.ingredients.iter().map(|(_, drops)| *drops).max()?;
    let mut paints = recipe.ingredients.iter();
    paints
        .find(|(_, drops)| *drops == most)
        .map(|(paint, _)| *paint)
}

/// Picks the recipe to recommend. Extra paints must earn their place.
pub fn choose(closest: Closest) -> Option<Choice> {
    let [one, two, three] = closest;
    let mut offered: Vec<Recipe> = [one, two].into_iter().flatten().collect();
    let least = |offered: &[Recipe]| offered.iter().map(|r| r.delta_e).min_by(f64::total_cmp);
    let simpler = least(&offered)?;
    offered.extend(three.filter(|r| simpler - r.delta_e >= THIRD_PAINT_MARGIN));

    let best = least(&offered)?;
    let index = (0..offered.len()).find(|i| {
        let own = offered[*i].delta_e;
        let beaten = |r: &Recipe| own - r.delta_e >= THIRD_PAINT_MARGIN;
        Verdict::of(own) == Verdict::of(best) && !offered[i + 1..].iter().any(beaten)
    })?;
    Some(Choice {
        recommended: offered.swap_remove(index),
        alternatives: Vec::new(),
        closest: best,
        simpler,
    })
}

/// The recommended recipe for each target, and different ways to it.
pub fn choices<M: PigmentMixer>(
    mixer: &M,
    paints: &[Mixable],
    targets: &[Lab],
) -> Vec<Option<Choice>> {
    let found = closest_recipes(mixer, paints, targets).into_iter();
    let mut choices: Vec<_> = found.map(choose).collect();
    let chosen = targets.iter().zip(&choices);
    let chosen: Vec<_> = chosen
        .filter_map(|(t, c)| Some((*t, c.as_ref()?)))
        .collect();
    let near = candidates(mixer, paints, &chosen);
    for (choice, near) in choices.iter_mut().flatten().zip(near) {
        choice.offer_different(&near);
    }
    let all = targets.iter().zip(&mut choices);
    let all = all.filter_map(|(target, choice)| Some((*target, choice.as_mut()?)));
    settle(mixer, paints, all.collect());
    choices
}

/// How much further away than the closest recipe a recipe may be when it saves paints or is a
/// different way to the colour.
pub const SHARING_MARGIN: f64 = 1.5;

/// The recipes that can replace the recommended one: the best one for each set of paints, with the
/// verdict of the closest recipe. Closest first.
pub fn candidates<M: PigmentMixer>(
    mixer: &M,
    paints: &[Mixable],
    targets: &[(Lab, &Choice)],
) -> Vec<Vec<Recipe>> {
    struct Wish {
        target: Lab,
        verdict: Verdict,
        limit: f64,
        simpler: f64,
        found: Vec<Recipe>,
    }
    let mut wishes: Vec<Wish> = targets
        .iter()
        .map(|(target, choice)| Wish {
            target: *target,
            verdict: Verdict::of(choice.closest),
            limit: choice.closest + SHARING_MARGIN,
            simpler: choice.simpler,
            found: Vec::new(),
        })
        .collect();
    each_recipe(mixer, paints, |predicted, ingredients| {
        for wish in &mut wishes {
            if too_far(wish.target, predicted, wish.limit) {
                continue;
            }
            let delta_e = delta_e(wish.target, predicted);
            if delta_e > wish.limit
                || Verdict::of(delta_e) != wish.verdict
                || (ingredients.len() > 2 && wish.simpler - delta_e < THIRD_PAINT_MARGIN)
            {
                continue;
            }
            let recipe = || Recipe {
                ingredients: ingredients.to_vec(),
                predicted,
                delta_e,
            };
            // All ratios of a set follow each other, those with fewer drops first.
            match wish.found.last_mut() {
                Some(last) if last.paints().eq(ingredients.iter().map(|(p, _)| *p)) => {
                    if delta_e < last.delta_e - EQUAL {
                        *last = recipe();
                    }
                }
                _ => wish.found.push(recipe()),
            }
        }
    });
    wishes
        .into_iter()
        .map(|mut wish| {
            wish.found.sort_by(|a, b| {
                let by_paints = || a.paints().cmp(b.paints());
                a.delta_e.total_cmp(&b.delta_e).then_with(by_paints)
            });
            wish.found
        })
        .collect()
}
