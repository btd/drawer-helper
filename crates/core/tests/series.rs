//! Recipes of one series, and what stays as it was before there were series.

mod common;

use std::{collections::HashSet, fs, path::PathBuf, sync::Arc};

use common::{outline, painter, picture, test_colours, tones};
use paint_core::{
    advice::{Report, Target, TargetResult, Wanted, answer},
    catalogue::{ProductType, ResolvedPaint, Series, built_in},
    colour::{Colour, Lab},
    learning::Learned,
    mixer::{KubelkaMunk, PigmentMixer},
    plan::plan,
    shelf::Shelf,
    solver::{Mixable, closest_recipes},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// What was recommended for one colour.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Recommended {
    name: String,
    recipe: Vec<(String, u8)>,
    advice: String,
    suggested: Option<String>,
}

fn recommended(result: &TargetResult, name: &str) -> Recommended {
    let recipe = result.recommended.iter().flat_map(|r| &r.ingredients);
    Recommended {
        name: name.into(),
        recipe: recipe.map(|i| (i.paint.code.clone(), i.drops)).collect(),
        advice: format!("{:?}", result.advice),
        suggested: result.suggested.as_ref().map(|s| s.paint.code.clone()),
    }
}

fn figure() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/figures/recommended.json")
}

fn is_game_color(paint: &ResolvedPaint) -> bool {
    paint.range.as_deref() == Some("Game Color") && paint.mixable
}

/// The matte Game Color paints that the painter does not own.
fn missing_colours(paints: &[ResolvedPaint]) -> Vec<Target> {
    let missing = paints.iter().filter(|p| is_game_color(p) && !p.owned);
    let target = |p: &ResolvedPaint| Target::new(p.code.clone(), Wanted::Colour(p.lab().unwrap()));
    missing.map(target).collect()
}

fn answers(paints: &[ResolvedPaint], targets: Vec<Target>) -> Report {
    answer(&KubelkaMunk, paints, targets)
}

/// Four plans of three areas, whose steps share paints.
fn planned(paints: &[ResolvedPaint]) -> Vec<Recommended> {
    let dir = tempfile::tempdir().unwrap();
    let places = [
        [0.0, 0.0, 0.3, 1.0],
        [0.3, 0.0, 0.6, 1.0],
        [0.6, 0.0, 1.0, 1.0],
    ];
    let colours: Vec<Lab> = test_colours()[20..32]
        .iter()
        .map(|c| Colour::Rgb(*c).lab())
        .collect();
    let mut all = Vec::new();
    for (number, colours) in colours.chunks(3).enumerate() {
        let shaded = |c: &Lab| {
            let tone = |by: f64| (Lab::new(c.l + by, c.a * 0.5, c.b * 0.5), 1.0 / 3.0);
            tones(vec![tone(-15.0), tone(0.0), tone(15.0)], 0.5)
        };
        let parts: Vec<_> = places.into_iter().zip(colours.iter().map(shaded)).collect();
        let file = picture(dir.path(), "areas.png", (100, 100), &parts);
        let areas: Vec<Value> = places
            .iter()
            .enumerate()
            .map(|(n, place)| json!({ "name": format!("{number}-{n}"), "outlines": [outline(*place)] }))
            .collect();
        let request = json!({ "picture": file, "areas": areas });
        let request = serde_json::from_value(request).unwrap();
        for area in plan(&KubelkaMunk, paints, &request).unwrap().areas {
            for step in &area.steps {
                let name = format!("{} {}", area.name, step.step.name());
                all.push(recommended(&step.result, &name));
            }
        }
    }
    all
}

fn today() -> Vec<Recommended> {
    let paints = painter();
    let report = answers(&paints, missing_colours(&paints));
    let singles = report.results.iter();
    let mut all: Vec<_> = singles.map(|r| recommended(r, &r.target.name)).collect();
    all.extend(planned(&paints));
    all
}

/// Writes the figures that the next test compares with.
#[test]
#[ignore = "only to record recommendations anew"]
fn record_recommendations() {
    let text = serde_json::to_string_pretty(&today()).unwrap();
    fs::write(figure(), text + "\n").unwrap();
}

#[test]
fn recommended_recipes_stay() {
    let before: Vec<Recommended> =
        serde_json::from_str(&fs::read_to_string(figure()).unwrap()).unwrap();
    let paints = painter();
    let was_game_color = |code: &String| paints.iter().any(|p| p.code == *code && is_game_color(p));
    let now = today();
    assert_eq!(before.len(), now.len());
    for (before, now) in before.iter().zip(&now) {
        assert_eq!((&before.name, &before.recipe), (&now.name, &now.recipe));
        if before.suggested.as_ref().is_none_or(was_game_color) {
            assert_eq!(before, now);
        }
    }
}

/// The matte Game Color paints that the painter does not own, and all colours of Warpaints Fanatic.
#[test]
fn many_colours_have_several_recipes() {
    let paints = painter();
    let mut targets = missing_colours(&paints);
    let fanatic = paints.iter().filter(|p| {
        p.range.as_deref() == Some("Warpaints Fanatic") && p.mixable && p.lab().is_some()
    });
    targets.extend(fanatic.map(|p| Target::new(p.code.clone(), Wanted::Colour(p.lab().unwrap()))));
    let results = answers(&paints, targets).results;
    for result in &results {
        let mixed = result.recommended.iter().chain(&result.alternatives);
        let mixed = mixed.flat_map(|r| &r.ingredients).map(|i| &i.paint);
        let mut named = mixed.chain(result.suggested.iter().map(|s| &s.paint));
        assert!(named.all(|p| p.in_use), "{result:?}");
    }
    let several = results.iter().filter(|r| !r.alternatives.is_empty());
    let share = several.count() as f64 / results.len() as f64;
    println!("{share:.3} of {}", results.len());
    assert!(share >= 0.4, "{share:.2} of {}", results.len());
}

/// All matte paints of these ranges up to a number for each, as if they were owned.
fn owning(ranges: &[&str], of_each: usize) -> Vec<ResolvedPaint> {
    let mut paints = Shelf::default().resolve(built_in());
    for range in ranges {
        let own = paints
            .iter_mut()
            .filter(|p| p.range.as_deref() == Some(range) && p.mixable && p.lab().is_some());
        own.take(of_each).for_each(|p| p.owned = true);
    }
    paints
}

#[test]
fn a_recipe_has_paints_of_one_series() {
    let paints = owning(&["Game Color", "Model Color", "Panzer Aces"], 12);
    let targets = test_colours().into_iter().enumerate();
    let targets = targets
        .map(|(n, rgb)| Target::new(n.to_string(), Wanted::Colour(Colour::Rgb(rgb).lab())))
        .collect();
    let mut mixed = HashSet::new();
    for result in answers(&paints, targets).results {
        for recipe in result.recommended.iter().chain(&result.alternatives) {
            let first = &recipe.ingredients[0].paint;
            let all = recipe.ingredients.iter();
            assert!(all.clone().all(|i| i.paint.mixes_with(first)), "{recipe:?}");
            if recipe.ingredients.len() > 1 {
                mixed.insert(first.range.clone());
            }
        }
    }
    assert_eq!(mixed.len(), 3, "each series is used: {mixed:?}");
}

#[test]
fn a_paint_without_a_range_is_only_used_as_it_is() {
    let mut paints = owning(&["Game Color"], 12);
    for paint in paints.iter_mut().filter(|p| p.owned) {
        paint.range = None;
    }
    let targets = test_colours().into_iter();
    let targets = targets
        .map(|rgb| Target::new("any", Wanted::Colour(Colour::Rgb(rgb).lab())))
        .collect();
    for result in answers(&paints, targets).results {
        assert_eq!(result.recommended.unwrap().ingredients.len(), 1);
    }
}

#[test]
fn paints_for_the_airbrush_and_speedpaints_are_never_mixed() {
    let mut shelf = Shelf::default();
    shelf.set_kinds(&[], &ProductType::ALL);
    let paints = shelf.resolve(built_in());
    let special = [ProductType::Airbrush, ProductType::Speedpaint];
    let of_kind = paints.iter().filter(|p| special.contains(&p.product_type));
    assert!(of_kind.clone().count() > 500);
    assert!(of_kind.clone().all(|p| p.in_use && !p.mixable));
}

/// Notes the series of a paint as its lightness, and refuses to mix two.
struct OneSeries;

impl PigmentMixer for OneSeries {
    type Pigment = f64;

    fn pigment(&self, colour: Lab, _: Option<&Arc<Learned>>) -> f64 {
        colour.l
    }

    fn mix(&self, parts: &[(&f64, u8)]) -> Lab {
        assert!(parts.iter().all(|(series, _)| *series == parts[0].0));
        Lab::new(*parts[0].0, 0.0, 0.0)
    }
}

/// The search tries the same mixes for every colour.
#[test]
fn no_mix_of_two_series_is_even_tried() {
    let paints = Shelf::default().resolve(built_in());
    let mut known: Vec<Series> = Vec::new();
    let mixable = paints.iter().filter(|p| p.mixable);
    let mixables: Vec<_> = mixable
        .map(|paint| {
            let own = paint.series().unwrap();
            let place = known.iter().position(|s| *s == own);
            let series = place.unwrap_or_else(|| {
                known.push(own);
                known.len() - 1
            });
            Mixable {
                colour: Lab::new(series as f64, 0.0, 0.0),
                learned: None,
                series,
            }
        })
        .collect();
    assert!(known.len() > 3 && mixables.len() > 400, "{known:?}");
    closest_recipes(&OneSeries, &mixables, &[Lab::new(1.0, 0.0, 0.0)]);
}

#[test]
fn recipes_from_all_paints_of_both_makers_are_of_one_series() {
    let mut paints = Shelf::default().resolve(built_in());
    paints.iter_mut().for_each(|p| p.owned = true);
    let targets = test_colours().into_iter().take(40).step_by(8);
    let targets = targets
        .map(|rgb| Target::new("any", Wanted::Colour(Colour::Rgb(rgb).lab())))
        .collect();
    for result in answers(&paints, targets).results {
        for recipe in result.recommended.iter().chain(&result.alternatives) {
            let first = &recipe.ingredients[0].paint;
            let mut all = recipe.ingredients.iter();
            assert!(all.all(|i| i.paint.mixes_with(first)), "{recipe:?}");
        }
    }
}

#[test]
fn what_is_bought_is_of_the_series_with_most_owned_paints() {
    let fanatic = owning(&["Warpaints Fanatic"], 30);
    let teal = Target::new("teal", Wanted::Colour(Colour::Hex("#2F6F73".into()).lab()));
    for result in answers(&fanatic, vec![teal]).results {
        if let Some(suggested) = result.suggested {
            assert_eq!(suggested.paint.range.as_deref(), Some("Warpaints Fanatic"));
        }
    }
}
