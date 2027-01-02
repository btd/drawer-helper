//! What is offered for colours that no owned recipe comes near.

mod common;

use std::sync::Arc;

use common::{far_colours, hex, painter_with_swatches};
use paint_core::{
    advice::{Advice, Recipe, Target, TargetResult, Wanted, answer},
    catalogue::{ProductType, ResolvedPaint},
    colour::{Colour, Lab, large_difference},
    compromise::BestIn,
    learning::Learned,
    mixer::{KubelkaMunk, PigmentMixer},
    solver::{MAX_DROPS, NEAR_LIMIT},
};

/// The saved shadow of a purple.
const SHADOW: &str = "#130747";
const GREEN: &str = "#00FF40";

fn ask<M: PigmentMixer>(mixer: &M, paints: &[ResolvedPaint], wanted: Lab) -> TargetResult {
    let target = Target::new("cloak", Wanted::Colour(wanted));
    answer(mixer, paints, vec![target]).results.remove(0)
}

fn ask_painter(wanted: &str) -> TargetResult {
    ask(&KubelkaMunk, &painter_with_swatches(), hex(wanted))
}

fn parts(recipe: &Recipe) -> String {
    let parts = recipe.ingredients.iter();
    let parts = parts.map(|i| format!("{} {}", i.drops, i.paint.name));
    parts.collect::<Vec<_>>().join(" + ")
}

/// Each way with what it is best in.
fn ways(result: &TargetResult) -> Vec<(String, Vec<BestIn>)> {
    let recipes = result.recommended.iter().chain(&result.alternatives);
    recipes.map(parts).zip(result.best_in()).collect()
}

fn to_buy(result: &TargetResult) -> Vec<String> {
    result.closer.iter().map(parts).collect()
}

/// A mix looks like its first paint, so that only pure colours count.
struct NoMixing;

impl PigmentMixer for NoMixing {
    type Pigment = Lab;

    fn pigment(&self, colour: Lab, _: Option<&Arc<Learned>>) -> Lab {
        colour
    }

    fn mix(&self, parts: &[(&Lab, u8)]) -> Lab {
        *parts[0].0
    }
}

/// Lightness, chroma and hue.
fn lch(l: f64, c: f64, h: f64) -> Lab {
    Lab::new(l, c * h.to_radians().cos(), c * h.to_radians().sin())
}

fn paint(name: &str, colour: Lab, owned: bool) -> ResolvedPaint {
    ResolvedPaint {
        vendor: "Vallejo".into(),
        code: name.into(),
        name: name.into(),
        range: Some("Game Color".into()),
        product_type: ProductType::Matte,
        owned,
        mixable: true,
        chart_colour: Some(Colour::Lab([colour.l, colour.a, colour.b])),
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

fn of_other(mut paint: ResolvedPaint) -> ResolvedPaint {
    paint.vendor = "The Army Painter".into();
    paint.range = Some("Warpaints Fanatic".into());
    paint
}

fn names(result: &TargetResult) -> Vec<String> {
    let recipes = result.recommended.iter().chain(&result.alternatives);
    let names = recipes.map(|r| r.ingredients[0].paint.name.clone());
    names.collect()
}

#[test]
fn the_shadow_of_a_purple_has_three_ways_and_two_paints_to_buy() {
    let result = ask_painter(SHADOW);
    assert_eq!(result.advice, Advice::NotReachable);
    assert_eq!(
        ways(&result),
        [
            ("1 Royal Purple".to_owned(), vec![BestIn::Overall]),
            ("1 Night Blue".to_owned(), vec![BestIn::Darkness]),
            ("1 Hexed Lichen".to_owned(), vec![BestIn::Vividness]),
        ]
    );
    assert_eq!(to_buy(&result), ["1 Imperial Blue", "1 Triumphant Navy"]);
    assert!(result.closer.iter().all(|r| r.delta_e > NEAR_LIMIT));
}

#[test]
fn a_duller_shadow_needs_no_purchase() {
    let result = ask_painter("#190E33");
    assert_eq!(ways(&result)[0].0, "1 Night Blue");
    assert!(result.closer.is_empty());
}

#[test]
fn a_paint_to_buy_can_be_for_a_mix() {
    let result = ask_painter(GREEN);
    assert_eq!(to_buy(&result)[0], "2 Bile Green + 1 Jade Green");
    let owned: Vec<_> = result.closer[0]
        .ingredients
        .iter()
        .map(|i| i.paint.owned)
        .collect();
    assert_eq!(owned, [false, true]);
}

#[test]
fn far_colours_have_different_ways_with_names() {
    let paints = painter_with_swatches();
    let colours = far_colours();
    let targets = colours.iter();
    let targets = targets
        .map(|c| Target::new("far", Wanted::Colour(*c)))
        .collect();
    let results = answer(&KubelkaMunk, &paints, targets).results;
    let mut with_ways = [0; 4];
    let mut with_mixes = 0;
    for (wanted, result) in colours.iter().zip(&results) {
        let ways = ways(result);
        with_ways[ways.len()] += 1;
        assert_eq!(ways[0].1[0], BestIn::Overall);
        assert!(ways.iter().all(|(_, best)| !best.is_empty()), "{ways:?}");
        let mut all: Vec<_> = ways.iter().flat_map(|(_, best)| best).collect();
        all.dedup();
        assert_eq!(all.len(), ways.iter().map(|(_, b)| b.len()).sum::<usize>());

        let own = result.recommended.iter().chain(&result.alternatives);
        let own = own.map(|r| large_difference(*wanted, r.predicted));
        let least = own.fold(f64::INFINITY, f64::min);
        assert!(result.closer.len() <= 2);
        for recipe in &result.closer {
            assert!(least - large_difference(*wanted, recipe.predicted) >= 1.0);
            let first = &recipe.ingredients[0].paint;
            assert!(first.can_be_bought() && recipe.ingredients.len() <= 2);
            assert!(recipe.ingredients.iter().map(|i| i.drops).sum::<u8>() <= MAX_DROPS);
            if let [_, partner] = recipe.ingredients.as_slice() {
                assert!(partner.paint.owned && partner.paint.mixes_with(first));
                assert_eq!(first.vendor, "Vallejo");
                with_mixes += 1;
            }
        }
    }
    println!("{with_ways:?}, mixes {with_mixes}");
    assert!(with_ways[0] == 0 && with_ways[3] > 20 && with_mixes > 20);
}

#[test]
fn the_same_way_can_have_two_names() {
    let wanted = lch(20.0, 30.0, 300.0);
    let paints = [
        paint("closest", lch(29.0, 24.0, 300.0), true),
        paint("both", lch(20.0, 30.0, 320.0), true),
    ];
    let result = ask(&NoMixing, &paints, wanted);
    let best = result.best_in();
    assert_eq!(names(&result), ["closest", "both"], "{result:?}");
    assert_eq!(
        best,
        [
            vec![BestIn::Overall],
            vec![BestIn::Darkness, BestIn::Vividness]
        ]
    );
}

#[test]
fn another_way_is_closer_by_the_limits() {
    let wanted = lch(20.0, 30.0, 300.0);
    let darker = |by: f64| {
        let paints = [
            paint("closest", lch(28.0, 30.0, 300.0), true),
            paint("dark", lch(28.0 - by, 30.0, 310.0), true),
        ];
        names(&ask(&NoMixing, &paints, wanted)).len()
    };
    assert_eq!([darker(1.99), darker(2.01)], [1, 2]);
    let more_vivid = |by: f64| {
        let paints = [
            paint("closest", lch(30.0, 20.0, 300.0), true),
            paint("vivid", lch(30.0, 20.0 + by, 312.0), true),
        ];
        names(&ask(&NoMixing, &paints, wanted)).len()
    };
    assert_eq!([more_vivid(2.99), more_vivid(3.01)], [1, 2]);
}

#[test]
fn only_paints_of_the_wanted_hue_are_offered_while_there_are_any() {
    let wanted = lch(40.0, 50.0, 30.0);
    let offered = |hue: f64| {
        let paints = [
            paint("other", lch(40.0, 20.0, 90.0), true),
            paint("same", lch(70.0, 30.0, hue), true),
        ];
        names(&ask(&NoMixing, &paints, wanted))
    };
    assert_eq!(offered(59.9), ["same"]);
    assert_eq!(offered(60.1), ["other"]);
}

#[test]
fn a_grey_has_no_hue() {
    let wanted = lch(50.0, 5.9, 30.0);
    let paints = [paint("blue", lch(50.0, 9.0, 270.0), true)];
    let result = ask(&NoMixing, &paints, wanted);
    assert_eq!(
        ways(&result),
        [("1 blue".to_owned(), vec![BestIn::Overall])]
    );
}

#[test]
fn nothing_is_owned() {
    let wanted = hex("#2F6F73");
    let paints = [paint("teal", hex("#3F8F93"), false)];
    let result = ask(&NoMixing, &paints, wanted);
    assert!(result.recommended.is_none() && result.best_in().is_empty());
    assert_eq!(to_buy(&result), ["1 teal"]);
}

#[test]
fn a_paint_to_buy_is_closer_by_its_limit() {
    let wanted = lch(20.0, 30.0, 300.0);
    let own = lch(40.0, 30.0, 300.0);
    let offered = |l: f64| {
        let paints = [
            paint("own", own, true),
            paint("shop", lch(l, 30.0, 300.0), false),
        ];
        let result = ask(&NoMixing, &paints, wanted);
        let closer = large_difference(wanted, own) - large_difference(wanted, lch(l, 30.0, 300.0));
        (closer, result.closer.len())
    };
    for l in (300..400).map(|l| f64::from(l) / 10.0) {
        let (closer, count) = offered(l);
        assert_eq!(count, usize::from(closer >= 1.0), "{l}: {closer}");
    }
}

#[test]
fn a_paint_that_cannot_be_bought_gives_way_to_the_next() {
    let change = |change: fn(&mut ResolvedPaint)| {
        let mut paints = painter_with_swatches();
        let mut all = paints.iter_mut();
        change(all.find(|p| p.name == "Imperial Blue" && !p.owned).unwrap());
        to_buy(&ask(&KubelkaMunk, &paints, hex(SHADOW)))
    };
    for now in [
        change(|p| p.unavailable = true),
        change(|p| p.discontinued = true),
        change(|p| p.in_use = false),
    ] {
        assert!(!now.contains(&"1 Imperial Blue".to_owned()), "{now:?}");
        assert_eq!(now.last().unwrap(), "1 Triumphant Navy");
    }
}

#[test]
fn a_user_of_warpaints_gets_those_first_and_game_color_pure() {
    let purple = lch(20.0, 30.0, 300.0);
    let paints = [
        of_other(paint("own", lch(50.0, 30.0, 300.0), true)),
        of_other(paint("warpaint", lch(30.0, 30.0, 300.0), false)),
        paint("vallejo", lch(32.0, 30.0, 300.0), false),
    ];
    let result = ask(&NoMixing, &paints, purple);
    assert_eq!(to_buy(&result), ["1 warpaint", "1 vallejo"]);
}

#[test]
fn a_match_to_buy_stands_for_its_series() {
    let wanted = lch(30.0, 30.0, 300.0);
    let paints = [
        paint("own", lch(60.0, 30.0, 300.0), true),
        paint("match", lch(31.0, 30.0, 300.0), false),
        of_other(paint("other", lch(30.5, 30.0, 300.0), false)),
    ];
    let result = ask(&NoMixing, &paints, wanted);
    assert_eq!(result.advice, Advice::Buy);
    assert_eq!(result.suggested.as_ref().unwrap().paint.name, "match");
    assert_eq!(to_buy(&result), ["1 match", "1 other"]);
}

#[test]
fn a_colour_that_is_reached_has_none_of_it() {
    let result = ask_painter("#4A4A4A");
    assert!(result.verdict.is_some() && !result.is_far());
    assert!(result.best_in().is_empty() && result.closer.is_empty());
}
