mod common;

use std::sync::Arc;

use common::{SHELF, lab, paints_with, test_colours};
use paint_core::{
    advice::{Advice, Confidence, Report, Target, TargetResult, Wanted, answer, predict},
    catalogue::{ProductType, ResolvedPaint},
    colour::{Colour, Lab},
    learning::Learned,
    mixer::PigmentMixer,
    solver::{THIRD_PAINT_MARGIN, Verdict},
};

/// Greys only, so delta E follows lightness and every case is easy to place.
fn grey(l: f64) -> Colour {
    Colour::Lab([l, 0.0, 0.0])
}

fn paint(code: &str, l: f64, owned: bool) -> ResolvedPaint {
    ResolvedPaint {
        vendor: "Test".into(),
        code: code.into(),
        name: format!("Paint {code}"),
        range: Some("Paints".into()),
        product_type: ProductType::Matte,
        owned,
        mixable: true,
        chart_colour: Some(grey(l)),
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

fn of_series(code: &str, l: f64, owned: bool, vendor: &str, range: Option<&str>) -> ResolvedPaint {
    ResolvedPaint {
        vendor: vendor.into(),
        range: range.map(Into::into),
        ..paint(code, l, owned)
    }
}

/// Mixing never helps, so results depend only on single paints.
struct NoMixing;

impl PigmentMixer for NoMixing {
    type Pigment = Lab;

    fn pigment(&self, colour: Lab, _: Option<&Arc<Learned>>) -> Lab {
        colour
    }

    fn mix(&self, parts: &[(&Lab, u8)]) -> Lab {
        if let [(only, _)] = parts {
            **only
        } else {
            Lab::new(0.0, 0.0, 0.0)
        }
    }
}

fn ask(paints: &[ResolvedPaint], wanted: Wanted) -> TargetResult {
    let target = Target::new("cloak", wanted);
    let Report { mut results, .. } = answer(&NoMixing, paints, vec![target]);
    results.remove(0)
}

fn ask_grey(paints: &[ResolvedPaint], l: f64) -> TargetResult {
    ask(paints, Wanted::Colour(grey(l).lab()))
}

/// The lightness above 50 with the given delta E from 50.
fn at_distance(error: f64) -> f64 {
    let from = grey(50.0).lab();
    let (mut low, mut high) = (50.0, 100.0);
    for _ in 0..60 {
        let middle = (low + high) / 2.0;
        if paint_core::colour::delta_e(from, grey(middle).lab()) < error {
            low = middle;
        } else {
            high = middle;
        }
    }
    low
}

#[test]
fn a_close_match_is_mixed_without_a_purchase() {
    let paints = [
        paint("own", at_distance(1.99), true),
        paint("shop", 50.0, false),
    ];
    let result = ask_grey(&paints, 50.0);
    assert_eq!(result.verdict, Some(Verdict::Close));
    assert_eq!(result.advice, Advice::Mix);
    assert!(result.suggested.is_none() && result.difference.is_none());
}

#[test]
fn a_near_match_names_a_clearly_closer_paint_only() {
    let own = paint("own", at_distance(3.0), true);
    let result = ask_grey(&[own.clone(), paint("shop", at_distance(1.4), false)], 50.0);
    assert_eq!(result.advice, Advice::UsableMix);
    assert_eq!(result.suggested.unwrap().paint.code, "shop");
    assert_eq!(result.difference.as_deref(), Some("slightly lighter"));

    let result = ask_grey(&[own, paint("shop", at_distance(1.6), false)], 50.0);
    assert_eq!(result.advice, Advice::UsableMix);
    assert!(result.suggested.is_none());
}

#[test]
fn out_of_reach_means_buy_if_a_paint_is_near() {
    let own = paint("own", at_distance(5.01), true);
    let result = ask_grey(&[own.clone(), paint("shop", at_distance(3.4), false)], 50.0);
    assert_eq!(result.verdict, Some(Verdict::OutOfReach));
    assert_eq!(result.advice, Advice::Buy);

    let far = paint("own", at_distance(9.0), true);
    let result = ask_grey(&[far, paint("shop", at_distance(5.1), false)], 50.0);
    assert_eq!(result.advice, Advice::NotReachable);
    assert!(result.suggested.is_none());

    let result = ask_grey(&[own, paint("shop", at_distance(3.7), false)], 50.0);
    assert_eq!(result.advice, Advice::NotReachable);
}

#[test]
fn never_suggests_a_paint_that_cannot_help() {
    let mut discontinued = paint("a", 50.0, false);
    discontinued.discontinued = true;
    let mut metallic = paint("b", 50.0, false);
    (metallic.mixable, metallic.product_type) = (false, ProductType::Metallic);
    let mut unknown = paint("c", 50.0, false);
    unknown.chart_colour = None;
    let paints = [paint("own", 90.0, true), discontinued, metallic, unknown];
    assert_eq!(ask_grey(&paints, 50.0).advice, Advice::NotReachable);
}

#[test]
fn an_empty_shelf_can_only_buy() {
    let shop = of_series("shop", 50.0, false, "Vallejo", Some("Game Color"));
    let result = ask_grey(&[shop], 50.0);
    assert_eq!(result.verdict, Some(Verdict::OutOfReach));
    assert_eq!(result.advice, Advice::Buy);
    assert!(result.recommended.is_none() && result.difference.is_none());
}

#[test]
fn an_unmixable_target_paint_is_used_or_bought() {
    let mut silver = paint("silver", 70.0, true);
    (silver.mixable, silver.product_type) = (false, ProductType::Metallic);
    let advice = |silver: &ResolvedPaint| {
        let result = ask(
            &[silver.clone(), paint("own", 70.0, true)],
            Wanted::Paint(Box::new(silver.clone())),
        );
        assert!(result.verdict.is_none() && result.recommended.is_none());
        (result.advice, result.suggested.is_some())
    };
    assert_eq!(advice(&silver), (Advice::UseOwned, false));
    silver.owned = false;
    assert_eq!(advice(&silver), (Advice::Buy, true));
    silver.discontinued = true;
    assert_eq!(advice(&silver), (Advice::Discontinued, false));
}

#[test]
fn is_measured_only_when_every_paint_is() {
    let mut own = paint("own", 50.0, true);
    assert_eq!(
        ask_grey(&[own.clone()], 50.0).confidence,
        Some(Confidence::Estimated)
    );
    own.measured_colour = Some(grey(50.0));
    assert_eq!(
        ask_grey(&[own], 50.0).confidence,
        Some(Confidence::Measured)
    );
}

#[test]
fn asking_for_an_owned_colour_recommends_one_paint() {
    // 72.001 and 70.951 are both pure white.
    let paints = paints_with(&[&SHELF[..], &["70.951"]].concat());
    for own in paints.iter().filter(|p| p.owned && p.mixable) {
        let target = Target::new("x", Wanted::Paint(Box::new(own.clone())));
        let report = answer(&paint_core::mixer::KubelkaMunk, &paints, vec![target]);
        let recipe = report.results[0].recommended.as_ref().unwrap();
        assert_eq!(recipe.ingredients.len(), 1);
        assert_eq!(recipe.ingredients[0].paint.colour(), own.colour());
    }
}

/// Real paints: rules for recipes and purchases over the fixed set of colours.
#[test]
fn every_answer_follows_the_rules() {
    let paints = paints_with(&[&SHELF[..], &["72.052", "73.201"]].concat());
    let targets = test_colours()
        .into_iter()
        .enumerate()
        .map(|(n, rgb)| Target::new(n.to_string(), Wanted::Colour(lab(rgb))));
    // One at a time, so no paint stands in for another.
    for target in targets {
        let report = answer(&paint_core::mixer::KubelkaMunk, &paints, vec![target]);
        let result = &report.results[0];
        let recipes: Vec<_> = result
            .recommended
            .iter()
            .chain(&result.alternatives)
            .collect();
        assert!(!recipes.is_empty() && recipes.len() <= 4);
        for recipe in &recipes {
            assert!(
                recipe
                    .ingredients
                    .iter()
                    .all(|i| i.paint.owned && i.paint.mixable)
            );
            assert!(recipe.ingredients.iter().map(|i| i.drops).sum::<u8>() <= 6);
        }
        let best = recipes
            .iter()
            .map(|r| r.delta_e)
            .fold(f64::INFINITY, f64::min);
        if let Some(suggested) = &result.suggested {
            assert!(!suggested.paint.owned && !suggested.paint.discontinued);
            assert!(best > 2.0 && suggested.delta_e < best);
            let recommended = result.recommended.as_ref().unwrap();
            assert!(recommended.delta_e - suggested.delta_e >= THIRD_PAINT_MARGIN);
        }
        assert_eq!(Verdict::of(best), result.verdict.unwrap());
    }
}

#[test]
fn a_recipe_can_be_predicted_again() {
    let paints = paints_with(&SHELF);
    let target = Target::new("x", Wanted::Colour(lab([90, 110, 130])));
    let mixer = paint_core::mixer::KubelkaMunk;
    let report = answer(&mixer, &paints, vec![target]);
    let recipe = report.results[0].recommended.as_ref().unwrap();
    assert!(recipe.ingredients.len() > 1);
    let again = predict(&mixer, &recipe.ingredients).unwrap();
    assert!(paint_core::colour::delta_e(again, recipe.predicted) < 1e-9);

    let mut unknown = recipe.ingredients.clone();
    unknown[0].paint.chart_colour = None;
    assert!(predict(&mixer, &unknown).is_none());
    assert!(predict(&mixer, &[]).is_none());
}

fn suggested(paints: &[ResolvedPaint]) -> Option<String> {
    ask_grey(paints, 50.0).suggested.map(|s| s.paint.code)
}

#[test]
fn only_the_series_with_the_most_owned_paints_is_bought() {
    let game = |code, l, owned| of_series(code, l, owned, "Vallejo", Some("Game Color"));
    let model = |code, l, owned| of_series(code, l, owned, "Vallejo", Some("Model Color"));
    let fanatic = |code, l, owned| of_series(code, l, owned, "Maker", Some("Fanatic"));
    let shop = || {
        vec![
            model("model", 50.0, false),
            game("game", 51.0, false),
            fanatic("fanatic", 50.5, false),
        ]
    };
    let with = |mut own: Vec<ResolvedPaint>| {
        own.extend(shop());
        suggested(&own)
    };
    assert_eq!(with(vec![]).unwrap(), "game");
    let one = || game("1", 90.0, true);
    assert_eq!(with(vec![one()]).unwrap(), "game");
    assert_eq!(with(vec![one(), fanatic("2", 91.0, true)]).unwrap(), "game");
    let more = vec![one(), fanatic("2", 91.0, true), fanatic("3", 92.0, true)];
    assert_eq!(with(more).unwrap(), "fanatic");
    let without_range = vec![of_series("2", 90.0, true, "Vallejo", None)];
    assert_eq!(with(without_range).unwrap(), "game");
}

#[test]
fn paints_that_cannot_be_got_or_are_not_used_are_not_suggested() {
    let all = |change: fn(&mut ResolvedPaint)| {
        let mut first = paint("first", 50.0, false);
        change(&mut first);
        suggested(&[paint("own", 90.0, true), first, paint("next", 52.0, false)])
    };
    assert_eq!(all(|_| {}).unwrap(), "first");
    assert_eq!(all(|p| p.unavailable = true).unwrap(), "next");
    assert_eq!(all(|p| p.in_use = false).unwrap(), "next");
}

#[test]
fn an_owned_paint_that_cannot_be_got_is_still_used() {
    let mut own = paint("own", 50.0, true);
    own.unavailable = true;
    let result = ask_grey(&[own.clone()], 50.0);
    assert_eq!(result.advice, Advice::Mix);
    own.in_use = false;
    let result = ask_grey(&[own], 50.0);
    assert!(result.recommended.is_none());
}
