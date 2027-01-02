//! What measured mixes teach. The strengths are invented, as no real mix is measured yet.

mod common;

use std::sync::Arc;

use common::{
    PAINTER, Random, SHELF, far_colours, knight::Knight, lab, paint, painter_with_swatches,
    paints_with, store_with_mixes, test_colours, vallejo, write_mixes,
};
use paint_core::{
    advice::{Ingredient, Recipe, Target, TargetResult, Wanted, answer, predict},
    catalogue::ResolvedPaint,
    colour::{Lab, delta_e},
    learning::{Fit, Learned, MeasuredMix, Strength, Taught, learn},
    mix::try_mix,
    mixer::{KubelkaMunk, PigmentMixer},
    project::{OwnIngredient, Shelf},
    replacements::{Instead, Needed, replace},
    shelf::{PaintChange, ShelfStore},
    swatches::MixReading,
};

type Parts = Vec<(usize, u8)>;

fn normal(random: &mut Random) -> f64 {
    let length = (-2.0 * (1.0 - random.unit()).ln()).sqrt();
    length * (std::f64::consts::TAU * random.unit()).cos()
}

fn below(random: &mut Random, limit: usize) -> usize {
    (random.unit() * limit as f64) as usize
}

fn mix(colours: &[Lab], learned: &[Option<Arc<Learned>>], parts: &Parts) -> Lab {
    let pigment = |(paint, drops): &(usize, u8)| {
        let pigment = KubelkaMunk.pigment(colours[*paint], learned[*paint].as_ref());
        (pigment, *drops)
    };
    let pigments: Vec<_> = parts.iter().map(pigment).collect();
    let parts: Vec<_> = pigments.iter().map(|(p, drops)| (p, *drops)).collect();
    KubelkaMunk.mix(&parts)
}

/// Paints whose real strengths are known to the test only.
struct Bench {
    colours: Vec<Lab>,
    real: Vec<Option<Arc<Learned>>>,
    random: Random,
}

impl Bench {
    /// The owner's paints, each up to three times as strong or as weak as the model expects.
    fn new(seed: u64) -> Self {
        let paints = painter_with_swatches();
        let paints = paints.iter().filter(|p| p.owned && p.mixable);
        let colours: Vec<_> = paints.filter_map(|p| p.lab()).collect();
        let mut random = Random::new(seed);
        let most = 3_f64.ln();
        let mut learned = |paint| {
            let strength = (0.5 * normal(&mut random)).clamp(-most, most).exp();
            Some(strong(paint, strength))
        };
        Self {
            real: (0..colours.len()).map(&mut learned).collect(),
            colours,
            random,
        }
    }

    fn real(&self, parts: &Parts) -> Lab {
        mix(&self.colours, &self.real, parts)
    }

    /// The real colour as a photo shows it.
    fn measure(&mut self, parts: Parts) -> MeasuredMix {
        let real = self.real(&parts);
        let mut off = || 2.5 / 1.7 * normal(&mut self.random);
        let colour = Lab::new(
            (real.l + off()).clamp(0.0, 100.0),
            real.a + off(),
            real.b + off(),
        );
        MeasuredMix { parts, colour }
    }

    fn learn(&self, mixes: &[MeasuredMix]) -> Taught {
        let colours: Vec<_> = self.colours.iter().copied().map(Some).collect();
        learn(&colours, mixes)
    }

    /// How far the calculated colours are from the real one: without the mixes, and with them.
    fn errors(&self, taught: &Taught, parts: &Parts) -> (f64, f64) {
        let real = self.real(parts);
        let before = mix(&self.colours, &vec![None; self.colours.len()], parts);
        let after = mix(&self.colours, &taught.paints, parts);
        (delta_e(real, before), delta_e(real, after))
    }
}

fn strong(paint: usize, strength: f64) -> Arc<Learned> {
    Arc::new(Learned {
        paint,
        strength,
        group: Some(0),
        measured: Vec::new(),
    })
}

fn typical(errors: impl Iterator<Item = f64>) -> f64 {
    let mut errors: Vec<_> = errors.collect();
    errors.sort_by(f64::total_cmp);
    errors[errors.len() / 2]
}

/// At least half of the typical error is gone, and at most 1 in 10 mixes is clearly worse.
fn check(errors: &[(f64, f64)]) {
    let before = typical(errors.iter().map(|e| e.0));
    let after = typical(errors.iter().map(|e| e.1));
    let worse = errors.iter().filter(|(b, a)| *a > b + 1.0).count();
    println!(
        "{before:.2} -> {after:.2}, {worse} of {} worse",
        errors.len()
    );
    assert!(after * 2.0 <= before, "{before} {after}");
    assert!(worse * 10 <= errors.len(), "{worse} of {}", errors.len());
}

#[test]
fn one_mix_halves_the_error_of_other_ratios_of_its_paints() {
    let mut errors = Vec::new();
    for seed in 1..=80 {
        let mut bench = Bench::new(seed);
        let count = bench.colours.len();
        let first = below(&mut bench.random, count);
        let second = (first + 1 + below(&mut bench.random, count - 1)) % count;
        let mixed = bench.measure(vec![(first, 1), (second, 1)]);
        let taught = bench.learn(&[mixed]);
        for (a, b) in [(1, 3), (3, 1), (1, 2), (2, 1)] {
            errors.push(bench.errors(&taught, &vec![(first, a), (second, b)]));
        }
    }
    check(&errors);
}

#[test]
fn eight_paints_with_the_same_partner_teach_their_mixes_with_each_other() {
    let mut errors = Vec::new();
    for seed in 1..=16 {
        let mut bench = Bench::new(seed);
        let count = bench.colours.len();
        let partner = (0..count)
            .max_by(|a, b| bench.colours[*a].l.total_cmp(&bench.colours[*b].l))
            .unwrap();
        let start = below(&mut bench.random, count);
        let others = (0..count).map(|n| (start + n * 4) % count);
        let others: std::collections::BTreeSet<_> = others.filter(|p| *p != partner).collect();
        let others: Vec<_> = others.into_iter().take(8).collect();
        let mixes: Vec<_> = others
            .iter()
            .map(|paint| bench.measure(vec![(partner, 1), (*paint, 1)]))
            .collect();
        let taught = bench.learn(&mixes);
        for (index, a) in others.iter().enumerate() {
            for b in &others[..index] {
                errors.push(bench.errors(&taught, &vec![(*a, 1), (*b, 2)]));
            }
        }
    }
    check(&errors);
}

/// Red, yellow, blue, white, black.
fn colours() -> Vec<Lab> {
    ["#BE343A", "#F0C020", "#1A5098", "#FFFFFF", "#101010"]
        .map(common::hex)
        .to_vec()
}

fn taught(mixes: &[(Parts, Lab)]) -> Taught {
    let mixes = mixes.iter().cloned();
    let mixes: Vec<_> = mixes
        .map(|(parts, colour)| MeasuredMix { parts, colour })
        .collect();
    let colours: Vec<_> = colours().into_iter().map(Some).collect();
    learn(&colours, &mixes)
}

/// The colour of a mix in which the first paint is this strong.
fn with_strength(strength: f64, parts: &Parts) -> Lab {
    let learned = |paint| {
        let own = if paint == parts[0].0 { strength } else { 1.0 };
        Some(strong(paint, own))
    };
    mix(&colours(), &(0..5).map(learned).collect::<Vec<_>>(), parts)
}

fn plain(parts: &Parts) -> Lab {
    mix(&colours(), &vec![None; 5], parts)
}

fn strength(taught: &Taught, paint: usize) -> f64 {
    taught.paints[paint].as_ref().unwrap().strength
}

#[test]
fn a_strong_paint_is_recognised() {
    let parts = vec![(2, 1), (3, 1)];
    let taught = taught(&[(parts.clone(), with_strength(2.0, &parts))]);
    let (blue, white) = (strength(&taught, 2), strength(&taught, 3));
    // One mix only tells how they compare. Both are kept as usual as possible.
    assert!((1.5..=2.0).contains(&(blue / white)), "{blue} {white}");
    assert!((blue * white - 1.0).abs() < 0.1, "{blue} {white}");
    let words = |paint: usize| taught.paints[paint].as_ref().unwrap().in_words();
    assert_eq!(words(2), Some(Strength::Stronger));
    assert_eq!(words(3), Some(Strength::Weaker));
    assert!(taught.paints[0].is_none());
    assert_eq!(taught.fits, [Fit::Fits]);
}

#[test]
fn a_mix_as_calculated_teaches_that_all_is_as_expected() {
    let parts = vec![(2, 1), (3, 2)];
    let taught = taught(&[(parts.clone(), plain(&parts))]);
    for paint in [2, 3] {
        let learned = taught.paints[paint].as_ref().unwrap();
        assert_eq!(learned.strength, 1.0);
        assert_eq!(learned.in_words(), Some(Strength::AsExpected));
    }
}

#[test]
fn strengths_stay_within_their_limits() {
    let parts = vec![(4, 1), (3, 1)];
    for factor in [0.05, 20.0] {
        let colour = with_strength(factor, &parts);
        let taught = taught(&[(parts.clone(), colour)]);
        for paint in [3, 4] {
            let strength = strength(&taught, paint);
            assert!((0.2499..=4.001).contains(&strength), "{strength}");
        }
    }
}

#[test]
fn a_measured_mix_has_its_real_colour_in_any_order_and_amount() {
    let real = Lab::new(55.0, -3.0, -20.0);
    let taught = taught(&[(vec![(2, 1), (3, 2)], real)]);
    let now = |parts: Parts| mix(&colours(), &taught.paints, &parts);
    assert_eq!(now(vec![(2, 1), (3, 2)]), real);
    assert_eq!(now(vec![(3, 4), (2, 2)]), real);
    for other in [
        vec![(2, 2), (3, 1)],
        vec![(2, 1), (3, 1)],
        vec![(2, 1), (3, 2), (4, 1)],
    ] {
        assert_ne!(now(other), real);
    }
    assert_eq!(now(vec![(2, 1)]), colours()[2]);
}

#[test]
fn only_connected_paints_use_their_strengths() {
    let (blue, red) = (vec![(2, 1), (3, 1)], vec![(0, 1), (1, 1)]);
    let mut mixes = vec![
        (blue.clone(), with_strength(2.5, &blue)),
        (red.clone(), with_strength(0.4, &red)),
    ];
    let apart = taught(&mixes);
    let across = vec![(2, 1), (0, 2)];
    let now = |taught: &Taught, parts: &Parts| mix(&colours(), &taught.paints, parts);
    assert_eq!(now(&apart, &across), plain(&across));
    let unmeasured = vec![(2, 1), (4, 1)];
    assert_eq!(now(&apart, &unmeasured), plain(&unmeasured));
    let inside = vec![(2, 1), (3, 3)];
    assert_ne!(now(&apart, &inside), plain(&inside));
    // Another pair changes nothing for this one.
    let alone = taught(&mixes[..1]);
    assert_eq!(now(&apart, &inside), now(&alone, &inside));

    let bridge = vec![(3, 1), (1, 1)];
    mixes.push((bridge.clone(), plain(&bridge)));
    assert_ne!(now(&taught(&mixes), &across), plain(&across));
}

#[test]
fn a_mix_of_three_connects_all_of_them() {
    let parts = vec![(2, 1), (3, 2), (0, 1)];
    let taught = taught(&[(parts.clone(), with_strength(2.0, &parts))]);
    assert!(strength(&taught, 2) > strength(&taught, 3));
    let pair = vec![(2, 1), (0, 1)];
    assert_ne!(mix(&colours(), &taught.paints, &pair), plain(&pair));
}

#[test]
fn a_mix_that_nothing_explains_counts_only_for_its_own_recipe() {
    let green = Lab::new(50.0, -50.0, 40.0);
    let parts = vec![(0, 1), (3, 1)];
    let good = vec![(3, 1), (2, 1)];
    let taught = taught(&[
        (parts.clone(), green),
        (good.clone(), with_strength(0.5, &good)),
    ]);
    assert_eq!(taught.fits, [Fit::Alone, Fit::Fits]);
    let now = |parts: &Parts| mix(&colours(), &taught.paints, parts);
    assert_eq!(now(&parts), green);
    let red = taught.paints[0].as_ref().unwrap();
    assert_eq!((red.group, red.in_words(), red.strength), (None, None, 1.0));
    let other = vec![(0, 1), (3, 2)];
    assert_eq!(now(&other), plain(&other));
}

#[test]
fn a_mix_that_contradicts_the_others_is_named() {
    let ratios = [(1, 1), (1, 2), (2, 1), (1, 3)];
    let mut mixes: Vec<_> = ratios
        .map(|(a, b)| {
            let parts = vec![(4, a), (3, b)];
            let colour = with_strength(1.0, &parts);
            (parts, colour)
        })
        .to_vec();
    assert!(taught(&mixes).fits.iter().all(|f| *f == Fit::Fits));
    let wrong = vec![(4, 2), (3, 3)];
    mixes.push((wrong.clone(), with_strength(3.0, &wrong)));
    let fits = taught(&mixes).fits;
    assert_eq!(fits[4], Fit::Apart, "{fits:?}");
    assert!(fits[..4].iter().all(|f| *f == Fit::Fits), "{fits:?}");
}

#[test]
fn the_order_of_the_mixes_changes_nothing() {
    let mut bench = Bench::new(3);
    let pairs = [(0, 5), (5, 9), (1, 5), (9, 12), (20, 21), (1, 12)];
    let mixes: Vec<_> = pairs
        .iter()
        .map(|(a, b)| bench.measure(vec![(*a, 1), (*b, 2)]))
        .collect();
    let first = bench.learn(&mixes);
    for start in 1..mixes.len() {
        let mut other = mixes.clone();
        other.rotate_left(start);
        other.swap(0, 2);
        assert_eq!(bench.learn(&other).paints, first.paints);
    }
}

// With the paints of a shelf

fn ingredients(paints: &[ResolvedPaint], parts: &[(&str, u8)]) -> Vec<Ingredient> {
    let part = |(code, drops): &(&str, u8)| Ingredient {
        paint: paints.iter().find(|p| p.code == *code).unwrap().clone(),
        drops: *drops,
    };
    parts.iter().map(part).collect()
}

fn predicted(paints: &[ResolvedPaint], parts: &[(&str, u8)]) -> Lab {
    predict(&KubelkaMunk, &ingredients(paints, parts)).unwrap()
}

/// The colour of a mix in which the first paint is this strong.
fn stronger(paints: &[ResolvedPaint], strength: f64, parts: &[(&str, u8)]) -> Lab {
    let mut parts = ingredients(paints, parts);
    for (index, part) in parts.iter_mut().enumerate() {
        let own = if index == 0 { strength } else { 1.0 };
        part.paint.learned = Some(strong(index, own));
    }
    predict(&KubelkaMunk, &parts).unwrap()
}

fn find(paints: &[ResolvedPaint], wanted: Lab) -> TargetResult {
    let target = Target::new("any", Wanted::Colour(wanted));
    answer(&KubelkaMunk, paints, vec![target]).results.remove(0)
}

fn recipes(result: &TargetResult) -> impl Iterator<Item = &Recipe> {
    let first = result.recommended.iter().chain(&result.suggested_mix);
    first.chain(&result.alternatives).chain(&result.closer)
}

const BLUE: &str = "72.021";
const WHITE: &str = "72.001";

/// The shelf without a mix, and with one in which the blue is much stronger.
fn strong_blue() -> (tempfile::TempDir, Vec<ResolvedPaint>, Vec<ResolvedPaint>) {
    let plain = paints_with(&SHELF);
    let parts = vec![(BLUE, 1), (WHITE, 1)];
    let colour = stronger(&plain, 2.5, &parts);
    let (dir, store) = store_with_mixes(&SHELF, &[(parts, colour)]);
    (dir, plain, store.paints().unwrap())
}

#[test]
fn recipes_and_own_mixes_use_a_measured_mix() {
    let (_dir, plain, taught) = strong_blue();
    let pale = [(BLUE, 1), (WHITE, 3)];
    let real = stronger(&plain, 2.5, &pale);
    let (before, now) = (predicted(&plain, &pale), predicted(&taught, &pale));
    assert!(delta_e(now, real) * 2.0 < delta_e(before, real));

    let found = find(&taught, now);
    let best = found.recommended.as_ref().unwrap();
    assert!(best.delta_e < 0.01 && !best.is_measured(), "{found:?}");
    for recipe in recipes(&found) {
        assert_eq!(
            Some(recipe.predicted),
            predict(&KubelkaMunk, &recipe.ingredients)
        );
    }
    let old = find(&plain, now).recommended.unwrap();
    assert!(old.delta_e > 0.1, "{old:?}");

    let own = |paints: &[ResolvedPaint], parts: &[(&str, u8)]| {
        let part = |(code, drops): &(&str, u8)| OwnIngredient {
            paint: vallejo(code),
            drops: f64::from(*drops),
        };
        let parts: Vec<_> = parts.iter().map(part).collect();
        try_mix(&KubelkaMunk, &Shelf::new(paints), &parts, None).unwrap()
    };
    assert_eq!(own(&taught, &pale).predicted, now);

    // The measured mix itself has its real colour, also with twice the drops.
    let real = stronger(&plain, 2.5, &[(BLUE, 1), (WHITE, 1)]);
    let measured = own(&taught, &[(WHITE, 2), (BLUE, 2)]);
    assert!(delta_e(measured.predicted, real) < 0.5);
    let found = find(&taught, measured.predicted);
    assert!(found.recommended.unwrap().is_measured());

    // No mix connects these two.
    let other = [(BLUE, 1), ("72.005", 2)];
    assert_eq!(predicted(&taught, &other), predicted(&plain, &other));
}

#[test]
fn a_replacement_uses_a_measured_mix() {
    let (_dir, plain, taught) = strong_blue();
    let wanted = predicted(&taught, &[(BLUE, 1), (WHITE, 3)]);
    let mixed = |paints: &[ResolvedPaint]| {
        let paint = paints.iter().find(|p| p.code == "72.023").unwrap();
        let found = replace(&KubelkaMunk, paints, paint, &[Needed::from(wanted)]);
        let mut mixes = found.ways.iter().flat_map(|w| &w.mixed);
        let mix = mixes.next().map(|(_, recipe)| recipe.clone());
        mix.or_else(|| {
            found.ways.iter().find_map(|w| match &w.instead {
                Instead::Mix(recipe) => recipe.first().cloned(),
                Instead::Paint(_) => None,
            })
        })
    };
    assert!(mixed(&taught).unwrap().delta_e < 0.01);
    assert!(mixed(&plain).unwrap().delta_e > 0.1);
}

#[test]
fn a_paint_to_buy_uses_a_measured_mix() {
    let plain = paints_with(&PAINTER);
    let mut all = far_colours()
        .into_iter()
        .map(|wanted| (wanted, find(&plain, wanted)));
    let (wanted, recipe) = all
        .find_map(|(wanted, found)| {
            let mixed = found.closer.into_iter().find(|r| r.ingredients.len() == 2);
            Some((wanted, mixed?))
        })
        .unwrap();
    let [new, own] = [0, 1].map(|i| recipe.ingredients[i].paint.code.as_str());
    let parts = vec![(new, 2), (own, 1)];
    let colour = stronger(&plain, 0.7, &parts);
    let (_dir, store) = store_with_mixes(&PAINTER, &[(parts, colour)]);
    let taught = store.paints().unwrap();
    assert!(!paint(&store, new).owned && paint(&store, new).learned.is_some());

    let now = find(&taught, wanted);
    let mut pairs = 0;
    for recipe in &now.closer {
        let with_mixes = predict(&KubelkaMunk, &recipe.ingredients);
        assert_eq!(Some(recipe.predicted), with_mixes);
        let parts: Vec<_> = (recipe.ingredients.iter())
            .map(|i| (i.paint.code.as_str(), i.drops))
            .collect();
        if parts.len() == 2 && recipe.ingredients.iter().all(|i| i.paint.learned.is_some()) {
            assert_ne!(recipe.predicted, predicted(&plain, &parts));
            pairs += 1;
        }
    }
    assert_eq!(pairs, 1, "{now:?}");
}

#[test]
fn a_changed_colour_of_a_paint_changes_its_strength() {
    let (_dir, _, taught) = strong_blue();
    let (dir, store) = {
        let parts = vec![(BLUE, 1), (WHITE, 1)];
        let colour = stronger(&paints_with(&SHELF), 2.5, &parts);
        store_with_mixes(&SHELF, &[(parts, colour)])
    };
    let change = PaintChange {
        measured_colour: Some(Some(paint_core::colour::Colour::Hex("#0A2040".into()))),
        ..Default::default()
    };
    let updated = store.update(&vallejo(BLUE), change).unwrap();
    // The colour of the white is as before, although it counts for more now.
    assert_eq!(updated.also_changed, 0);
    let strength = |paints: &[ResolvedPaint]| {
        let paint = paints.iter().find(|p| p.code == BLUE).unwrap();
        paint.learned.as_ref().unwrap().strength
    };
    assert!(strength(&store.paints().unwrap()) < strength(&taught));

    // Without its photo nothing is left.
    write_mixes(dir.path(), &[]);
    assert!(store.paints().unwrap().iter().all(|p| p.learned.is_none()));
}

#[test]
fn a_mix_says_nothing_while_one_of_its_paints_cannot_be_mixed() {
    let parts = vec![(BLUE, 1), (WHITE, 1)];
    let (_dir, store) = store_with_mixes(&SHELF, &[(parts, Lab::new(50.0, 0.0, -20.0))]);
    let set = |kind| {
        let change = PaintChange {
            details: paint_core::shelf::Details {
                product_type: Some(kind),
                ..Default::default()
            },
            ..Default::default()
        };
        store.update(&vallejo(WHITE), change).unwrap();
        paint(&store, BLUE).learned.is_some()
    };
    assert!(paint(&store, BLUE).learned.is_some());
    assert!(!set(paint_core::catalogue::ProductType::Wash));
    assert!(set(paint_core::catalogue::ProductType::Matte));
}

#[test]
fn after_removing_a_mix_everything_is_as_before() {
    let (_dir, store) = store_with_mixes(
        &SHELF,
        &[
            (vec![(BLUE, 1), (WHITE, 1)], Lab::new(40.0, 0.0, -40.0)),
            (vec![(WHITE, 1), ("72.008", 2)], Lab::new(60.0, 30.0, 20.0)),
        ],
    );
    let mut knight = Knight::new();
    let mut all = |paints: Vec<ResolvedPaint>| {
        let colours = test_colours().into_iter().take(20);
        let recipes: Vec<_> = colours.map(|rgb| find(&paints, lab(rgb))).collect();
        knight.paints = paints;
        let project = knight.project("Knight", &knight.simple());
        format!("{recipes:?} {:?}", project.areas)
    };
    let plain = all(paints_with(&SHELF));
    assert_ne!(all(store.paints().unwrap()), plain);

    let removed = store.remove_readings("mixes.jpg", None).unwrap();
    assert!(removed.changed.is_empty(), "{:?}", removed.changed);
    assert_eq!(all(store.paints().unwrap()), plain);
}

// The list of mixes

/// Whites and blues under even light: two that agree, and what the caller adds.
fn listed(more: &[(Vec<(&str, u8)>, Lab)]) -> (tempfile::TempDir, ShelfStore, Vec<MixReading>) {
    let plain = paints_with(&SHELF);
    let mut mixes = Vec::new();
    for parts in [vec![(BLUE, 1), (WHITE, 1)], vec![(BLUE, 1), (WHITE, 3)]] {
        let colour = stronger(&plain, 2.5, &parts);
        mixes.push((parts, colour));
    }
    mixes.extend(more.iter().cloned());
    let (dir, store) = store_with_mixes(&SHELF, &mixes);
    let list = store.mixes().unwrap();
    (dir, store, list)
}

fn drops(mix: &MixReading) -> Vec<(&str, u8)> {
    let parts = mix.ingredients.iter();
    parts.map(|i| (i.paint.code.as_str(), i.drops)).collect()
}

#[test]
fn saved_mixes_are_listed_with_what_was_expected() {
    let plain = paints_with(&SHELF);
    let (_dir, store, list) = listed(&[]);
    assert_eq!(list.len(), 2);
    assert_eq!(drops(&list[0]), [(BLUE, 1), (WHITE, 1)]);
    assert_eq!(drops(&list[1]), [(BLUE, 1), (WHITE, 3)]);
    for mix in &list {
        assert_eq!(
            (mix.file.as_str(), mix.added.as_str()),
            ("mixes.jpg", "2027-01-02")
        );
        assert_eq!(
            (mix.used, mix.rough, mix.fit),
            (true, false, Some(Fit::Fits))
        );
        // As if nothing was learned, even though a strength is known now.
        assert_eq!(mix.expected, Some(predicted(&plain, &drops(mix))));
        assert!(mix.delta_e().unwrap() > 2.0);
        assert!(mix.difference().is_some());
    }
    let blue = paint(&store, BLUE).learned.unwrap();
    assert_eq!(blue.in_words(), Some(Strength::Stronger));
}

#[test]
fn a_mix_in_the_list_says_how_it_fits() {
    let (_dir, _, list) = listed(&[(vec![(BLUE, 1), ("72.010", 1)], Lab::new(60.0, -60.0, 50.0))]);
    let fits: Vec<_> = list.iter().map(|m| m.fit.unwrap()).collect();
    assert_eq!(fits, [Fit::Fits, Fit::Fits, Fit::Alone]);

    let plain = paints_with(&SHELF);
    let parts = vec![(BLUE, 3), (WHITE, 1)];
    let other = stronger(&plain, 0.26, &parts);
    let (_dir, _, list) = listed(&[(parts, other)]);
    assert!(list.iter().any(|m| m.fit == Some(Fit::Apart)), "{list:?}");
}

#[test]
fn a_mix_whose_paint_cannot_be_mixed_now_is_still_listed() {
    let (_dir, store, _) = listed(&[]);
    let change = PaintChange {
        details: paint_core::shelf::Details {
            product_type: Some(paint_core::catalogue::ProductType::Wash),
            ..Default::default()
        },
        ..Default::default()
    };
    store.update(&vallejo(WHITE), change).unwrap();
    for mix in store.mixes().unwrap() {
        assert!(mix.colour.is_some());
        assert_eq!((mix.fit, mix.expected), (None, None));
    }
}

#[test]
fn only_one_mix_of_a_photo_is_removed_and_put_back() {
    let (dir, store, list) = listed(&[]);
    // Any edit writes the file in its own form.
    let all = store.remove_readings("mixes.jpg", None).unwrap();
    store.restore_readings(&all.removed).unwrap();
    let file = || std::fs::read_to_string(dir.path().join("swatches.json")).unwrap();
    let before = file();
    let own = |parts: &[(&str, f64)]| -> Vec<OwnIngredient> {
        let part = |(code, drops): &(&str, f64)| OwnIngredient {
            paint: vallejo(code),
            drops: *drops,
        };
        parts.iter().map(part).collect()
    };
    // In other words and another order.
    let mix = own(&[(WHITE, 2.0), (BLUE, 2.0)]);
    let done = store.remove_mix("mixes.jpg", &mix).unwrap();
    assert!(done.changed.is_empty());
    assert!(!done.learned.is_empty());
    assert_eq!(done.removed.mixes.len(), 1);
    let left = store.mixes().unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(drops(&left[0]), drops(&list[1]));

    for (mix, told) in [
        (mix, "It has: 1 drop Magic Blue + 3 drops Dead White"),
        (own(&[(WHITE, 3.5), (BLUE, 1.0)]), "is not in mixes.jpg"),
        (own(&[("99.999", 1.0), (BLUE, 1.0)]), "99.999"),
    ] {
        let error = store.remove_mix("mixes.jpg", &mix).unwrap_err().to_string();
        assert!(error.contains(told), "{error}");
    }
    let back = store.restore_readings(&done.removed).unwrap();
    assert!(!back.learned.is_empty());
    assert_eq!(file(), before);

    // The last one takes the photo with it.
    for mix in [
        own(&[(BLUE, 1.0), (WHITE, 1.0)]),
        own(&[(BLUE, 1.0), (WHITE, 3.0)]),
    ] {
        store.remove_mix("mixes.jpg", &mix).unwrap();
    }
    assert!(store.swatches().unwrap().photos.is_empty());
}

#[test]
fn a_rough_mix_counts_only_without_a_better_one() {
    let (dir, store, _) = listed(&[]);
    let path = dir.path().join("swatches.json");
    let text = std::fs::read_to_string(&path).unwrap();
    let mut file: serde_json::Value = serde_json::from_str(&text).unwrap();
    let mut rough = file["photos"][0].clone();
    rough["id"] = serde_json::json!("b".repeat(64));
    rough["references"][0]["estimated"] = serde_json::json!(true);
    file["photos"].as_array_mut().unwrap().push(rough);
    std::fs::write(&path, file.to_string()).unwrap();
    let list = store.mixes().unwrap();
    let seen: Vec<_> = list.iter().map(|m| (m.rough, m.used)).collect();
    assert_eq!(
        seen,
        [(false, true), (false, true), (true, false), (true, false)]
    );
}
