mod common;

use std::{collections::HashSet, path::PathBuf};

use common::{Fill, SHELF, even, one_series, outline, paints_with, picture, tones};
use paint_core::{
    advice::{Advice, ListedPaint, Recipe},
    catalogue::{ProductType, ResolvedPaint},
    colour::{Colour, Lab, delta_e},
    mixer::KubelkaMunk,
    plan::{AreaPlan, PaintPlan, PlanStep, PlanWarning, Size, Source, Step, plan},
    solver::{MAX_DROPS, Verdict, candidates, choose, closest_recipes},
};
use serde_json::{Value, json};
use tempfile::TempDir;

struct Scene {
    dir: TempDir,
    paints: Vec<ResolvedPaint>,
}

const CLOAK: [f64; 4] = [0.0, 0.0, 0.5, 1.0];
const ARMOUR: [f64; 4] = [0.5, 0.0, 1.0, 0.9];
const BELT: [f64; 4] = [0.5, 0.9, 0.9, 1.0];

impl Scene {
    fn new(paints: Vec<ResolvedPaint>) -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
            paints,
        }
    }

    fn draw(&self, parts: &[([f64; 4], Fill)]) -> PathBuf {
        picture(self.dir.path(), "knight.png", (100, 100), parts)
    }

    fn try_plan(&self, parts: &[([f64; 4], Fill)], areas: Value) -> Result<PaintPlan, String> {
        let request = json!({ "picture": self.draw(parts), "areas": areas });
        let request = serde_json::from_value(request).unwrap();
        plan(&KubelkaMunk, &self.paints, &request)
    }

    fn plan(&self, parts: &[([f64; 4], Fill)], areas: Value) -> PaintPlan {
        self.try_plan(parts, areas).unwrap()
    }
}

/// The user's test shelf with a second blue and a brown.
fn scene() -> Scene {
    let codes = [&SHELF[..], &["72.040", "72.045"]].concat();
    Scene::new(paints_with(&codes))
}

/// Dark, middle and light tones of a colour in equal shares.
fn shaded([l, a, b]: [f64; 3]) -> Fill {
    let tone = |by: f64| (Lab::new(l + by, a, b), 1.0 / 3.0);
    tones(vec![tone(-15.0), tone(0.0), tone(15.0)], 0.5)
}

const BLUE: [f64; 3] = [45.0, -2.0, -20.0];
const BROWN: [f64; 3] = [40.0, 12.0, 18.0];
const GREY: [f64; 3] = [55.0, 0.0, 0.0];

fn all_parts() -> [([f64; 4], Fill); 3] {
    [
        (CLOAK, shaded(BLUE)),
        (ARMOUR, shaded(GREY)),
        (BELT, shaded(BROWN)),
    ]
}

fn area(name: &str, place: [f64; 4]) -> Value {
    json!({ "name": name, "outlines": [outline(place)] })
}

/// Adds fields to an area.
fn with(mut area: Value, fields: Value) -> Value {
    let fields = fields.as_object().unwrap().clone();
    area.as_object_mut().unwrap().extend(fields);
    area
}

fn lab_json([l, a, b]: [f64; 3]) -> Value {
    json!({ "lab": [l, a, b] })
}

fn steps(area: &AreaPlan) -> Vec<(Step, bool)> {
    area.steps.iter().map(|s| (s.step, s.optional)).collect()
}

fn find<'a>(plan: &'a PaintPlan, name: &str) -> &'a AreaPlan {
    plan.areas.iter().find(|a| a.name == name).unwrap()
}

fn step(area: &AreaPlan, step: Step) -> &PlanStep {
    area.steps.iter().find(|s| s.step == step).unwrap()
}

fn listed(list: &[ListedPaint]) -> Vec<(&str, Vec<&str>)> {
    list.iter()
        .map(|l| {
            let names = l.targets.iter().map(String::as_str).collect();
            (l.paint.code.as_str(), names)
        })
        .collect()
}

const ALL_STEPS: [(Step, bool); 3] = [
    (Step::Shadow, false),
    (Step::Base, false),
    (Step::Highlight, false),
];

fn owned(code: &str, lab: [f64; 3]) -> ResolvedPaint {
    ResolvedPaint {
        vendor: "Test".into(),
        code: code.into(),
        name: format!("Paint {code}"),
        range: Some("Paints".into()),
        product_type: ProductType::Matte,
        owned: true,
        mixable: true,
        chart_colour: Some(Colour::Lab(lab)),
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

fn for_sale(code: &str, lab: [f64; 3]) -> ResolvedPaint {
    ResolvedPaint {
        owned: false,
        ..owned(code, lab)
    }
}

fn metallic(code: &str) -> ResolvedPaint {
    ResolvedPaint {
        product_type: ProductType::Metallic,
        mixable: false,
        ..owned(code, [87.0, 0.0, 0.0])
    }
}

// Steps, size and shares

#[test]
fn steps_follow_surface_and_size() {
    // A picture of 100 columns, so the belt can have a share just below or at 5%.
    let base = (Step::Base, false);
    let with = |highlight| vec![(Step::Shadow, false), base, (highlight, false)];
    let table = [
        (json!("textured"), true, with(Step::DryBrush)),
        (json!("textured"), false, with(Step::DryBrush)),
        (json!("flat"), true, vec![base]),
        (json!("flat"), false, with(Step::Edges)),
        (json!("round"), true, vec![base]),
        (json!("round"), false, ALL_STEPS.to_vec()),
        (json!("hard_edges"), false, with(Step::Edges)),
        (Value::Null, true, vec![base]),
        (Value::Null, false, ALL_STEPS.to_vec()),
    ];
    for (surface, small, expected) in table {
        let width = if small { 0.49 } else { 0.50 };
        let belt = [0.0, 0.9, width, 1.0];
        let rest = [0.0, 0.0, 1.0, 0.9];
        let filler = [width, 0.9, 1.0, 1.0];
        let areas = json!([
            { "name": "cloak", "outlines": [outline(rest), outline(filler)] },
            crate::with(area("belt", belt), json!({ "surface": surface })),
        ]);
        let plan = scene().plan(&[(rest, shaded(BLUE)), (belt, shaded(BROWN))], areas);
        let belt = find(&plan, "belt");
        let share = if small { 0.049 } else { 0.05 };
        assert!((belt.share - share).abs() < 1e-9);
        assert_eq!(belt.size == Size::Small, small);
        assert_eq!(steps(belt), expected, "{surface} {small}");
        let seen = |s: &&PlanStep| !matches!(s.step, Step::DryBrush | Step::Edges);
        let mut seen = belt.steps.iter().filter(seen);
        assert!(seen.all(|s| s.source == Source::Measured));
    }
}

#[test]
fn an_even_area_gets_worked_out_steps() {
    let textured = |colour: [f64; 3]| {
        let [l, a, b] = colour;
        let areas = json!([with(area("fur", CLOAK), json!({ "surface": "textured" }))]);
        scene().plan(&[(CLOAK, even(Lab::new(l, a, b)))], areas)
    };
    let plan = textured(BROWN);
    let fur = find(&plan, "fur");
    let all = [Step::Shadow, Step::Base, Step::DryBrush];
    assert_eq!(steps(fur), all.map(|s| (s, false)));
    let highlight = step(fur, Step::DryBrush);
    assert_eq!(highlight.source, Source::WorkedOut);
    let [base, lighter] = [step(fur, Step::Base), highlight].map(|s| s.original_colour.unwrap());
    assert!((lighter.l - base.l - 20.0).abs() < 1e-9);
    let hue = |c: Lab| c.b.atan2(c.a).to_degrees();
    assert!((hue(lighter) - hue(base)).abs() < 1e-6);

    let white = textured([98.0, 0.0, 0.0]);
    let darker = [(Step::Shadow, false), (Step::Base, false)];
    assert_eq!(steps(find(&white, "fur")), darker);
    let not_visible = PlanWarning::StepsLeftOut(vec![Step::DryBrush]);
    assert_eq!(find(&white, "fur").warnings, [not_visible]);
}

#[test]
fn a_colour_adds_its_step_to_the_suggested_ones() {
    let edges = json!({ "colours": { "edges": "#ffffff" } });
    let plan = scene().plan(&all_parts(), json!([with(area("belt", BELT), edges)]));
    let steps: Vec<_> = plan.areas[0].steps.iter().map(|s| s.step).collect();
    assert_eq!(steps.last(), Some(&Step::Edges));
    assert!(steps.contains(&Step::Base) && !steps.contains(&Step::DryBrush));
}

#[test]
fn an_area_with_a_highlight_has_a_shadow_if_it_can_get_darker() {
    let shadow = |base: &str| {
        let chosen = json!({ "steps": ["shadow", "base", "edges"], "colours": { "base": base } });
        let plan = scene().plan(&all_parts(), json!([with(area("cloak", CLOAK), chosen)]));
        plan.areas[0].steps[0].step == Step::Shadow
    };
    assert!(shadow("#406080"));
    assert!(!shadow("#000000"));
}

#[test]
fn a_paint_can_be_combined_with_colours_of_other_steps() {
    let mut scene = scene();
    scene.paints.push(metallic("steel"));
    let steel = json!({ "vendor": "Test", "code": "steel" });
    let brown = json!({ "vendor": "Vallejo", "code": "72.040" });
    let plan = |fields: Value| {
        let blade = with(area("blade", CLOAK), fields);
        scene.plan(&all_parts(), json!([blade])).areas.remove(0)
    };
    // It shines by itself.
    let alone = plan(json!({ "paint": steel }));
    assert_eq!(steps(&alone), [(Step::Base, false)]);
    for paint in [steel, brown] {
        let blade = plan(json!({
            "paint": paint, "steps": ["shadow", "base", "edges"], "colours": { "shadow": "#202020" }
        }));
        let sources: Vec<_> = blade.steps.iter().map(|s| (s.step, s.source)).collect();
        let expected = [
            (Step::Shadow, Source::Given),
            (Step::Base, Source::Given),
            (Step::Edges, Source::WorkedOut),
        ];
        assert_eq!(sources, expected);
        let known = blade.steps[1].result.recommended.as_ref();
        assert!(known.is_none_or(|r| r.ingredients.len() == 1));
    }
}

#[test]
fn chosen_steps_win_over_every_default() {
    let areas = json!([
        with(
            area("cloak", CLOAK),
            json!({ "steps": ["highlight", "base"], "surface": "flat" })
        ),
        with(
            area("belt", BELT),
            json!({ "steps": ["shadow", "base", "highlight"] })
        ),
        area("armour", ARMOUR),
    ]);
    let plan = scene().plan(&all_parts(), areas);
    let chosen = [(Step::Base, false), (Step::Highlight, false)];
    assert_eq!(steps(find(&plan, "cloak")), chosen);
    assert_eq!(find(&plan, "belt").size, Size::Small);
    assert_eq!(steps(find(&plan, "belt")), ALL_STEPS);
}

#[test]
fn a_chosen_step_that_cannot_be_told_apart_is_left_out_with_a_note() {
    let white = [(CLOAK, even(Lab::new(98.0, 0.0, 0.0)))];
    let choose = |steps: Value| json!([with(area("robe", CLOAK), json!({ "steps": steps }))]);
    let plan = scene().plan(&white, choose(json!(["base", "highlight"])));
    assert_eq!(steps(&plan.areas[0]), [(Step::Base, false)]);
    let left_out = PlanWarning::StepsLeftOut(vec![Step::Highlight]);
    assert_eq!(plan.areas[0].warnings, [left_out]);

    let nothing = scene().try_plan(&white, choose(json!(["highlight"])));
    assert!(nothing.unwrap_err().contains("highlight"));
}

#[test]
fn a_share_comes_from_the_outlines_or_is_given() {
    let areas = |belt: Value| {
        json!([
            area("cloak", CLOAK),
            with(
                json!({ "name": "belt", "colours": { "base": lab_json(BROWN) } }),
                belt
            ),
            area("armour", ARMOUR),
        ])
    };
    let shares = |plan: &PaintPlan| plan.areas.iter().map(|a| a.share).collect::<Vec<_>>();
    let near = |found: Vec<f64>, expected: [f64; 3]| {
        let close = found
            .iter()
            .zip(expected)
            .all(|(a, b)| (a - b).abs() < 1e-9);
        assert!(close, "{found:?} {expected:?}");
    };

    let given = scene().plan(&all_parts(), areas(json!({ "share": 0.05 })));
    near(
        shares(&given),
        [0.95 * 50.0 / 95.0, 0.05, 0.95 * 45.0 / 95.0],
    );
    assert_eq!(given.areas[1].size, Size::Normal);
    assert!(given.areas[1].warnings.is_empty());

    let estimated = scene().plan(&all_parts(), areas(json!({})));
    near(shares(&estimated), [50.0 / 95.0, 0.5, 45.0 / 95.0]);
    assert_eq!(estimated.areas[1].size, Size::Normal);
    assert_eq!(estimated.areas[1].warnings, [PlanWarning::ShareEstimated]);

    let alone = json!([with(area("belt", BELT), json!({ "share": 0.03 }))]);
    let alone = scene().plan(&all_parts(), alone);
    assert_eq!(alone.areas[0].size, Size::Small);
    assert_eq!(steps(&alone.areas[0]), [(Step::Base, false)]);
}

#[test]
fn impossible_shares_stop_the_plan() {
    let ask = |cloak: f64, armour: Value| {
        let areas = json!([
            with(area("cloak", CLOAK), json!({ "share": cloak })),
            with(area("armour", ARMOUR), json!({ "share": armour })),
        ]);
        scene().try_plan(&all_parts(), areas)
    };
    assert!(ask(0.6, json!(0.4)).is_ok());
    let above = ask(0.7, json!(0.4)).unwrap_err();
    assert!(above.contains("1.1"), "{above}");
    let nothing_left = ask(1.0, Value::Null).unwrap_err();
    assert!(nothing_left.contains("armour"), "{nothing_left}");
    for wrong in [0.0, -0.1, 1.1] {
        assert!(ask(wrong, Value::Null).unwrap_err().contains("cloak"));
    }
}

// Colours of the steps

#[test]
fn steps_have_the_colours_of_the_picture_in_painting_order() {
    let plan = scene().plan(&all_parts(), json!([area("cloak", CLOAK)]));
    let cloak = &plan.areas[0];
    assert_eq!(steps(cloak), ALL_STEPS);
    let [l, a, b] = BLUE;
    for (step, by) in cloak.steps.iter().zip([-15.0, 0.0, 15.0]) {
        assert!(delta_e(step.original_colour.unwrap(), Lab::new(l + by, a, b)) < 2.0);
        assert_eq!(step.source, Source::Measured);
    }
}

#[test]
fn a_given_base_has_worked_out_neighbours() {
    let given = with(
        area("cloak", CLOAK),
        json!({ "colours": { "base": lab_json(BROWN) } }),
    );
    let plan = scene().plan(&all_parts(), json!([given]));
    let cloak = &plan.areas[0];
    let sources: Vec<_> = cloak.steps.iter().map(|s| s.source).collect();
    assert_eq!(
        sources,
        [Source::WorkedOut, Source::Given, Source::WorkedOut]
    );
    let lightness: Vec<_> = cloak
        .steps
        .iter()
        .map(|s| s.original_colour.unwrap().l)
        .collect();
    for (found, expected) in lightness.iter().zip([25.0, 40.0, 55.0]) {
        assert!((found - expected).abs() < 1e-9, "{lightness:?}");
    }
}

#[test]
fn a_given_highlight_goes_with_measured_steps() {
    let highlight = [80.0, -5.0, -10.0];
    let given = |name, place| {
        with(
            area(name, place),
            json!({ "colours": { "highlight": lab_json(highlight) } }),
        )
    };
    let areas = json!([
        given("cloak", CLOAK),
        area("armour", ARMOUR),
        given("belt", BELT)
    ]);
    let plan = scene().plan(&all_parts(), areas);
    let sources: Vec<_> = find(&plan, "cloak")
        .steps
        .iter()
        .map(|s| s.source)
        .collect();
    assert_eq!(sources, [Source::Measured, Source::Measured, Source::Given]);
    // The belt is small, but the user asked for this highlight.
    let belt = find(&plan, "belt");
    assert_eq!(steps(belt), ALL_STEPS);
}

#[test]
fn a_mixable_paint_is_the_base() {
    let paint = json!({ "vendor": "Vallejo", "code": "72.040" });
    let areas = json!([{ "name": "cloak", "paint": paint }]);
    let scene = scene();
    let plan = scene.plan(&[], areas);
    let cloak = &plan.areas[0];
    assert_eq!(steps(cloak), ALL_STEPS);
    let base = step(cloak, Step::Base);
    assert_eq!(base.source, Source::Given);
    assert!(!base.less_vivid);
    let recipe = base.result.recommended.as_ref().unwrap();
    assert_eq!(recipe.ingredients.len(), 1);
    assert_eq!(recipe.ingredients[0].paint.code, "72.040");
    let own = scene.paints.iter().find(|p| p.code == "72.040").unwrap();
    assert_eq!(base.original_colour, own.lab());
}

#[test]
fn changing_one_area_leaves_the_others_as_they_are() {
    let offered = |plan: &PaintPlan, name: &str| {
        let area = find(plan, name);
        format!(
            "{:?}",
            area.steps
                .iter()
                .map(|s| (
                    s.original_colour,
                    &s.result.recommended,
                    &s.result.alternatives
                ))
                .collect::<Vec<_>>()
        )
    };
    let armour = area("armour", ARMOUR);
    let before = scene().plan(&all_parts(), json!([area("cloak", CLOAK), armour]));
    let changed = with(
        area("cloak", CLOAK),
        json!({ "colours": { "base": "#8A2B2B" } }),
    );
    let after = scene().plan(&all_parts(), json!([changed, armour, area("belt", BELT)]));
    assert_eq!(offered(&before, "armour"), offered(&after, "armour"));
    assert_ne!(offered(&before, "cloak"), offered(&after, "cloak"));
}

// Recipes, sharing and less vivid colours

#[test]
fn recipes_use_owned_paints_and_drop_rules_and_plans_repeat() {
    let areas = json!([
        area("cloak", CLOAK),
        area("armour", ARMOUR),
        area("belt", BELT)
    ]);
    let first = scene().plan(&all_parts(), areas.clone());
    let recipes = first.areas.iter().flat_map(|a| &a.steps).flat_map(|s| {
        let result = &s.result;
        result.recommended.iter().chain(&result.alternatives)
    });
    let mut seen = 0;
    for recipe in recipes {
        seen += 1;
        assert!((1..=3).contains(&recipe.ingredients.len()));
        assert!(
            recipe
                .ingredients
                .iter()
                .all(|i| i.paint.owned && i.paint.mixable)
        );
        assert!(recipe.ingredients.iter().map(|i| i.drops).sum::<u8>() <= MAX_DROPS);
    }
    assert!(seen >= 7);
    let again = scene().plan(&all_parts(), areas);
    let show = |p: &PaintPlan| format!("{:?} {:?} {:?}", p.areas, p.shopping_list, p.alike);
    assert_eq!(show(&first), show(&again));
}

#[test]
fn steps_share_paints_when_the_colour_stays_almost_as_close() {
    let colours = [
        BLUE,
        BROWN,
        GREY,
        [50.0, -10.0, 12.0],
        [45.0, 20.0, 8.0],
        [60.0, 5.0, 25.0],
        [40.0, 5.0, -12.0],
    ];
    let scene = scene();
    let usable: Vec<_> = scene
        .paints
        .iter()
        .filter(|p| p.owned && p.mixable)
        .collect();
    let labs: Vec<_> = usable.iter().map(|p| p.lab().unwrap()).collect();
    let (mut extra, mut saved) = (0, 0);
    for colour in colours {
        let plan = scene.plan(&[(CLOAK, shaded(colour))], json!([area("cloak", CLOAK)]));
        let cloak = &plan.areas[0];
        let mixed: Vec<_> = cloak.steps.iter().map(|s| &s.result).collect();
        let aims: Vec<_> = mixed.iter().map(|r| r.target.lab().unwrap()).collect();
        let choices: Vec<_> = closest_recipes(&KubelkaMunk, &one_series(&labs), &aims)
            .into_iter()
            .map(|c| choose(c).unwrap())
            .collect();
        for (result, choice) in mixed.iter().zip(&choices) {
            let recommended = result.recommended.as_ref().unwrap();
            assert_eq!(result.verdict, Some(Verdict::of(choice.closest)));
            if result.is_far() {
                continue;
            }
            let main = |r: &Recipe| {
                let most = r.ingredients.iter().map(|i| i.drops).max();
                let mut all = r.ingredients.iter();
                all.find(|i| Some(i.drops) == most)
                    .unwrap()
                    .paint
                    .code
                    .clone()
            };
            let shown = result.alternatives.iter().chain([recommended]);
            assert!(
                shown
                    .clone()
                    .all(|r| r.delta_e <= choice.closest + 1.5 + 1e-9)
            );
            let mains: HashSet<_> = shown.map(main).collect();
            assert_eq!(mains.len(), 1 + result.alternatives.len());
        }
        if choices.iter().any(|c| c.recommended.delta_e > 5.0) {
            continue;
        }
        let own: Vec<_> = aims.iter().copied().zip(&choices).collect();
        let sets: Vec<Vec<HashSet<usize>>> = candidates(&KubelkaMunk, &one_series(&labs), &own)
            .iter()
            .map(|c| c.iter().map(|r| r.paints().collect()).collect())
            .collect();
        let mut fewest = usize::MAX;
        for a in &sets[0] {
            for b in &sets[1] {
                let both = a | b;
                if both.len() < fewest {
                    let with = |c: &HashSet<usize>| (&both | c).len();
                    fewest = fewest.min(sets[2].iter().map(with).min().unwrap());
                }
            }
        }
        let apart: HashSet<_> = choices
            .iter()
            .flat_map(|c| c.recommended.paints())
            .collect();
        assert!(cloak.paints.len() >= fewest && cloak.paints.len() <= apart.len());
        extra += cloak.paints.len() - fewest;
        saved += apart.len() - cloak.paints.len();
    }
    assert!(extra <= 1, "{extra} more paints than possible");
    assert!(saved > 0);
}

/// Hue difference in degrees.
fn hue_change(a: Lab, b: Lab) -> f64 {
    let hue = |c: Lab| c.b.atan2(c.a).to_degrees();
    let turn = (hue(a) - hue(b)).rem_euclid(360.0);
    turn.min(360.0 - turn)
}

#[test]
fn colours_too_vivid_for_the_shelf_become_less_vivid_with_the_same_hue() {
    let vivid = [
        [30.0, 45.0, -60.0],
        [45.0, 60.0, 40.0],
        [55.0, -45.0, 30.0],
        [65.0, 30.0, 65.0],
        [50.0, -20.0, -35.0],
        [45.0, 55.0, -30.0],
        [60.0, 50.0, 10.0],
        [45.0, 75.0, -65.0],
        [50.0, 75.0, 20.0],
    ];
    // With a red, a purple and a violet, all of these hues are within reach.
    let codes = [&SHELF[..], &["72.013", "72.014", "72.015"]].concat();
    let scene = Scene::new(paints_with(&codes));
    let mut changed = 0;
    for [l, a, b] in vivid {
        let colour = Lab::new(l, a, b);
        let areas = json!([area("glow", CLOAK)]);
        let plan = scene.plan(&[(CLOAK, even(colour))], areas);
        let glow = step(&plan.areas[0], Step::Base);
        let original = glow.original_colour.unwrap();
        let aim = glow.result.target.lab().unwrap();
        let predicted = glow.result.recommended.as_ref().unwrap().predicted;
        assert!((glow.original_delta_e.unwrap() - delta_e(original, predicted)).abs() < 1e-9);
        assert_eq!(glow.less_vivid, aim != original);
        assert_eq!(aim.l, original.l);
        assert!(hue_change(aim, original) < 1e-6);
        assert_ne!(glow.result.verdict, Some(Verdict::OutOfReach));
        assert!(plan.shopping_list.needed.is_empty());
        if glow.less_vivid {
            changed += 1;
            assert!(
                hue_change(predicted, original) <= 15.0,
                "{original:?} {predicted:?}"
            );
        }
    }
    assert!(changed >= 5, "{changed}");
}

const VIOLET: [f64; 3] = [45.0, 50.0, -50.0];

/// Black, white and a dull violet, and what the shop sells.
fn with_shop(shop: &[(&str, [f64; 3])]) -> Scene {
    let mut paints = vec![
        owned("black", [5.0, 0.0, 0.0]),
        owned("white", [97.0, 0.0, 0.0]),
    ];
    paints.extend(shop.iter().map(|(code, lab)| for_sale(code, *lab)));
    Scene::new(paints)
}

fn violet_area() -> [([f64; 4], Fill); 1] {
    let [l, a, b] = VIOLET;
    [(CLOAK, even(Lab::new(l, a, b)))]
}

#[test]
fn a_paint_is_optional_while_a_less_vivid_colour_is_within_reach() {
    let mut scene = with_shop(&[("vivid", VIOLET)]);
    scene.paints.push(owned("dull", [45.0, 22.0, -22.0]));
    let plan = scene.plan(&violet_area(), json!([area("glow", CLOAK)]));
    let glow = step(&plan.areas[0], Step::Base);
    assert!(glow.less_vivid);
    assert_ne!(glow.result.verdict, Some(Verdict::OutOfReach));
    assert!(plan.shopping_list.needed.is_empty());
    assert_eq!(
        listed(&plan.shopping_list.optional),
        [("vivid", vec!["glow base"])]
    );
    assert!(glow.result.suggested.as_ref().unwrap().delta_e < 2.0);
}

#[test]
fn a_paint_is_needed_for_the_most_vivid_version_that_one_comes_near() {
    // Nothing owned has any violet. 0.7 and 0.4 of the chroma can be bought.
    let shop = [
        ("middle", [45.0, 35.0, -35.0]),
        ("dull", [45.0, 20.0, -20.0]),
    ];
    let plan = with_shop(&shop).plan(&violet_area(), json!([area("glow", CLOAK)]));
    let glow = step(&plan.areas[0], Step::Base);
    assert_eq!(glow.result.advice, Advice::Buy);
    assert!(glow.less_vivid);
    assert_eq!(
        listed(&plan.shopping_list.needed),
        [("middle", vec!["glow base"])]
    );
    assert!(plan.shopping_list.optional.is_empty());

    let nothing_near = with_shop(&[("green", [50.0, -40.0, 30.0])]);
    let plan = nothing_near.plan(&violet_area(), json!([area("glow", CLOAK)]));
    let glow = step(&plan.areas[0], Step::Base);
    assert_eq!(glow.result.advice, Advice::NotReachable);
    assert!(!glow.less_vivid && glow.result.recommended.is_some());
    assert!(plan.shopping_list.needed.is_empty() && plan.shopping_list.optional.is_empty());
}

#[test]
fn an_unreachable_worked_out_colour_does_not_need_a_paint_either() {
    // White makes the red paler than its worked-out highlight, and the shop has the exact one.
    let red = [45.0, 70.0, 50.0];
    let mut scene = with_shop(&[("light", [60.0, 63.0, 45.0])]);
    scene.paints.push(owned("red", red));
    scene.paints.push(owned("pale", [60.0, 35.0, 25.0]));
    let areas = json!([area("cloak", CLOAK)]);
    let plan = scene.plan(&[(CLOAK, even(Lab::new(red[0], red[1], red[2])))], areas);
    let highlight = step(&plan.areas[0], Step::Highlight);
    assert_eq!(highlight.source, Source::WorkedOut);
    assert!(highlight.less_vivid, "{highlight:?}");
    assert!(plan.shopping_list.needed.is_empty());
}

#[test]
fn a_given_colour_keeps_its_vividness_and_can_need_a_paint() {
    let shop = [("vivid", VIOLET), ("dull", [45.0, 20.0, -20.0])];
    let mut scene = with_shop(&shop);
    scene.paints.push(owned("own", [45.0, 22.0, -22.0]));
    for given in [
        json!({ "colours": { "base": lab_json(VIOLET) } }),
        json!({ "paint": { "vendor": "Test", "code": "vivid" } }),
    ] {
        let areas = json!([with(json!({ "name": "glow", "steps": ["base"] }), given)]);
        let plan = scene.plan(&[], areas);
        let glow = step(&plan.areas[0], Step::Base);
        assert!(!glow.less_vivid && glow.source == Source::Given);
        assert_eq!(glow.result.advice, Advice::Buy);
        assert_eq!(
            listed(&plan.shopping_list.needed),
            [("vivid", vec!["glow base"])]
        );
    }
}

#[test]
fn every_paint_to_buy_is_listed_once() {
    for codes in [&SHELF[..3], &SHELF[..6], &SHELF[..]] {
        let scene = Scene::new(paints_with(codes));
        let parts = [
            (CLOAK, shaded([40.0, 40.0, 25.0])),
            (ARMOUR, shaded([45.0, 35.0, 30.0])),
            (BELT, shaded([50.0, 10.0, 45.0])),
        ];
        let areas = json!([
            area("cloak", CLOAK),
            with(area("armour", ARMOUR), json!({ "surface": "flat" })),
            with(area("belt", BELT), json!({ "surface": "textured" })),
            { "name": "sash", "colours": { "base": "#C81E50" } },
        ]);
        let list = scene.plan(&parts, areas).shopping_list;
        let all: Vec<_> = list.needed.iter().chain(&list.optional).collect();
        let codes: HashSet<_> = all.iter().map(|l| &l.paint.code).collect();
        assert_eq!(codes.len(), all.len());
        assert!(all.iter().all(|l| !l.paint.owned && !l.targets.is_empty()));
    }
}

#[test]
fn an_empty_shelf_still_shows_colours_and_what_to_buy() {
    let plan = Scene::new(paints_with(&[])).plan(&all_parts(), json!([area("cloak", CLOAK)]));
    assert_eq!(plan.mixable_count, 0);
    let cloak = &plan.areas[0];
    assert_eq!(cloak.steps.len(), 3);
    for step in &cloak.steps {
        assert!(step.original_colour.is_some() && step.result.recommended.is_none());
    }
    assert!(!plan.shopping_list.needed.is_empty());
    assert!(plan.take_from_shelf.needed.is_empty());
}

#[test]
fn paints_to_take_from_the_shelf_are_those_of_the_recommended_recipes() {
    let codes = |paints: &[ResolvedPaint]| -> Vec<String> {
        paints.iter().map(|p| p.code.clone()).collect()
    };
    let areas = json!([
        with(area("cloak", CLOAK), json!({ "surface": "flat" })),
        area("armour", ARMOUR),
    ]);
    let plan = scene().plan(&all_parts(), areas);
    let used = |optional: bool| -> HashSet<String> {
        let steps = plan.areas.iter().flat_map(|a| &a.steps);
        steps
            .filter(|s| s.optional == optional)
            .filter_map(|s| s.result.recommended.as_ref())
            .flat_map(|r| r.ingredients.iter().map(|i| i.paint.code.clone()))
            .collect()
    };
    let needed = codes(&plan.take_from_shelf.needed);
    let optional = codes(&plan.take_from_shelf.optional);
    let unique: HashSet<_> = needed.iter().chain(&optional).collect();
    assert_eq!(unique.len(), needed.len() + optional.len());
    assert_eq!(needed.iter().cloned().collect::<HashSet<_>>(), used(false));
    let only_optional: HashSet<_> = &used(true) - &used(false);
    assert_eq!(optional.into_iter().collect::<HashSet<_>>(), only_optional);
}

// Special paints

#[test]
fn a_metallic_is_the_only_step_and_is_used_or_bought() {
    let mut scene = scene();
    scene.paints.push(metallic("steel"));
    scene.paints.push(ResolvedPaint {
        owned: false,
        ..metallic("gold")
    });
    let paint = |code: &str| json!({ "paint": { "vendor": "Test", "code": code } });
    let areas = json!([
        with(area("armour", ARMOUR), paint("steel")),
        with(area("trim", BELT), paint("gold")),
    ]);
    let plan = scene.plan(&all_parts(), areas);
    let [armour, trim] = [find(&plan, "armour"), find(&plan, "trim")];
    assert_eq!(steps(armour), [(Step::Base, false)]);
    assert_eq!(armour.steps[0].result.advice, Advice::UseOwned);
    assert!(armour.steps[0].result.recommended.is_none());
    assert_eq!(armour.paints[0].code, "steel");
    assert_eq!(trim.steps[0].result.advice, Advice::Buy);
    assert!(trim.paints.is_empty());
    assert_eq!(
        listed(&plan.shopping_list.needed),
        [("gold", vec!["trim base"])]
    );
    let taken: Vec<_> = plan
        .take_from_shelf
        .needed
        .iter()
        .map(|p| &p.code)
        .collect();
    assert_eq!(taken, ["steel"]);
}

#[test]
fn paints_of_every_highlight_are_listed_and_shared() {
    let colours =
        json!({ "base": lab_json([30.0, 45.0, 30.0]), "dry_brush": "#e5695b", "edges": "#e5695b" });
    let plate = json!({ "steps": Step::ALL, "colours": colours });
    let request = |scene: Scene| {
        let areas = json!([with(area("plate", CLOAK), plate.clone())]);
        scene.plan(&all_parts(), areas)
    };
    let missing = request(with_shop(&[("light", [58.0, 50.0, 30.0])]));
    let needed = listed(&missing.shopping_list.needed);
    let names: HashSet<_> = needed.iter().flat_map(|(_, names)| names).collect();
    assert!(names.contains(&"plate dry_brush") && names.contains(&"plate edges"));

    let own = request(scene());
    let steps = &own.areas[0].steps;
    assert_eq!(steps.len(), Step::ALL.len());
    let parts = |s: &PlanStep| s.result.recommended.as_ref().unwrap().ingredients.len();
    let apart: usize = steps.iter().map(parts).sum();
    assert!(own.areas[0].paints.len() < apart);
}

// Warnings and problems

#[test]
fn an_area_with_several_colours_is_reported() {
    let left = [0.0, 0.0, 0.2, 1.0];
    let parts = [
        (CLOAK, even(Lab::new(45.0, -10.0, -25.0))),
        (left, even(Lab::new(55.0, 40.0, 45.0))),
    ];
    let plan = scene().plan(&parts, json!([area("cloak", CLOAK)]));
    assert!(
        plan.areas[0]
            .warnings
            .contains(&PlanWarning::SeveralColours)
    );
    let given = with(
        area("cloak", CLOAK),
        json!({ "colours": { "base": "#336699" } }),
    );
    let plan = scene().plan(&parts, json!([given]));
    assert!(plan.areas[0].warnings.is_empty());
}

#[test]
fn steps_that_come_out_alike_are_named() {
    // The only paint is used for every step.
    let scene = Scene::new(vec![owned("grey", GREY)]);
    let plan = scene.plan(&all_parts(), json!([area("armour", ARMOUR)]));
    let warning = PlanWarning::StepsAlike(ALL_STEPS.map(|(step, _)| step).to_vec());
    assert_eq!(plan.areas[0].warnings, [warning]);
}

#[test]
fn a_problem_with_one_area_does_not_stop_the_others() {
    let mut scene = scene();
    scene.paints.push(ResolvedPaint {
        chart_colour: None,
        ..metallic("unknown")
    });
    let unknown = json!({ "vendor": "Test", "code": "unknown" });
    let known = json!({ "vendor": "Vallejo", "code": "72.040" });
    let problems = [
        (json!({}), "outlines"),
        (json!({ "colours": { "highlight": "#FFFFFF" } }), "outlines"),
        (
            json!({ "outlines": [[[0.1, 0.1], [0.2, 0.2]]] }),
            "3 points",
        ),
        (
            json!({ "outlines": [outline([0.1, 0.1, 0.12, 0.12])] }),
            "64",
        ),
        (json!({ "colours": { "base": "reddish" } }), "reddish"),
        (
            json!({ "colours": { "base": "#FFFFFF" }, "paint": known }),
            "a base colour and a paint",
        ),
        (
            json!({ "paint": unknown, "steps": ["base", "edges"] }),
            "colours.edges",
        ),
        (
            json!({ "colours": { "base": "#FFFFFF", "edges": "#FFFFFF" }, "steps": ["base"] }),
            "Add edges to steps",
        ),
        (
            json!({ "colours": { "base": "#FFFFFF" }, "steps": [] }),
            "steps",
        ),
        (json!({ "paint": { "code": "99.999" } }), "99.999"),
        (json!({ "paint": { "name": "Wolf Grey" } }), "Wolf Grey"),
    ];
    for (fields, expected) in problems {
        let gem = with(json!({ "name": "gem" }), fields.clone());
        let plan = scene.plan(&all_parts(), json!([area("cloak", CLOAK), gem]));
        assert_eq!(plan.areas.len(), 1, "{fields}");
        let [problem] = plan.not_planned.as_slice() else {
            panic!("{fields}")
        };
        assert_eq!(problem.name, "gem");
        assert!(problem.message.contains(expected), "{}", problem.message);
        let alone = scene.try_plan(&all_parts(), json!([gem])).unwrap_err();
        assert!(alone.contains("gem") && alone.contains(expected), "{alone}");
    }
}

#[test]
fn names_and_the_picture_must_be_right() {
    let cloak = area("cloak", CLOAK);
    for areas in [
        json!([]),
        json!([cloak, cloak]),
        json!([cloak, area(" Cloak ", ARMOUR)]),
        json!([area(" ", CLOAK)]),
    ] {
        let message = scene().try_plan(&all_parts(), areas).unwrap_err();
        assert!(message.contains("\"outlines\""), "{message}");
    }
    let request = json!({ "picture": "/nowhere/knight.png", "areas": [cloak] });
    let request = serde_json::from_value(request).unwrap();
    let message = plan(&KubelkaMunk, &scene().paints, &request).unwrap_err();
    assert!(message.contains("/nowhere/knight.png"), "{message}");
}

// Contrast

/// Areas with these base colours, each planned with a paint of exactly that colour.
fn alike(lightness: &[f64]) -> Vec<Vec<String>> {
    let colours = [[0.0, 0.0], [20.0, 0.0], [-20.0, 0.0], [0.0, 20.0]];
    let own: Vec<_> = lightness
        .iter()
        .zip(colours)
        .map(|(l, [a, b])| owned(&format!("p{l}"), [*l, a, b]))
        .collect();
    let areas: Value = own
        .iter()
        .map(|p| json!({ "name": p.code, "steps": ["base"], "paint": { "code": p.code } }))
        .collect();
    Scene::new(own).plan(&[], areas).alike
}

#[test]
fn areas_with_nearly_the_same_lightness_are_named_together() {
    assert_eq!(alike(&[40.0, 44.9]), [["p40", "p44.9"]]);
    assert!(alike(&[40.0, 45.0]).is_empty());
    assert_eq!(alike(&[48.0, 40.0, 80.0, 44.0]), [["p40", "p44", "p48"]]);
}

#[test]
fn a_metallic_uses_its_measured_estimated_or_picture_colour_but_never_the_chart() {
    let armour = |[measured, estimated]: [Option<[f64; 3]>; 2], place: Value| {
        let mut scene = scene();
        scene.paints.push(ResolvedPaint {
            measured_colour: measured.map(Colour::Lab),
            estimated_colour: estimated.map(Colour::Lab),
            ..metallic("steel")
        });
        let paint = json!({ "paint": { "vendor": "Test", "code": "steel" } });
        let steel = with(with(json!({ "name": "armour" }), paint), place);
        // As light as the chart colour of the metallic.
        let light = json!({ "name": "robe", "colours": { "base": "#DADADA" } });
        let plan = scene.plan(&all_parts(), json!([steel, light]));
        (find(&plan, "armour").base_colour(), plan.alike)
    };
    let placed = json!({ "outlines": [outline(ARMOUR)] });
    let (dark, grey) = (Some([30.0, 0.0, 0.0]), Some([40.0, 0.0, 0.0]));
    for (known, lightness) in [
        ([dark, None], 30.0),
        ([dark, grey], 30.0),
        ([None, grey], 40.0),
    ] {
        let (colour, alike) = armour(known, placed.clone());
        assert!((colour.unwrap().l - lightness).abs() < 1e-9 && alike.is_empty());
    }
    let (colour, alike) = armour([None; 2], placed);
    assert!(delta_e(colour.unwrap(), Lab::new(55.0, 0.0, 0.0)) < 2.0);
    assert!(alike.is_empty());
    let (colour, alike) = armour([None; 2], json!({}));
    assert!(colour.is_none() && alike.is_empty());
}

// Several pictures

const SIDE: [f64; 4] = [0.2, 0.2, 0.6, 0.8];

impl Scene {
    fn file(&self, name: &str, parts: &[([f64; 4], Fill)]) -> PathBuf {
        picture(self.dir.path(), name, (100, 100), parts)
    }

    /// The same places in three pictures, each with other colours.
    fn three(&self) -> [(&'static str, PathBuf); 3] {
        let two = |a: [f64; 3], b: [f64; 3]| [(CLOAK, shaded(a)), (ARMOUR, shaded(b))];
        [
            ("front", self.file("front.png", &two(BLUE, GREY))),
            ("back", self.file("back.png", &two(BROWN, BLUE))),
            ("side", self.file("side.png", &[(SIDE, shaded(GREY))])),
        ]
    }

    fn ask(&self, request: Value) -> Result<PaintPlan, String> {
        plan(
            &KubelkaMunk,
            &self.paints,
            &serde_json::from_value(request).unwrap(),
        )
    }

    fn three_sides(&self, areas: Value) -> Result<PaintPlan, String> {
        let pictures = self.three();
        let pictures: Vec<_> = pictures
            .iter()
            .map(|(label, file)| json!({ "label": label, "file": file }))
            .collect();
        self.ask(json!({ "pictures": pictures, "areas": areas }))
    }
}

fn in_picture(label: &str, name: &str, place: [f64; 4]) -> Value {
    with(area(name, place), json!({ "picture": label }))
}

#[test]
fn areas_from_several_pictures_have_the_colours_of_their_own_picture() {
    let scene = scene();
    let share = json!({ "share": 0.3 });
    let areas = [
        ("front", with(area("cloak", CLOAK), share.clone())),
        ("back", with(area("strap", CLOAK), share.clone())),
        ("side", with(area("pack", SIDE), share)),
    ];
    let named = areas
        .iter()
        .map(|(p, a)| with(a.clone(), json!({ "picture": p })));
    let together = scene.three_sides(named.collect()).unwrap();
    assert_eq!(together.pictures.len(), 3);
    for ((label, area), (_, file)) in areas.iter().zip(scene.three()) {
        let alone = scene
            .ask(json!({ "picture": file, "areas": [area] }))
            .unwrap();
        let own = find(&together, area["name"].as_str().unwrap());
        assert_eq!(own.picture.as_deref(), Some(*label));
        let colours = |a: &AreaPlan| {
            a.steps
                .iter()
                .map(|s| s.original_colour)
                .collect::<Vec<_>>()
        };
        assert_eq!(colours(own), colours(&alone.areas[0]));
        assert_eq!(own.steps.len(), alone.areas[0].steps.len());
    }
}

#[test]
fn outlines_overlap_only_within_one_picture() {
    let everywhere = [0.0, 0.0, 1.0, 1.0];
    let given = |a: Value| with(a, json!({ "share": 0.3 }));
    let base = |second: &str| {
        let areas = json!([
            given(in_picture("front", "cloak", CLOAK)),
            given(in_picture(second, "rest", everywhere)),
        ]);
        let plan = scene().three_sides(areas).unwrap();
        (plan.areas.len(), plan.not_planned)
    };
    assert_eq!(base("back").0, 2);
    let (planned, problems) = base("front");
    assert_eq!((planned, problems[0].name.as_str()), (1, "cloak"));
}

#[test]
fn shares_come_from_the_picture_with_most_areas_of_unknown_share() {
    let shares = |areas: Value| {
        let plan = scene().three_sides(areas).unwrap();
        let share = |a: &AreaPlan| {
            let estimated = a.warnings.contains(&PlanWarning::ShareEstimated);
            ((a.share * 1000.0).round(), estimated)
        };
        plan.areas.iter().map(share).collect::<Vec<_>>()
    };
    let most = shares(json!([
        in_picture("side", "pack", SIDE),
        in_picture("back", "strap", CLOAK),
        in_picture("back", "hood", ARMOUR),
    ]));
    assert_eq!(most, [(500.0, true), (526.0, false), (474.0, false)]);
    let equal = shares(json!([
        in_picture("back", "strap", CLOAK),
        in_picture("front", "cloak", CLOAK),
    ]));
    assert_eq!(equal, [(1000.0, true), (1000.0, false)]);
    let given = shares(json!([
        with(in_picture("front", "cloak", CLOAK), json!({ "share": 0.4 })),
        with(
            in_picture("front", "armour", ARMOUR),
            json!({ "share": 0.2 })
        ),
        in_picture("back", "strap", CLOAK),
    ]));
    assert_eq!(given, [(400.0, false), (200.0, false), (400.0, false)]);
}

#[test]
fn an_area_without_a_known_picture_does_not_stop_the_others() {
    let plan = scene()
        .three_sides(json!([
            in_picture("Front ", "cloak", CLOAK),
            area("armour", ARMOUR),
            in_picture("top", "hat", CLOAK),
        ]))
        .unwrap();
    assert_eq!(plan.areas.len(), 1);
    assert_eq!(plan.areas[0].picture.as_deref(), Some("front"));
    for problem in &plan.not_planned {
        assert!(problem.message.contains("front, back, side"), "{problem:?}");
    }
    assert_eq!(plan.not_planned.len(), 2);
}

#[test]
fn pictures_are_given_in_one_way_with_different_labels() {
    let scene = scene();
    let [(_, front), (_, back), _] = scene.three();
    let areas = json!([in_picture("a", "cloak", CLOAK)]);
    let ask = |mut request: Value| {
        request["areas"] = areas.clone();
        scene.ask(request)
    };
    let labelled = |label: &str, file: &PathBuf| json!({ "label": label, "file": file });
    let table = [
        (
            json!({ "picture": front, "pictures": [labelled("a", &back)] }),
            "not both",
        ),
        (json!({}), "no picture"),
        (
            json!({ "pictures": [labelled("a", &front), labelled("A ", &back)] }),
            "two pictures",
        ),
        (json!({ "pictures": [labelled("", &front)] }), "no label"),
        (
            json!({ "pictures": [labelled(&"x".repeat(61), &front)] }),
            "60",
        ),
    ];
    for (request, expected) in table {
        let error = ask(request).unwrap_err();
        assert!(error.contains(expected), "{expected}: {error}");
    }
    let same = ask(json!({ "pictures": [labelled("front", &front), labelled("a", &front)] }));
    let same = same.unwrap();
    assert_eq!(same.areas[0].picture.as_deref(), Some("front"));
    assert_eq!(same.same_pictures[0].kept_as, "front");
}

#[test]
fn one_picture_in_the_list_gives_the_same_plan_as_picture() {
    let scene = scene();
    let [(_, front), ..] = scene.three();
    let areas = json!([area("cloak", CLOAK), area("armour", ARMOUR)]);
    let mut one = scene
        .ask(json!({ "picture": front, "areas": areas }))
        .unwrap();
    let list = json!([{ "label": "reference", "file": front }]);
    let mut list = scene
        .ask(json!({ "pictures": list, "areas": areas }))
        .unwrap();
    for plan in [&mut one, &mut list] {
        plan.pictures.clear();
    }
    assert_eq!(format!("{one:?}"), format!("{list:?}"));
}

#[test]
fn a_colour_can_be_a_place_in_a_picture() {
    let scene = scene();
    let at = |x: f64, y: f64| json!({ "at": [x, y] });
    let given = json!({ "name": "cape", "share": 0.3, "colours": { "base": at(0.25, 0.5) } });
    let parts = [
        (CLOAK, even(Lab::new(45.0, -2.0, -20.0))),
        (ARMOUR, even(Lab::new(40.0, 25.0, 10.0))),
    ];
    let plan = scene.plan(&parts, json!([given]));
    let cape = find(&plan, "cape");
    let base = step(cape, Step::Base);
    let read = base.original_colour.unwrap();
    assert!(delta_e(read, Lab::new(45.0, -2.0, -20.0)) < 0.5);
    assert_eq!(base.source, Source::Given);
    for other in [Step::Shadow, Step::Highlight] {
        assert_eq!(step(cape, other).source, Source::WorkedOut);
    }

    let [picture] = plan.points.as_slice() else {
        panic!("one picture has points");
    };
    assert_eq!(picture.label, "reference");
    let [point] = picture.points.as_slice() else {
        panic!("one point");
    };
    assert_eq!(point.name, "cape base");
    assert_eq!(point.at, [0.25, 0.5]);
    assert_eq!(point.colour, read);

    // The result is the same as with the colour itself.
    let value = json!({ "lab": [read.l, read.a, read.b] });
    let given = json!({ "name": "cape", "share": 0.3, "colours": { "base": value } });
    let same = scene.plan(&parts, json!([given]));
    assert!(same.points.is_empty());
    assert_eq!(
        step(find(&same, "cape"), Step::Base).planned_colour,
        base.planned_colour
    );
}

#[test]
fn explains_points_it_cannot_read() {
    let scene = scene();
    let parts = [(CLOAK, even(Lab::new(45.0, -2.0, -20.0)))];
    for (colour, expected) in [
        (
            json!({ "picture": "back", "at": [0.5, 0.5] }),
            "no picture \"back\". Use one of: reference",
        ),
        (json!({ "picture": "reference" }), "no point"),
        (json!({ "at": [0.5] }), "from 0 to 1"),
        (json!({ "at": [0.5, 1.5] }), "from 0 to 1"),
        (json!({ "at": [0.5, 0.5], "side": 3 }), "side"),
        (json!({ "at": [0.5, 0.5], "picture": 3 }), "label"),
    ] {
        let good = area("cloak", CLOAK);
        let bad = json!({ "name": "cape", "colours": { "highlight": colour } });
        let error = scene.try_plan(&parts, json!([good, bad])).unwrap_err();
        assert!(error.starts_with("cape highlight: "), "{error}");
        assert!(error.contains(expected), "{error}");
    }

    let file = scene.draw(&parts);
    let other = picture(scene.dir.path(), "other.png", (60, 60), &parts);
    let request = json!({
        "pictures": [{ "label": "front", "file": file }, { "label": "side", "file": other }],
        "areas": [{ "name": "cape", "colours": { "base": { "at": [0.5, 0.5] } } }],
    });
    let request = serde_json::from_value(request).unwrap();
    let error = plan(&KubelkaMunk, &scene.paints, &request).unwrap_err();
    assert!(error.contains("front, side"), "{error}");
}
