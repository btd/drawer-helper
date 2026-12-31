mod common;

use common::{SHELF, paints_with, picture};
use paint_core::{
    colour::{Lab, delta_e},
    highlights::{self, Choices},
    mixer::KubelkaMunk,
    plan::{AreaPlan, PlanWarning, Source, Step, Tones, plan},
    reference::STEP_LIMIT,
};
use serde_json::{Value, json};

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
    // Black gets no darker, but that is no highlight.
    let black = Choices::of(Tones::plain(grey(0.0)));
    assert!(black.not_visible.is_empty() && black.tones.shadow.is_none());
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
