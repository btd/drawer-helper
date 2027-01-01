//! Trying a mix.

mod common;

use common::{SHELF, paints_with};
use paint_core::{
    advice::{Target, Wanted, answer},
    catalogue::ResolvedPaint,
    colour::Lab,
    mix::{Mix, try_mix},
    mixer::KubelkaMunk,
    project::{OwnIngredient, Shelf},
    render::mix_svg,
    solver::Verdict,
};
use serde_json::json;

fn drops(parts: &[(&str, f64)]) -> Vec<OwnIngredient> {
    let one = |(code, drops): &(&str, f64)| {
        serde_json::from_value(json!({ "paint": { "code": code }, "drops": drops })).unwrap()
    };
    parts.iter().map(one).collect()
}

fn attempt(
    paints: &[ResolvedPaint],
    parts: &[(&str, f64)],
    wanted: Option<Lab>,
) -> Result<Mix, String> {
    try_mix(&KubelkaMunk, &Shelf::new(paints), &drops(parts), wanted)
}

#[test]
fn drops_stay_as_given_and_one_more_is_shown_for_each_paint() {
    let paints = paints_with(&SHELF);
    let mix = attempt(&paints, &[("72.001", 2.0), ("72.021", 2.0)], None).unwrap();
    let given: Vec<_> = mix.ingredients.iter().map(|i| i.drops).collect();
    assert_eq!(given, [2, 2]);
    let fewer = mix.with_fewer_drops().unwrap();
    assert!(fewer.iter().all(|i| i.drops == 1));
    assert!(mix.compared.is_none() && mix.wanted.is_none());

    let same = attempt(&paints, &[("72.001", 1.0), ("72.021", 1.0)], None).unwrap();
    assert_eq!(same.predicted, mix.predicted);
    assert!(same.with_fewer_drops().is_none());

    let more = attempt(&paints, &[("72.001", 3.0), ("72.021", 2.0)], None).unwrap();
    assert_eq!(mix.one_more.len(), 2);
    assert_eq!(mix.one_more[0].paint.code, "72.001");
    assert_eq!(mix.one_more[0].predicted, more.predicted);
    assert!(mix.one_more[0].predicted.l > mix.predicted.l);
    assert!(mix.one_more[1].predicted.l < mix.predicted.l);
}

#[test]
fn a_found_recipe_has_the_same_colour_and_verdict() {
    let paints = paints_with(&SHELF);
    let wanted = Lab::new(45.0, -10.0, -12.0);
    let target = Target::new("x", Wanted::Colour(wanted));
    let result = answer(&KubelkaMunk, &paints, vec![target])
        .results
        .remove(0);
    let recipe = result.recommended.unwrap();
    let parts: Vec<_> = recipe
        .ingredients
        .iter()
        .map(|i| (i.paint.code.as_str(), f64::from(i.drops)))
        .collect();
    let mix = attempt(&paints, &parts, Some(wanted)).unwrap();
    assert_eq!(mix.predicted, recipe.predicted);
    let compared = mix.compared.unwrap();
    assert!((compared.delta_e - recipe.delta_e).abs() < 1e-9);
    assert_eq!(Some(compared.verdict), result.verdict);
    let difference = compared.difference.map(|d| d.to_string());
    assert_eq!(difference, result.difference);
}

#[test]
fn a_full_mix_has_no_room_for_more() {
    let paints = paints_with(&SHELF);
    let grey = Some(Lab::new(50.0, 0.0, 0.0));
    let full = attempt(&paints, &[("72.001", 3.0), ("72.051", 3.0)], grey).unwrap();
    assert!(full.one_more.is_empty() && full.compared.is_some());
    let five = attempt(&paints, &[("72.001", 2.0), ("72.051", 3.0)], grey).unwrap();
    assert!(five.one_more.iter().all(|m| m.compared.is_some()));
    let same = attempt(
        &paints,
        &[("72.051", 1.0)],
        paints_with(&["72.051"])
            .iter()
            .find(|p| p.code == "72.051")
            .and_then(ResolvedPaint::lab),
    );
    let same = same.unwrap().compared.unwrap();
    assert_eq!((same.verdict, same.difference), (Verdict::Close, None));
}

#[test]
fn explains_mixes_that_are_not_possible() {
    let paints = paints_with(&[&SHELF[..], &["72.052"]].concat());
    let table: [(&[(&str, f64)], &str); 8] = [
        (&[], "1 to 3 paints"),
        (
            &[
                ("72.001", 1.0),
                ("72.005", 1.0),
                ("72.021", 1.0),
                ("72.051", 1.0),
            ],
            "1 to 3 paints",
        ),
        (
            &[("72.001", 4.0), ("72.051", 4.0)],
            "8 drops, and at most 6",
        ),
        (&[("72.001", 1.0), ("72.001", 1.0)], "twice"),
        (&[("72.024", 1.0)], "not owned"),
        (&[("72.052", 1.0)], "cannot be mixed"),
        (&[("72.001", 0.5)], "whole numbers"),
        (&[("99.999", 1.0)], "99.999"),
    ];
    for (parts, expected) in table {
        let error = attempt(&paints, parts, None).unwrap_err();
        assert!(error.contains(expected), "{parts:?}: {error}");
    }
    let mut without = paints.clone();
    for paint in without.iter_mut().filter(|p| p.code == "72.001") {
        paint.chart_colour = None;
        paint.measured_colour = None;
        paint.colour_used = None;
    }
    let error = attempt(&without, &[("72.001", 1.0)], None).unwrap_err();
    assert!(error.contains("no colour value"), "{error}");
}

#[test]
fn the_picture_shows_the_mix_beside_the_wanted_colour() {
    let paints = paints_with(&SHELF);
    let parts = [("72.001", 1.0), ("72.021", 1.0)];
    let with = attempt(&paints, &parts, Some(Lab::new(60.0, 0.0, -20.0))).unwrap();
    let svg = mix_svg(&with, Some("cloak base"));
    for expected in ["Target", "cloak base", "Your mix", "1 more drop", "delta E"] {
        assert!(svg.contains(expected), "{expected}");
    }
    let without = mix_svg(&attempt(&paints, &parts, None).unwrap(), None);
    assert!(!without.contains("Target") && !without.contains("delta E"));
}

#[test]
fn paints_of_two_series_are_never_mixed() {
    let mut paints = paints_with(&["72.021", "72.001", "70.951"]);
    let error = attempt(&paints, &[("72.021", 2.0), ("70.951", 1.0)], None).unwrap_err();
    assert_eq!(
        error,
        "Magic Blue is Vallejo Game Color and White is Vallejo Model Color. Paints of different series are never mixed"
    );
    attempt(&paints, &[("70.951", 1.0)], None).unwrap();
    // Owning it would not help.
    for parts in [
        [("72.021", 2.0), ("WP3012", 1.0)],
        [("WP3012", 1.0), ("72.021", 2.0)],
    ] {
        let error = attempt(&paints, &parts, None).unwrap_err();
        assert!(error.ends_with("are never mixed"), "{error}");
    }

    let white = paints.iter_mut().find(|p| p.code == "72.001").unwrap();
    white.range = None;
    for parts in [
        [("72.021", 2.0), ("72.001", 1.0)],
        [("72.001", 2.0), ("72.021", 1.0)],
    ] {
        let error = attempt(&paints, &parts, None).unwrap_err();
        for part in ["72.001 ", "has no range", "shelf_update"] {
            assert!(error.contains(part), "{error}");
        }
    }
    attempt(&paints, &[("72.001", 1.0)], None).unwrap();
}
