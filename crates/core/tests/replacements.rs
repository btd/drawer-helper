//! What to do without a paint that cannot be got.

mod common;

use common::{
    PAINTER,
    knight::{Knight, step},
    painter, paints_with,
};
use paint_core::{
    advice::Recipe,
    catalogue::{ProductType, ResolvedPaint},
    colour::{Colour, Lab, delta_e},
    edit::ProjectEdit,
    mixer::KubelkaMunk,
    plan::Step,
    project::{Project, Shelf},
    projects::{Needing, Stored},
    replacements::{
        Instead, METALLIC_LIMIT, Needed, Replacement, Way, WayKind, With, replace, replace_in,
    },
    solver::NEAR_LIMIT,
};
use serde_json::json;

fn find<'a>(paints: &'a [ResolvedPaint], code: &str) -> &'a ResolvedPaint {
    paints.iter().find(|p| p.code == code).unwrap()
}

fn without(paints: &[ResolvedPaint], code: &str, wanted: &[Lab]) -> Replacement {
    let wanted: Vec<_> = wanted.iter().copied().map(Needed::from).collect();
    replace(&KubelkaMunk, paints, find(paints, code), &wanted)
}

fn kinds(found: &Replacement) -> Vec<WayKind> {
    found.ways.iter().map(|w| w.kind).collect()
}

fn paint(way: Option<&Way>) -> &ResolvedPaint {
    match &way.unwrap().instead {
        Instead::Paint(paint) => paint,
        Instead::Mix(_) => panic!("a mix"),
    }
}

fn codes(recipe: &Recipe) -> Vec<&String> {
    recipe.ingredients.iter().map(|i| &i.paint.code).collect()
}

fn hex(text: &str) -> Lab {
    Colour::Hex(text.into()).lab()
}

/// Ways in their order, without the paint itself, and near enough.
#[test]
fn each_owned_paint_has_a_way_when_its_pot_is_empty() {
    let owned = painter();
    let mixable = owned.iter().filter(|p| p.owned && p.mixable);
    let codes: Vec<_> = mixable.map(|p| p.code.clone()).collect();
    assert_eq!(codes.len(), 38);
    for code in codes {
        let mut paints = owned.clone();
        let gone = paints.iter_mut().find(|p| p.code == code).unwrap();
        (gone.owned, gone.unavailable) = (false, true);
        let found = without(&paints, &code, &[]);
        assert!(!found.ways.is_empty(), "nothing for {code}");
        let kinds = kinds(&found);
        assert!(kinds.is_sorted_by_key(|k| *k as u8), "{kinds:?}");
        for way in &found.ways {
            let furthest = way.furthest.as_ref().unwrap();
            assert!(furthest.delta_e <= NEAR_LIMIT);
            let wanted = find(&paints, &code).lab().unwrap();
            let recipe = way.recipe(0, wanted).unwrap();
            assert!((recipe.delta_e - furthest.delta_e).abs() < 1e-9);
            assert!(recipe.ingredients.iter().all(|i| i.paint.code != code));
            let is_owned = recipe.ingredients.iter().all(|i| i.paint.owned);
            assert_eq!(is_owned, way.kind == WayKind::Mix);
        }
        assert_eq!(found.far_mix.is_some(), !kinds.contains(&WayKind::Mix));
    }
}

#[test]
fn a_pure_paint_helps_where_no_mix_does() {
    let mut codes = PAINTER.to_vec();
    codes.retain(|c| *c != "72.051");
    let paints = paints_with(&codes);
    let found = without(&paints, "72.051", &[]);
    assert_eq!(kinds(&found), [WayKind::OtherSeries]);
    assert_eq!(paint(found.way(WayKind::OtherSeries)).code, "WP3001");
    assert_eq!(found.ways[0].furthest.as_ref().unwrap().difference(), None);
    let far = found.far_mix.unwrap();
    assert!(far.furthest.unwrap().difference().is_some());
}

#[test]
fn one_way_is_for_all_colours_and_names_the_furthest() {
    let paints = painter();
    let wanted = ["#2F6F73", "#7A3B2E", "#808080"].map(hex);
    let found = without(&paints, "72.021", &wanted);
    let mix = found.way(WayKind::Mix).unwrap();
    let Instead::Mix(recipes) = &mix.instead else {
        panic!("a paint");
    };
    let errors: Vec<_> = recipes.iter().map(|r| r.delta_e).collect();
    assert_eq!(errors.len(), 3);
    let furthest = mix.furthest.as_ref().unwrap();
    assert!(errors.iter().all(|e| *e <= furthest.delta_e));
    assert_eq!(errors[furthest.index], furthest.delta_e);
    assert_eq!(furthest.wanted, wanted[furthest.index]);
    // No single paint is near three such different colours.
    for way in &found.ways[1..] {
        assert!(!way.mixed.is_empty());
        let furthest = way.furthest.as_ref().unwrap().index;
        for (index, recipe) in &way.mixed {
            assert_ne!(*index, furthest);
            assert_eq!(codes(recipe), codes(&recipes[*index]));
        }
    }
}

#[test]
fn of_pure_paints_the_smallest_largest_difference_counts() {
    let paints = paints_with(&[]);
    let own = find(&paints, "72.021").lab().unwrap();
    let wanted = [own, Lab::new(own.l + 3.0, own.a, own.b)];
    let found = without(&paints, "72.021", &wanted);
    assert!(found.way(WayKind::Mix).is_none() && found.far_mix.is_none());
    let largest = |p: &ResolvedPaint| {
        let colour = p.lab().unwrap();
        wanted
            .map(|w| delta_e(w, colour))
            .into_iter()
            .fold(0.0, f64::max)
    };
    for way in &found.ways {
        let chosen = paint(Some(way));
        let others = paints.iter().filter(|p| {
            p.mixes_with(chosen) && p.mixable && p.code != "72.021" && p.lab().is_some()
        });
        let least = others.map(largest).fold(f64::INFINITY, f64::min);
        assert!((largest(chosen) - least).abs() < 1e-9);
    }
}

#[test]
fn for_warpaints_it_is_the_other_way_round() {
    let paints = paints_with(&[]);
    let found = without(&paints, "WP3001", &[]);
    let other = paint(found.way(WayKind::OtherSeries));
    assert_eq!(other.range.as_deref(), Some("Game Color"));
    let model = without(&paints, "70.950", &[]);
    let other = paint(model.way(WayKind::OtherSeries));
    assert_eq!(other.range.as_deref(), Some("Warpaints Fanatic"));
}

#[test]
fn a_replacement_that_cannot_be_got_either_gives_the_next_one() {
    let mut paints = paints_with(&[]);
    let wanted = [find(&paints, "72.011").lab().unwrap()];
    let first = without(&paints, "72.011", &wanted);
    let code = paint(first.way(WayKind::SameSeries)).code.clone();
    assert_eq!(code, "72.012");
    for change in [
        (|p| p.unavailable = true) as fn(&mut ResolvedPaint),
        |p| p.discontinued = true,
        |p| p.in_use = false,
    ] {
        let mut paints = paints.clone();
        change(paints.iter_mut().find(|p| p.code == code).unwrap());
        let next = without(&paints, "72.011", &wanted);
        if let Some(way) = next.way(WayKind::SameSeries) {
            assert_ne!(paint(Some(way)).code, code);
        }
    }
    // An owned one is a mix of one paint.
    paints.iter_mut().find(|p| p.code == code).unwrap().owned = true;
    let owned = without(&paints, "72.011", &wanted);
    let mix = owned.way(WayKind::Mix).unwrap();
    assert_eq!(
        mix.recipe(0, wanted[0]).unwrap().ingredients[0].paint.code,
        code
    );
}

#[test]
fn what_is_used_as_it_is_is_replaced_by_its_own_type() {
    let paints = painter();
    for kind in [
        ProductType::Metallic,
        ProductType::Wash,
        ProductType::Ink,
        ProductType::Varnish,
        ProductType::Primer,
        ProductType::Effect,
    ] {
        let all = paints.iter().filter(|p| p.product_type == kind && p.in_use);
        let mut ways = 0;
        for own in all.take(40) {
            // The colour of a step does not count.
            let found = replace(&KubelkaMunk, &paints, own, &[hex("#FF0000").into()]);
            assert!(found.way(WayKind::Mix).is_none() && found.far_mix.is_none());
            for way in &found.ways {
                ways += 1;
                let other = paint(Some(way));
                assert_eq!(other.product_type, kind);
                assert_ne!(other.code, own.code);
                let same_maker = other.vendor == own.vendor;
                assert_eq!(same_maker, way.kind == WayKind::SameSeries);
                if own.lab().is_none() {
                    assert!(other.name.eq_ignore_ascii_case(&own.name));
                }
            }
        }
        assert!(ways > 0 || kind == ProductType::Ink, "{kind:?}");
    }
    let varnish = without(&paints, "WP3173", &[]);
    assert!(varnish.ways.iter().all(|w| w.furthest.is_none()));
}

#[test]
fn a_colour_far_from_everything_has_no_way() {
    let paints = paints_with(&["72.001"]);
    let found = without(&paints, "72.021", &[hex("#00FF00")]);
    assert!(found.ways.is_empty());
    assert!(found.far_mix.is_some());
}

/// A step whose colour is darker than any paint.
#[test]
fn what_is_as_close_as_the_paint_itself_is_close_enough() {
    let paints = painter();
    let wanted = Lab::new(4.0, 5.0, -16.0);
    let night = find(&paints, "72.019");
    let off_by = delta_e(wanted, night.lab().unwrap());
    assert!(off_by > NEAR_LIMIT);
    let found = without(&paints, "72.019", &[wanted]);
    assert!(found.ways.is_empty() && found.far_mix.is_some());

    let with = |off_by| {
        let wanted = Needed {
            colour: wanted,
            off_by,
        };
        replace(&KubelkaMunk, &paints, night, &[wanted])
    };
    let found = with(off_by);
    let mix = found.way(WayKind::Mix).unwrap().furthest.as_ref().unwrap();
    assert!(found.far_mix.is_none() && mix.delta_e <= off_by, "{mix:?}");
    assert!(with(mix.delta_e - 0.1).way(WayKind::Mix).is_none());
}

// In saved projects

/// The shadow is darker than any yellow, but can be mixed without it. The base cannot.
#[test]
fn a_pure_paint_covers_what_it_fits_and_the_rest_is_mixed() {
    let mut knight = Knight::new();
    knight.paints = painter();
    let areas = json!([{ "name": "mane", "surface": "textured", "paint": { "code": "72.005" },
        "colours": { "shadow": { "lab": [62.6, 5.1, 60.4] } } }]);
    let mane = knight.save_as("Lion", &knight.request(knight.front_and_back(), areas));
    let mane = mane.unwrap();
    let moon = knight.paints.iter_mut().find(|p| p.code == "72.005");
    let moon = moon.unwrap();
    (moon.owned, moon.unavailable) = (false, true);
    let moon = moon.clone();

    let all = needing(&knight, &[], &moon);
    let steps: Vec<_> = all.steps.iter().map(|s| s.at.step).collect();
    assert_eq!(steps, [Step::Shadow, Step::Base]);
    let wanted: Vec<_> = all.steps.iter().map(|s| s.wanted).collect();
    let found = replace(&KubelkaMunk, &knight.paints, &moon, &wanted);
    assert!(found.way(WayKind::Mix).is_none() && found.far_mix.is_some());
    let pure = found.way(WayKind::OtherSeries).unwrap();
    let [(0, mix)] = &pure.mixed[..] else {
        panic!("{:?}", pure.mixed);
    };
    assert!(mix.ingredients.iter().all(|i| i.paint.owned));
    let offered = pure.recipe(0, wanted[0].colour).unwrap();
    assert_eq!(codes(&offered), codes(mix));
    assert_eq!(pure.furthest.as_ref().unwrap().index, 1);

    let taken = (&moon, &pure.taken());
    let changed = replace_in(
        &knight.store,
        &KubelkaMunk,
        &knight.paints,
        taken,
        &all.projects,
    );
    assert_eq!(changed.steps.len(), 2);
    let after = knight.store.find("Lion").unwrap().project;
    let shadow = step(&after, "mane", Step::Shadow);
    assert!(shadow.suggested.is_none());
    let used = shadow.recipe.as_ref().unwrap().ingredients.iter();
    let used: Vec<_> = used.map(|i| &i.paint.code).collect();
    assert_eq!(used, codes(mix));
    assert!(needing(&knight, &[], &moon).steps.is_empty());
    let base = step(&after, "mane", Step::Base);
    let suggested = base.suggested.as_ref().unwrap();
    assert_eq!(suggested.code, paint(Some(pure)).code);
    let others = |project: &Project| {
        let all = project.areas[0].steps.iter();
        let others = all.filter(|s| !steps.contains(&s.step));
        others.cloned().collect::<Vec<_>>()
    };
    assert!(!others(&after).is_empty());
    assert_eq!(others(&after), others(&mane.project));
}

fn needing(knight: &Knight, names: &[&str], paint: &ResolvedPaint) -> Needing {
    let names: Vec<String> = names.iter().map(|n| (*n).to_owned()).collect();
    knight.store.needing(&names, paint).unwrap()
}

fn first_paint(stored: &Stored, knight: &Knight) -> ResolvedPaint {
    let base = step(&stored.project, "cloak", Step::Base);
    let code = &base.recipe.as_ref().unwrap().ingredients[0].paint.code;
    find(&knight.paints, code).clone()
}

#[test]
fn a_paint_is_replaced_in_several_projects_with_one_undo_each() {
    let knight = Knight::new();
    let stored = knight.save_simple("One");
    knight.save_simple("Two");
    knight.save_simple("Three");
    let gone = first_paint(&stored, &knight);
    let all = needing(&knight, &[], &gone);
    assert_eq!(all.projects.len(), 3);
    assert!(all.steps.len() >= 3);
    let one = needing(&knight, &["One"], &gone);
    assert_eq!(one.projects, [stored.seen()]);
    assert!(one.steps.iter().all(|s| s.project == "One"));

    // Someone else changes one of them.
    let other = knight.store.find("Two").unwrap();
    let edit = ProjectEdit {
        finished: Some(true),
        ..Default::default()
    };
    let shelf = Shelf::new(&knight.paints);
    let edited = edit.apply(&KubelkaMunk, &shelf, &other).unwrap();
    let saved = knight
        .store
        .save_change(&other, edited.project, &edited.pictures);
    let other = saved.unwrap();

    let changed = replace_in(
        &knight.store,
        &KubelkaMunk,
        &knight.paints,
        (&gone, &With::Mix),
        &all.projects,
    );
    let left: Vec<_> = changed.left_out.iter().map(|(name, _)| name).collect();
    assert_eq!(left, ["Two"]);
    assert_eq!(knight.store.find("Two").unwrap().revision, other.revision);
    assert_eq!(changed.projects.len(), 2);
    assert!(changed.steps.iter().all(|(name, _)| name != "Two"));
    assert!(needing(&knight, &[], &gone).steps.is_empty());
    for seen in &changed.projects {
        let undone = knight.store.undo(&seen.name, &seen.revision).unwrap();
        assert!(all.projects.contains(&undone.after.seen()));
    }
    assert!(knight.store.needing(&["ghost".into()], &gone).is_err());
}

#[test]
fn a_paint_of_an_effect_is_replaced_and_stays_when_planned_again() {
    let mut knight = Knight::new();
    knight.paints = painter();
    let stored = knight.save();
    let chips = json!({ "areas": [{ "name": "armour", "material": "metal" }], "effects": [{ "effect": "chips", "on": [{ "areas": ["armour"] }] }] });
    let new = knight.replan(&stored, chips);
    let saved = knight
        .store
        .save_change(&stored, new.project, &new.pictures);
    let stored = saved.unwrap();
    let paint = |stored: &Stored| {
        let effect = &stored.project.effects[0];
        let used = effect.steps.iter().find_map(|s| s.paint.clone());
        used.expect("a metallic")
    };
    let gone = find(&knight.paints, &paint(&stored).code).clone();
    let found = replace(&KubelkaMunk, &knight.paints, &gone, &[]);
    let taken = found.way(WayKind::SameSeries).unwrap();
    let seen = [stored.seen()];
    let changed = replace_in(
        &knight.store,
        &KubelkaMunk,
        &knight.paints,
        (&gone, &taken.taken()),
        &seen,
    );
    assert_eq!(changed.steps.len(), 1);
    let stored = knight.store.find("Knight").unwrap();
    let code = self::paint(Some(taken)).code.clone();
    assert_eq!(paint(&stored).code, code);
    let again = json!({ "areas": [{ "name": "cloak", "surface": "textured" }], "use_shelf": true });
    let new = knight.replan(&stored, again);
    let saved = knight
        .store
        .save_change(&stored, new.project, &new.pictures);
    assert_eq!(paint(&saved.unwrap()).code, code);
}

/// They are not mixed, so the limit is wider than for a mix.
#[test]
fn metallics_are_replaced_by_ones_that_look_like_them() {
    let paints = painter();
    let found = without(&paints, "72.056", &[]);
    let names = [WayKind::SameSeries, WayKind::OtherSeries].map(|kind| paint(found.way(kind)));
    assert_eq!(names[0].code, "77.123");
    assert_eq!(
        names.map(|p| p.name.as_str()),
        ["Imperial Gold", "True Copper"]
    );
    for way in &found.ways {
        let differs = way.furthest.as_ref().unwrap().delta_e;
        assert!(differs > NEAR_LIMIT && differs <= METALLIC_LIMIT);
    }
    // No silver of The Army Painter comes near.
    assert_eq!(
        kinds(&without(&paints, "72.052", &[])),
        [WayKind::SameSeries]
    );
}
