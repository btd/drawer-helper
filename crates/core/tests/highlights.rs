mod common;
#[path = "common/shapes.rs"]
mod shapes;

use common::{SHELF, paints_with, picture};
use paint_core::{
    advice::{Target, Wanted, answer},
    colour::{Lab, delta_e},
    highlights::{self, Choices, Found, Reason, Suggestion, share_in},
    mixer::KubelkaMunk,
    plan::{
        AreaPlan, PictureKind, Pictures, PlanArea, PlanWarning, Size, Source, Step, Surface, Tones,
        plan, plan_in,
    },
    reference::{Outline, STEP_LIMIT},
};
use serde_json::{Value, json};
use shapes::{Seen, everything, seen, slanted};

/// An area with a given colour, so nothing of the picture counts.
fn planned(fields: Value) -> AreaPlan {
    let mut area = json!({ "name": "armour" });
    area.as_object_mut()
        .unwrap()
        .extend(fields.as_object().unwrap().clone());
    let dir = tempfile::tempdir().unwrap();
    let picture = picture(dir.path(), "grey.png", (8, 8), &[]);
    let request = json!({ "picture": picture, "areas": [area] });
    let request = serde_json::from_value(request).unwrap();
    let mut plan = plan(&KubelkaMunk, &paints_with(&SHELF), &request).unwrap();
    plan.areas.remove(0)
}

fn lab([l, a, b]: [f64; 3]) -> Value {
    json!({ "lab": [l, a, b] })
}

fn wanted(area: &AreaPlan) -> Vec<(Step, Lab)> {
    let colour = |s: &paint_core::plan::PlanStep| (s.step, s.original_colour.unwrap());
    area.steps.iter().map(colour).collect()
}

fn colour(area: &AreaPlan, step: Step) -> Lab {
    wanted(area).iter().find(|(s, _)| *s == step).unwrap().1
}

#[test]
fn each_highlight_is_lighter_than_all_before_it() {
    let mut bases = Vec::new();
    for l in (0..=100).step_by(5) {
        for [a, b] in [[0.0, 0.0], [30.0, 20.0], [-15.0, -25.0]] {
            bases.push([f64::from(l), a, b]);
        }
    }
    for base in bases {
        let area = planned(json!({ "steps": Step::ALL, "colours": { "base": lab(base) } }));
        let light: Vec<_> = wanted(&area)
            .into_iter()
            .filter(|(s, _)| *s != Step::Shadow)
            .collect();
        for pair in light.windows(2) {
            let [(_, before), (step, after)] = [pair[0], pair[1]];
            assert!(after.l > before.l, "{base:?} {step:?}");
            assert!(delta_e(before, after) >= STEP_LIMIT, "{base:?} {step:?}");
        }
        // Every wanted step is there or named.
        let mut all: Vec<_> = area.steps.iter().map(|s| s.step).collect();
        all.extend(&area.not_visible);
        all.sort();
        assert_eq!(all, Step::ALL, "{base:?}");
    }
}

#[test]
fn highlights_stand_apart_from_the_base() {
    let area = planned(json!({ "steps": Step::ALL, "colours": { "base": lab([50.0, 5.0, 5.0]) } }));
    // Together each is a clear step above the one before.
    let above = |step| colour(&area, step).l - 50.0;
    assert_eq!(above(Step::Shadow).round(), -15.0);
    assert_eq!(above(Step::Highlight).round(), 15.0);
    assert!((21.0..=23.0).contains(&above(Step::DryBrush)));
    assert!((28.0..=30.0).contains(&above(Step::Edges)));
    let worked_out = |s: &paint_core::plan::PlanStep| s.source == Source::WorkedOut;
    assert_eq!(area.steps.iter().filter(|s| worked_out(s)).count(), 4);
    // Alone, each has its own lightness.
    for (step, by) in [(Step::DryBrush, 20.0), (Step::Edges, 28.0)] {
        let alone =
            json!({ "steps": ["base", step], "colours": { "base": lab([50.0, 5.0, 5.0]) } });
        assert!((colour(&planned(alone), step).l - 50.0 - by).abs() < 1e-9);
    }
}

#[test]
fn a_given_light_colour_lifts_the_steps_after_it() {
    let colours = json!({ "base": lab([40.0, 0.0, 0.0]), "highlight": lab([75.0, 0.0, 0.0]) });
    let area = planned(json!({ "steps": Step::ALL, "colours": colours }));
    assert!(colour(&area, Step::DryBrush).l >= 81.0);
    assert!(colour(&area, Step::Edges).l > colour(&area, Step::DryBrush).l);
}

#[test]
fn a_highlight_that_would_not_show_is_left_out_and_named() {
    for l in [98.0, 100.0] {
        let base = lab([l, 0.0, 0.0]);
        let area = planned(json!({ "steps": Step::ALL, "colours": { "base": base } }));
        assert_eq!(area.not_visible, Step::HIGHLIGHTS);
        let warning = PlanWarning::StepsLeftOut(Step::HIGHLIGHTS.to_vec());
        assert!(area.warnings.contains(&warning));
        // What the user gave stays.
        let colours = json!({ "base": base, "edges": "#ffffff" });
        let area = planned(json!({ "steps": Step::ALL, "colours": colours }));
        assert_eq!(area.not_visible, [Step::Highlight, Step::DryBrush]);
        assert_eq!(area.steps.last().unwrap().step, Step::Edges);
    }
}

// Before an area is saved

#[test]
fn choices_have_the_known_colours_and_work_out_the_others() {
    let grey = |l: f64| Lab::new(l, 0.0, 0.0);
    // A given or mixed colour, or that of a paint, also of a metallic.
    let given = Choices::of(Tones::plain(grey(45.0)));
    assert!(given.not_visible.is_empty());
    let [shadow, base, layers, dry, edges] = Step::ALL.map(|s| given.tones.of(s).unwrap().l);
    assert!(shadow < base && base < layers && layers < dry && dry < edges);
    // Measured tones stay, and the others are lighter than them.
    let measured = Tones {
        shadow: Some(grey(20.0)),
        highlight: Some(grey(75.0)),
        ..Tones::plain(grey(45.0))
    };
    let measured = Choices::of(measured).tones;
    assert_eq!(measured.shadow, Some(grey(20.0)));
    assert_eq!(measured.highlight, Some(grey(75.0)));
    assert!(measured.dry_brush.unwrap().l > 80.0);

    let white = Choices::of(Tones::plain(grey(100.0)));
    assert_eq!(white.not_visible, Step::HIGHLIGHTS);
    // Black gets no darker.
    let black = Choices::of(Tones::plain(grey(0.0)));
    assert_eq!(black.not_visible, [Step::Shadow]);
    assert!(black.tones.shadow.is_none());
}

#[test]
fn wanted_colours_are_those_of_the_plan() {
    for base in [[45.0, 10.0, 5.0], [5.0, 0.0, 0.0], [88.0, 0.0, 10.0]] {
        for steps in [
            vec![Step::Shadow, Step::Base, Step::Edges],
            vec![Step::Base, Step::DryBrush, Step::Edges],
            Step::ALL.to_vec(),
        ] {
            let area = planned(json!({ "steps": steps, "colours": { "base": lab(base) } }));
            let known = Tones::plain(Lab::new(base[0], base[1], base[2]));
            let (tones, not_visible) = highlights::wanted(known, &steps);
            assert_eq!(tones.all().collect::<Vec<_>>(), wanted(&area));
            assert_eq!(not_visible, area.not_visible);
        }
    }
}

// What suits an area

fn found(seen: &Seen) -> Found {
    Found::of(&seen.shape, seen.zoom, &everything()).unwrap()
}

#[test]
fn surfaces_are_recognised_at_every_zoom() {
    type Make = fn() -> Vec<[[f32; 3]; 3]>;
    let shapes: [(&str, Make, Surface, bool); 7] = [
        ("ball", shapes::ball, Surface::Round, false),
        ("cylinder", shapes::cylinder, Surface::Round, false),
        ("cube", shapes::cube, Surface::Flat, true),
        ("plate", shapes::plate, Surface::Flat, true),
        ("panels", shapes::panels, Surface::Flat, true),
        ("folds", shapes::folds, Surface::Textured, false),
        (
            "roughness",
            shapes::fine_roughness,
            Surface::Textured,
            false,
        ),
    ];
    for (name, make, surface, has_hard_edges) in shapes {
        for zoom in [1.0, 2.0, 3.0] {
            let found = found(&slanted(make(), zoom));
            // Close up, no edge of a large box is in the picture.
            let is_cut = matches!(name, "cube" | "plate") && zoom > 1.0;
            assert_eq!(found.surface, surface, "{name} at {zoom}: {found:?}");
            assert!(
                is_cut || found.has_hard_edges == has_hard_edges,
                "{name} at {zoom}: {found:?}"
            );
        }
    }
}

/// The groove beside an area does not make the area itself textured.
#[test]
fn a_smooth_part_in_a_hollow_is_not_textured() {
    // The same size in the picture is a smaller part of the model when it is enlarged.
    for (zoom, reason) in [(1.0, Reason::Round), (2.0, Reason::Small)] {
        let seen = seen(shapes::eye_in_socket(), [0.0, 0.0], zoom);
        let found = Found::of(&seen.shape, zoom, &seen.eye()).unwrap();
        assert_ne!(found.surface, Surface::Textured, "at {zoom}: {found:?}");
        let suggestion = Suggestion::of(false, None, None, Some(found));
        assert_eq!(suggestion.reason, reason, "at {zoom}: {found:?}");
    }
}

#[test]
fn a_part_is_compared_with_the_model() {
    let whole = found(&slanted(shapes::ball(), 1.0));
    assert!((whole.share - 1.0).abs() < 1e-9);
    // The middle of the picture, a tenth of it wide.
    let corners = [[0.45, 0.45], [0.55, 0.45], [0.55, 0.55], [0.45, 0.55]];
    let middle = [corners.map(|c| c.to_vec()).to_vec()];
    let share = |zoom| {
        let seen = slanted(shapes::ball(), zoom);
        Found::of(&seen.shape, zoom, &middle).unwrap().share
    };
    assert!(share(1.0) < 0.05 && share(3.0) < share(1.0));
    let seen = slanted(shapes::ball(), 1.0);
    assert_eq!(Found::of(&seen.shape, 1.0, &[]), None);
    let beside = [vec![vec![0.0, 0.0], vec![0.02, 0.0], vec![0.0, 0.02]]];
    assert_eq!(Found::of(&seen.shape, 1.0, &beside), None);
}

#[test]
fn suggestions_follow_the_table() {
    let (layers, dry, edges) = (Step::Highlight, Step::DryBrush, Step::Edges);
    let all = Step::HIGHLIGHTS.to_vec();
    let of = |surface, has_hard_edges| {
        Some(Found {
            surface,
            has_hard_edges,
            share: 0.2,
        })
    };
    let normal = [
        (
            of(Surface::Textured, true),
            Reason::Textured,
            vec![dry],
            vec![layers, dry],
        ),
        (
            of(Surface::HardEdges, true),
            Reason::HardEdges,
            vec![edges],
            all.clone(),
        ),
        (
            of(Surface::Flat, true),
            Reason::Flat,
            vec![edges],
            vec![layers, edges],
        ),
        (
            of(Surface::Flat, false),
            Reason::Flat,
            vec![],
            vec![layers, edges],
        ),
        (
            of(Surface::Round, false),
            Reason::Round,
            vec![layers],
            vec![layers, edges],
        ),
        (None, Reason::NotKnown, vec![layers], all),
    ];
    for (found, reason, suggested, offered) in normal {
        let own = Suggestion::of(false, None, None, found);
        assert_eq!((own.reason, own.size), (reason, Size::Normal));
        assert_eq!((own.suggested, own.offered), (suggested, offered));
        // One that is painted with a special paint, or is small, needs none.
        let special = Suggestion::of(true, None, None, found);
        assert_eq!(special.reason, Reason::SpecialPaint);
        assert!(special.suggested.is_empty() && special.offered.is_empty());
        // Parts of a 3D model are small only below a lower limit.
        let limit = if found.is_some() { 0.015 } else { 0.05 };
        let at_limit = Suggestion::of(false, Some(limit), None, found);
        assert_eq!((at_limit.reason, at_limit.size), (reason, Size::Normal));
        let small = Suggestion::of(false, Some(limit - 0.001), None, found);
        let is_textured = found.is_some_and(|f| f.surface == Surface::Textured);
        let why = if is_textured {
            Reason::Textured
        } else {
            Reason::Small
        };
        assert_eq!((small.reason, small.size), (why, Size::Small));
        assert_eq!(small.suggested == [dry], is_textured);
        assert_eq!(small.offered.is_empty(), !is_textured);
    }
    // What the agent says wins, and flat means plates.
    let said = |surface| Suggestion::of(false, None, Some(surface), of(Surface::Round, false));
    assert_eq!(said(Surface::Textured).suggested, [dry]);
    assert_eq!(said(Surface::Flat).suggested, [edges]);
}

#[test]
fn an_area_is_compared_with_the_others_in_its_picture() {
    let square = |a: f64, b: f64| vec![vec![vec![a, a], vec![b, a], vec![b, b], vec![a, b]]];
    let share = |own: &[Outline], others: &[Vec<Outline>]| share_in((100, 100), own, others);
    assert_eq!(share(&square(0.0, 0.2), &[]), Some(1.0));
    let others = [square(0.2, 0.6), square(0.4, 0.6)];
    let own = share(&square(0.0, 0.2), &others).unwrap();
    assert!((own - 0.2).abs() < 1e-9, "each place counts once: {own}");
    assert_eq!(share(&[], &others), None);
}

/// Areas in a picture of a model get what suits them, also if a small one is outlined first.
#[test]
fn a_plan_follows_what_the_model_shows() {
    let seen = slanted(shapes::panels(), 1.0);
    let mut pictures = Pictures::default();
    pictures
        .add_drawn("model", PictureKind::Reference, seen.drawn)
        .unwrap();
    let area = |name: &str, side: f64, more: Value| {
        let (a, b) = (0.5 - side / 2.0, 0.5 + side / 2.0);
        let mut area = json!({
            "name": name, "colours": { "base": "#806040" },
            "outlines": [[[a, a], [b, a], [b, b], [a, b]]],
        });
        area.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        serde_json::from_value::<PlanArea>(area).unwrap()
    };
    let plan = |areas: &[PlanArea]| {
        let paints = common::paints_with(&common::SHELF);
        plan_in(&KubelkaMunk, &paints, areas, &pictures)
            .unwrap()
            .areas
    };
    let names = |area: &AreaPlan| area.steps.iter().map(|s| s.step).collect::<Vec<_>>();
    let first = &plan(&[area("eye", 0.05, json!({}))])[0];
    assert_eq!((first.size, names(first)), (Size::Small, vec![Step::Base]));
    let planned = plan(&[
        area("armour", 0.9, json!({})),
        area("fur", 0.6, json!({ "surface": "textured" })),
        area("eye", 0.05, json!({ "share": 0.2 })),
    ]);
    let edges = [Step::Shadow, Step::Base, Step::Edges];
    assert_eq!(names(&planned[0]), edges);
    let suggestion = planned[0].suggestion.as_ref().unwrap();
    assert_eq!(suggestion.reason, Reason::HardEdges);
    assert_eq!(planned[0].surface, None, "nobody said so");
    assert_eq!(planned[2].size, Size::Normal, "its share was given");
    let dry = [Step::Shadow, Step::Base, Step::DryBrush];
    assert_eq!(names(&planned[1]), dry);
}

#[test]
fn a_shadow_keeps_its_hue_and_gets_less_vivid() {
    for base in [[60.0, 10.0, -40.0], [25.0, 27.0, -37.0], [70.0, 0.5, 60.0]] {
        let steps = json!({ "steps": ["shadow", "base"], "colours": { "base": lab(base) } });
        let shadow = colour(&planned(steps), Step::Shadow);
        let [l, a, b] = base;
        let share = (shadow.l + 16.0) / (l + 16.0);
        assert!((l - shadow.l - 15.0).abs() < 1e-3, "{shadow:?}");
        let shares = [shadow.a / a, shadow.b / b];
        assert!((shares[0] - shares[1]).abs() < 1e-3, "{shares:?}");
        assert!(
            shares[0] <= share + 1e-3 && shares[0] > 0.3,
            "{shares:?} {share}"
        );
    }
    let grey = json!({ "steps": ["shadow", "base"], "colours": { "base": lab([50.0, 0.0, 0.0]) } });
    let grey = colour(&planned(grey), Step::Shadow);
    assert!((grey.l - 35.0).abs() < 1e-3 && grey.a.abs() + grey.b.abs() < 1e-3);
}

#[test]
fn a_given_shadow_stays() {
    let given = json!({ "colours": { "base": lab([40.0, 30.0, -40.0]), "shadow": lab([20.0, 40.0, -50.0]) } });
    let shadow = colour(&planned(given), Step::Shadow);
    assert!(
        delta_e(shadow, Lab::new(20.0, 40.0, -50.0)) < 1e-3,
        "{shadow:?}"
    );
}

#[test]
fn most_shadows_of_matte_paints_are_near_an_owned_recipe() {
    let paints = common::painter_with_swatches();
    let bases = paints.iter().filter(|p| {
        p.range.as_deref() == Some("Game Color") && p.mixable && p.lab().is_some_and(|c| c.l > 4.0)
    });
    let shadow = |base: Lab| {
        let known = Tones::plain(base);
        highlights::wanted(known, &[Step::Shadow])
            .0
            .of(Step::Shadow)
    };
    let shadows: Vec<_> = bases.filter_map(|p| shadow(p.lab()?)).collect();
    let all = shadows.len();
    let targets = shadows.into_iter();
    let targets = targets
        .map(|c| Target::new("shadow", Wanted::Colour(c)))
        .collect();
    let results = answer(&KubelkaMunk, &paints, targets).results;
    let near = results.iter().filter(|r| !r.is_far()).count();
    println!("{near} of {all}");
    assert!(near * 110 >= 90 * all, "{near} of {all}");
}
