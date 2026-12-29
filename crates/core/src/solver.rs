//! Finds the closest whole-drop recipes and chooses which to offer.

use crate::{
    colour::{Lab, delta_e},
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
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
}

/// The closest recipe for 1, 2 and 3 paints.
pub type Closest = [Option<Recipe>; MAX_PAINTS];

/// Checks every allowed recipe for every target. Between equally close recipes, fewer drops win,
/// then the paint that comes first in `paints`.
pub fn closest_recipes<M: PigmentMixer>(
    mixer: &M,
    paints: &[Lab],
    targets: &[Lab],
) -> Vec<Closest> {
    let pigments: Vec<_> = paints.iter().map(|c| mixer.pigment(*c)).collect();
    let mut search = Search {
        targets,
        found: vec![Closest::default(); targets.len()],
    };
    let ratios = [ratios(1), ratios(2), ratios(3)];
    for (a, first) in pigments.iter().enumerate() {
        search.offer(mixer.mix(&[(first, 1)]), &[(a, 1)]);
        for (b, second) in pigments.iter().enumerate().skip(a + 1) {
            for r in &ratios[1] {
                let mix = mixer.mix(&[(first, r[0]), (second, r[1])]);
                search.offer(mix, &[(a, r[0]), (b, r[1])]);
            }
            for (c, third) in pigments.iter().enumerate().skip(b + 1) {
                for r in &ratios[2] {
                    let mix = mixer.mix(&[(first, r[0]), (second, r[1]), (third, r[2])]);
                    search.offer(mix, &[(a, r[0]), (b, r[1]), (c, r[2])]);
                }
            }
        }
    }
    search.found
}

struct Search<'a> {
    targets: &'a [Lab],
    found: Vec<Closest>,
}

impl Search<'_> {
    fn offer(&mut self, predicted: Lab, ingredients: &[(usize, u8)]) {
        for (target, found) in self.targets.iter().zip(&mut self.found) {
            let best = &mut found[ingredients.len() - 1];
            if let Some(best) = best {
                // CIEDE2000 divides the lightness difference by at most 1.75, so this mix cannot win.
                if (predicted.l - target.l).abs() / 1.75 > best.delta_e + EQUAL {
                    continue;
                }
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

/// Every way to share up to `MAX_DROPS` between `paints` paints, in lowest terms.
fn ratios(paints: usize) -> Vec<Vec<u8>> {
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

fn gcd(a: u8, b: u8) -> u8 {
    if b == 0 { a } else { gcd(b, a % b) }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub recommended: Recipe,
    pub alternatives: Vec<Recipe>,
}

/// Picks the recipe to recommend. Extra paints must earn their place.
pub fn choose(closest: Closest) -> Option<Choice> {
    let [one, two, three] = closest;
    let mut offered: Vec<Recipe> = [one, two].into_iter().flatten().collect();
    let simpler = offered.iter().map(|r| r.delta_e).min_by(f64::total_cmp);
    if let (Some(three), Some(simpler)) = (three, simpler)
        && simpler - three.delta_e >= THIRD_PAINT_MARGIN
    {
        offered.push(three);
    }

    let best = offered.iter().map(|r| r.delta_e).min_by(f64::total_cmp)?;
    let index = (0..offered.len()).find(|i| {
        let own = offered[*i].delta_e;
        let beaten = |r: &Recipe| own - r.delta_e >= THIRD_PAINT_MARGIN;
        Verdict::of(own) == Verdict::of(best) && !offered[i + 1..].iter().any(beaten)
    })?;

    let recommended = offered[index].clone();
    let mut alternatives: Vec<Recipe> = Vec::new();
    let mut closest_so_far = f64::INFINITY;
    for (i, recipe) in offered.into_iter().enumerate() {
        let closer = recipe.delta_e < closest_so_far - EQUAL;
        closest_so_far = closest_so_far.min(recipe.delta_e);
        if closer && i != index {
            alternatives.push(recipe);
        }
    }
    Some(Choice {
        recommended,
        alternatives,
    })
}
