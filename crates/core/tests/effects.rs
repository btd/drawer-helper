mod common;

use common::{METALLICS, lab, painter};
use paint_core::{
    catalogue::ResolvedPaint,
    colour::{Lab, delta_e},
    effects::{BRIGHT_ENOUGH, Effect, Made, Material, Unsuited, glaze_over},
    mixer::KubelkaMunk,
    plan::{AreaPlan, Pictures, Step, plan_in},
};
use serde_json::{Value, json};

fn suits(effect: Effect, material: Option<Material>) -> bool {
    let area = Made {
        of: material,
        lightest: Some(80.0),
    };
    effect.unsuited(area).is_none()
}

fn planned(paints: &[ResolvedPaint], area: Value) -> AreaPlan {
    let areas = [serde_json::from_value(area).unwrap()];
    let plan = plan_in(&KubelkaMunk, paints, &areas, &Pictures::default());
    plan.unwrap().areas.remove(0)
}

#[test]
fn effects_are_in_painting_order() {
    let names: Vec<_> = Effect::ALL.iter().map(|e| e.name()).collect();
    assert_eq!(names, ["glaze", "chips", "rust", "mud", "blood"]);
    assert!(Effect::ALL.is_sorted());
}

#[test]
fn every_effect_has_its_materials() {
    use Material::*;
    let expected: [(Effect, &[Material]); 5] = [
        (Effect::Glaze, &Material::ALL),
        (Effect::Chips, &[Metal, Plastic, Wood]),
        (Effect::Rust, &[Metal]),
        (
            Effect::Mud,
            &[Metal, Plastic, Wood, Cloth, Leather, Skin, Fur, Stone],
        ),
        (
            Effect::Blood,
            &[
                Metal, Plastic, Wood, Cloth, Leather, Skin, Fur, Stone, Glass,
            ],
        ),
    ];
    for (effect, materials) in expected {
        for material in Material::ALL {
            let is_expected = materials.contains(&material);
            assert_eq!(
                suits(effect, Some(material)),
                is_expected,
                "{effect:?} {material:?}"
            );
        }
        assert!(suits(effect, None), "{effect:?} without a material");
    }
}

#[test]
fn the_reason_is_told() {
    let cape = Made {
        of: Some(Material::Cloth),
        lightest: Some(20.0),
    };
    let reason = Effect::Rust.unsuited(cape).unwrap();
    assert_eq!(reason, Unsuited::Material(Material::Cloth));
    assert_eq!(
        reason.sentence(Effect::Rust, "cape"),
        "cape: rust does not suit cloth"
    );
    let reason = Effect::Glaze.unsuited(cape).unwrap();
    assert_eq!(reason, Unsuited::TooDark);
    assert_eq!(
        reason.sentence(Effect::Glaze, "cape"),
        "cape: too dark for a glaze"
    );
}

#[test]
fn a_glaze_only_looks_at_the_lightness() {
    for (lightest, is_bright) in [
        (Some(BRIGHT_ENOUGH), true),
        (Some(BRIGHT_ENOUGH - 0.1), false),
        (None, true),
    ] {
        let area = Made {
            of: Some(Material::Light),
            lightest,
        };
        assert_eq!(Effect::Glaze.unsuited(area).is_none(), is_bright);
    }
}

#[test]
fn a_metallic_paint_is_metal_unless_someone_says_otherwise() {
    let paints = painter();
    let silver = planned(
        &paints,
        json!({ "name": "blade", "paint": { "code": METALLICS[0] } }),
    );
    assert!(Made::of(None, &silver).is_metal());
    assert_eq!(
        Made::of(Some(Material::Plastic), &silver).of,
        Some(Material::Plastic)
    );
    let cloak = planned(
        &paints,
        json!({ "name": "cloak", "colours": { "base": "#8090a0" } }),
    );
    assert_eq!(Made::of(None, &cloak).of, None);
    let tones = cloak.steps.iter().filter_map(|s| s.planned_colour);
    let lightest = tones.map(|c| c.l).fold(0.0, f64::max);
    assert_eq!(Made::of(None, &cloak).lightest, Some(lightest));
}

#[test]
fn a_glaze_is_darker_and_keeps_the_colour() {
    let white = glaze_over(lab([235, 235, 235]));
    assert!(white.b < -10.0, "white gets a cool shade: {white:?}");
    let yellow = lab([250, 200, 40]);
    let over = glaze_over(yellow);
    let hue = |c: Lab| c.b.atan2(c.a).to_degrees();
    assert!(hue(over) < hue(yellow) - 20.0, "yellow turns to orange");
    for colour in [
        yellow,
        lab([90, 160, 210]),
        lab([235; 3]),
        lab([230, 90, 80]),
    ] {
        let over = glaze_over(colour);
        assert!(over.l < colour.l - 10.0);
        assert!(delta_e(over, colour) > 5.0);
    }
}

#[test]
fn the_steps_are_in_painting_order() {
    for effect in Effect::ALL {
        let steps = effect.steps();
        assert!(steps.is_sorted() && !steps.is_empty());
        for step in steps {
            let has_none = *step == Step::Metal || effect == Effect::Glaze;
            assert_eq!(effect.usual_colour(*step).is_none(), has_none);
        }
    }
}
