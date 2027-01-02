mod common;

use common::knight::{CLOAK, Knight, on, step};
use paint_core::{
    advice::Advice,
    catalogue::{ProductType, ResolvedPaint},
    colour::{Colour, Lab},
    effects::{Effect, HowMuch, Material},
    mixer::KubelkaMunk,
    plan::{PaintPlan, RecipeFrom, Step, plan_in},
    project::{MOVED_LIMIT, Owner, Project, Shelf, ShelfChange, StepAt, StepRef, View},
    render::{plan_svg, to_png},
    replacements::With,
    solver::Verdict,
};
use serde_json::{Value, json};

fn paint(code: &str, lab: [f64; 3], owned: bool) -> ResolvedPaint {
    ResolvedPaint {
        vendor: "Test".into(),
        code: code.into(),
        name: format!("Paint {code}"),
        range: Some("Paints".into()),
        product_type: ProductType::Matte,
        owned,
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

const DARK: [f64; 3] = [20.0, 0.0, 0.0];
const MIDDLE: [f64; 3] = [50.0, 0.0, 0.0];
const LIGHT: [f64; 3] = [80.0, 0.0, 0.0];

/// Greys to own, a red to buy and a metallic.
fn shelf() -> Vec<ResolvedPaint> {
    vec![
        paint("dark", DARK, true),
        paint("middle", MIDDLE, true),
        paint("light", LIGHT, true),
        paint("red", [45.0, 60.0, 40.0], false),
        ResolvedPaint {
            product_type: ProductType::Metallic,
            mixable: false,
            ..paint("silver", [85.0, 0.0, 0.0], true)
        },
    ]
}

fn saved(code: &str) -> Value {
    json!({ "vendor": "Test", "code": code, "name": format!("Paint {code}") })
}

fn recipe(from: Option<&str>, code: &str, lab: [f64; 3], delta_e: f64) -> Value {
    let mut recipe = json!({
        "ingredients": [{ "paint": saved(code), "drops": 1 }],
        "predicted": { "lab": lab }, "delta_e": delta_e,
    });
    if let Some(from) = from {
        recipe["from"] = json!(from);
    }
    recipe
}

fn mixed(step: &str, optional: bool, code: &str, lab: [f64; 3]) -> Value {
    json!({
        "step": step, "done": false, "optional": optional, "source": "measured",
        "original_colour": { "lab": lab }, "aim": { "lab": lab },
        "recipe": recipe(Some("tool"), code, lab, 0.0), "verdict": "close", "advice": "mix",
    })
}

/// Waits for the red.
fn waiting() -> Value {
    let red = json!({ "lab": [45, 58, 38] });
    json!({
        "step": "base", "done": false, "optional": false, "source": "given",
        "original_colour": red, "aim": red,
        "recipe": recipe(Some("tool"), "middle", MIDDLE, 40.0), "verdict": "out_of_reach",
        "advice": "buy", "suggested": saved("red"),
    })
}

fn area(name: &str, steps: Value) -> Value {
    json!({
        "input": { "name": name, "colours": { "base": "#808080" } },
        "share": 0.5, "share_estimated": false, "size": "normal", "several_colours": false,
        "steps": steps,
    })
}

/// A flat cloak with optional steps, a flag that waits for a paint, and a metallic blade.
fn file() -> Value {
    let blade = json!([{
        "step": "base", "done": false, "optional": false, "source": "given",
        "paint": saved("silver"), "advice": "use_owned",
    }]);
    json!({
        "version": 1, "name": "Knight", "created": "2026-12-29", "changed": "2026-12-29T10:00:00Z",
        "finished": false,
        "pictures": [{
            "label": "front", "kind": "reference", "file": "9f2c1a77b0e4d3c5.png",
            "id": "9f2c", "added": "2026-12-29",
        }],
        "areas": [
            area("cloak", json!([
                mixed("shadow", true, "dark", DARK),
                mixed("base", false, "middle", MIDDLE),
                mixed("highlight", true, "light", LIGHT),
            ])),
            area("flag", json!([waiting()])),
            area("blade", blade),
        ],
    })
}

fn parse(file: &Value) -> Result<Project, String> {
    Project::parse(file.to_string().as_bytes())
}

fn project() -> Project {
    parse(&file()).unwrap()
}

fn view(project: &Project, paints: &[ResolvedPaint]) -> View {
    project.view(&KubelkaMunk, &Shelf::new(paints), &[])
}

fn whole(area: &str) -> StepRef {
    StepRef::area(area, None)
}

fn one(area: &str, step: Step) -> StepRef {
    StepRef::area(area, Some(step))
}

fn at(area: &str, step: Step) -> StepAt {
    StepAt::area(area, step)
}

fn mark(project: &mut Project, wanted: &StepRef, done: bool) {
    let paints = shelf();
    project.mark(wanted, done, &Shelf::new(&paints)).unwrap();
}

fn choose(project: &mut Project, area: &str, drops: &[(&str, f64)]) -> Result<StepAt, String> {
    choose_on(project, &shelf(), area, drops)
}

fn choose_on(
    project: &mut Project,
    paints: &[ResolvedPaint],
    area: &str,
    drops: &[(&str, f64)],
) -> Result<StepAt, String> {
    let ingredients: Vec<_> = drops
        .iter()
        .map(|(code, drops)| json!({ "paint": { "code": code }, "drops": drops }))
        .collect();
    let own = json!({ "area": area, "step": "base", "ingredients": ingredients });
    let own = serde_json::from_value(own).unwrap();
    project.choose_recipe(&KubelkaMunk, &Shelf::new(paints), &own)
}

fn codes(list: &[paint_core::advice::ListedPaint]) -> Vec<&str> {
    list.iter().map(|l| l.paint.code.as_str()).collect()
}

// The saved form

/// Everything about the recipes that must not change.
fn recipes(plan: &PaintPlan) -> Vec<String> {
    let steps = plan.areas.iter().flat_map(|a| &a.steps);
    steps
        .map(|s| {
            let r = &s.result;
            let all = r.recommended.iter().chain(&r.alternatives);
            let all: Vec<_> = all
                .map(|r| {
                    let drops = r.ingredients.iter().map(|i| (&i.paint.code, i.drops));
                    (drops.collect::<Vec<_>>(), format!("{:.2}", r.delta_e))
                })
                .collect();
            let bought = r.suggested.as_ref().map(|s| &s.paint.code);
            format!(
                "{:?} {all:?} {bought:?} {:?} {:?} {}",
                s.step, r.verdict, r.advice, s.less_vivid
            )
        })
        .collect()
}

#[test]
fn a_saved_plan_is_the_same_after_reading_it_back() {
    let mut knight = Knight::new();
    let request = knight.request(
        knight.front_and_back(),
        json!([
            on("front", "cloak", CLOAK),
            { "name": "flag", "colours": { "base": "#ff00ff", "highlight": "#ff80ff" } },
            { "name": "blade", "paint": { "code": "72.054" }, "share": 0.1 },
        ]),
    );
    let pictures = request.open().unwrap();
    let plan = plan_in(&KubelkaMunk, &knight.paints, &request.areas, &pictures).unwrap();
    let stored = knight.save_as("Knight", &request).unwrap();

    let json = stored.project.to_json();
    let read = Project::parse(json.as_bytes()).unwrap();
    assert_eq!(read, stored.project);
    assert_eq!(read.to_json(), json);
    assert!(json.lines().all(|l| l.len() < 160), "{json}");

    let opened = stored.open_pictures();
    let shown = read.view(&KubelkaMunk, &Shelf::new(&knight.paints), &opened);
    assert_eq!(recipes(&shown.plan), recipes(&plan));
    let [before, after] = [&plan, &shown.plan].map(|p| to_png(&plan_svg(p)).unwrap());
    assert!(before == after, "the plan picture changed");
    assert_eq!(
        codes(&shown.plan.shopping_list.needed),
        codes(&plan.shopping_list.needed)
    );
    assert_eq!(shown.plan.alike, plan.alike);
    assert!(shown.shelf_changes.is_empty());

    knight
        .paints
        .iter_mut()
        .for_each(|p| p.owned = p.code == "72.001");
    let later = read.view(&KubelkaMunk, &Shelf::new(&knight.paints), &[]);
    assert_eq!(recipes(&later.plan)[..3], recipes(&plan)[..3]);
    assert!(!later.shelf_changes.is_empty());
}

#[test]
fn a_verdict_at_its_limit_stays() {
    let mut file = file();
    let step = &mut file["areas"][0]["steps"][1];
    step["recipe"]["delta_e"] = json!(5.0001);
    step["verdict"] = json!("near");
    let shown = view(&parse(&file).unwrap(), &shelf());
    assert_eq!(
        shown.plan.areas[0].steps[1].result.verdict,
        Some(Verdict::Near)
    );
}

#[test]
fn a_metallic_is_used_as_it_is() {
    let shown = view(&project(), &shelf());
    let blade = &shown.plan.areas[2].steps[0];
    assert_eq!(blade.result.advice, Advice::UseOwned);
    assert!(blade.result.recommended.is_none());
    assert_eq!(shown.plan.areas[2].paints[0].code, "silver");

    let mut paints = shelf();
    paints[4].owned = false;
    let shown = view(&project(), &paints);
    assert!(codes(&shown.plan.shopping_list.needed).contains(&"silver"));
}

#[test]
fn a_paint_that_is_no_longer_known_has_its_saved_name_and_is_not_owned() {
    let paints = &shelf()[1..];
    let shown = view(&project(), paints);
    let recipe = shown.plan.areas[0].steps[0]
        .result
        .recommended
        .as_ref()
        .unwrap();
    let paint = &recipe.ingredients[0].paint;
    assert_eq!((paint.name.as_str(), paint.owned), ("Paint dark", false));
}

#[test]
fn what_to_take_and_buy_follows_the_shelf_of_today() {
    let shown = view(&project(), &shelf());
    let taken = |list: &[ResolvedPaint]| list.iter().map(|p| p.code.clone()).collect::<Vec<_>>();
    assert_eq!(
        taken(&shown.plan.take_from_shelf.needed),
        ["middle", "silver"]
    );
    assert_eq!(
        taken(&shown.plan.take_from_shelf.optional),
        ["dark", "light"]
    );
    assert_eq!(codes(&shown.plan.shopping_list.needed), ["red"]);

    let mut paints = shelf();
    paints[0].owned = false;
    paints[1].owned = false;
    let shown = view(&project(), &paints);
    assert_eq!(codes(&shown.plan.shopping_list.needed), ["middle", "red"]);
    assert_eq!(codes(&shown.plan.shopping_list.optional), ["dark"]);
}

#[test]
fn each_broken_rule_names_its_place() {
    let table: Vec<(&str, Value, &str)> = vec![
        ("/version", json!(2), "version is 2"),
        ("/version", Value::Null, "version"),
        ("/name", json!(" "), "no name"),
        ("/name", json!("x".repeat(81)), "80"),
        ("/created", json!("yesterday"), "created"),
        ("/changed", json!("2026-12-29"), "changed"),
        ("/note", json!(""), "note"),
        ("/finished", json!("no"), "boolean"),
        ("/pictures/0/label", json!(""), "picture 1"),
        ("/pictures/0/label", json!("x".repeat(61)), "60"),
        ("/pictures/0/kind", json!("photo"), "picture 1 (front)"),
        ("/pictures/0/file", json!("../a.png"), "picture 1 (front)"),
        ("/pictures/0/added", json!("x"), "picture 1 (front)"),
        ("/areas/1/input/name", json!("CLOAK "), "area 2"),
        ("/areas/0/input/size", json!(1), "area 1 (cloak)"),
        ("/areas/0/share", json!(0), "area 1 (cloak): share"),
        ("/areas/0/share", json!(1.1), "area 1 (cloak): share"),
        ("/areas/0/size", json!("huge"), "area 1 (cloak)"),
        ("/areas/0/note", json!(" "), "area 1 (cloak): note"),
        (
            "/areas/0/steps",
            json!([]),
            "area 1 (cloak): it has no steps",
        ),
        (
            "/areas/0/steps/0/step",
            json!("base"),
            "area 1 (cloak): each step",
        ),
        ("/areas/0/steps/0/extra", json!(1), "step 1 (shadow)"),
        ("/areas/0/steps/0/done", Value::Null, "step 1 (shadow)"),
        ("/areas/0/steps/0/aim", Value::Null, "step shadow: aim"),
        (
            "/areas/0/steps/0/original_colour",
            Value::Null,
            "step shadow",
        ),
        (
            "/areas/0/steps/0/verdict",
            Value::Null,
            "step shadow: recipe and verdict",
        ),
        (
            "/areas/0/steps/0/recipe/from",
            Value::Null,
            "step shadow: from",
        ),
        (
            "/areas/0/steps/0/recipe/delta_e",
            json!(-1),
            "step shadow: delta_e",
        ),
        ("/areas/0/steps/0/recipe/ingredients", json!([]), "1 to 3"),
        (
            "/areas/0/steps/0/recipe/ingredients/0/drops",
            json!(0),
            "drop",
        ),
        ("/areas/0/steps/0/recipe/ingredients/0/drops", json!(7), "6"),
        (
            "/areas/0/steps/0/recipe/ingredients/0/paint/code",
            json!(""),
            "code",
        ),
        ("/areas/2/steps/0/aim", json!("#808080"), "used as it is"),
    ];
    for (place, value, expected) in table {
        let mut file = file();
        match file.pointer_mut(place) {
            Some(field) => *field = value,
            None => {
                let (parent, field) = place.rsplit_once('/').unwrap();
                file.pointer_mut(parent).unwrap()[field] = value;
            }
        }
        let error = parse(&file).expect_err(place);
        assert!(error.contains(expected), "{place}: {error}");
    }

    let mut twice = file();
    let picture = twice["pictures"][0].clone();
    twice["pictures"].as_array_mut().unwrap().push(picture);
    assert!(parse(&twice).unwrap_err().contains("picture 2 (front)"));

    let mut lost = file();
    lost["areas"][0]["input"] = json!({
        "name": "cloak", "picture": "side", "outlines": [[[0, 0], [1, 0], [1, 1]]]
    });
    assert!(parse(&lost).unwrap_err().contains("area 1 (cloak)"));
    assert!(Project::parse(b"{").is_err());
    assert!(
        parse(&json!({ "name": "x" }))
            .unwrap_err()
            .contains("version")
    );
}

// Recipes the user picks

#[test]
fn an_offered_recipe_changes_places_with_the_recommended_one() {
    let mut file = file();
    let light = recipe(None, "light", LIGHT, 27.5);
    file["areas"][0]["steps"][1]["alternatives"] = json!([light]);
    let mut project = parse(&file).unwrap();
    // The same recipe in other words: 2 drops of one paint are 1 drop.
    choose(&mut project, "cloak", &[("light", 2.0)]).unwrap();
    let base = step(&project, "cloak", Step::Base).clone();
    let recipe = base.recipe.as_ref().unwrap();
    assert_eq!(recipe.from, Some(RecipeFrom::Alternative));
    assert_eq!((recipe.delta_e, recipe.ingredients[0].drops), (27.5, 1));
    assert_eq!(base.verdict, Some(Verdict::OutOfReach));
    assert_eq!(base.alternatives.len(), 1);
    assert_eq!(base.alternatives[0].ingredients[0].paint.code, "middle");
    parse(&serde_json::from_str(&project.to_json()).unwrap()).unwrap();

    choose(&mut project, "cloak", &[("middle", 1.0)]).unwrap();
    let base = step(&project, "cloak", Step::Base);
    assert_eq!(
        base.recipe.as_ref().unwrap().ingredients[0].paint.code,
        "middle"
    );
    assert_eq!(base.alternatives.len(), 1);
}

#[test]
fn an_own_recipe_is_predicted_and_reduced() {
    let mut project = project();
    choose(&mut project, "cloak", &[("dark", 4.0), ("light", 8.0)]).unwrap();
    let base = step(&project, "cloak", Step::Base);
    let recipe = base.recipe.as_ref().unwrap();
    assert_eq!(recipe.from, Some(RecipeFrom::Own));
    let drops: Vec<_> = recipe.ingredients.iter().map(|i| i.drops).collect();
    assert_eq!(drops, [1, 2]);
    let predicted = recipe.predicted.lab();
    assert!((DARK[0]..LIGHT[0]).contains(&predicted.l));
    assert_eq!(base.verdict, Some(Verdict::of(recipe.delta_e)));
}

#[test]
fn a_chosen_recipe_makes_the_paint_to_buy_optional() {
    let mut project = project();
    // The recipe on offer is the one that the step has while it waits.
    choose(&mut project, "flag", &[("middle", 1.0)]).unwrap();
    let base = step(&project, "flag", Step::Base);
    assert_eq!(
        base.recipe.as_ref().unwrap().from,
        Some(RecipeFrom::Alternative)
    );
    assert_eq!(base.advice, Advice::NotReachable);
    let shown = view(&project, &shelf());
    assert!(shown.plan.shopping_list.needed.is_empty());
    assert_eq!(codes(&shown.plan.shopping_list.optional), ["red"]);
}

#[test]
fn own_recipes_follow_the_rules() {
    let mut paints = shelf();
    paints.push(paint("fourth", LIGHT, true));
    paints.push(ResolvedPaint {
        chart_colour: None,
        ..paint("plain", LIGHT, true)
    });
    let table: [(&[(&str, f64)], &str); 10] = [
        (&[], "1 to 3"),
        (
            &[
                ("dark", 1.0),
                ("middle", 1.0),
                ("light", 1.0),
                ("fourth", 1.0),
            ],
            "1 to 3",
        ),
        (&[("red", 1.0)], "shelf_add"),
        (&[("silver", 1.0)], "cannot be mixed"),
        (&[("plain", 1.0)], "no colour value"),
        (&[("dark", 1.0), ("dark", 2.0)], "twice"),
        (&[("dark", 1.5)], "whole"),
        (&[("dark", 0.0)], "whole"),
        (&[("dark", 1.0), ("light", 6.0)], "note"),
        (&[("unknown", 1.0)], "unknown"),
    ];
    for (drops, expected) in table {
        let mut changed = project();
        let error = choose_on(&mut changed, &paints, "cloak", drops).unwrap_err();
        assert!(error.contains(expected), "{drops:?}: {error}");
        assert_eq!(changed, project());
    }
    let error = choose(&mut project(), "blade", &[("dark", 1.0)]).unwrap_err();
    assert!(error.contains("as it is"), "{error}");
    let error = choose(&mut project(), "boots", &[("dark", 1.0)]).unwrap_err();
    assert!(error.contains("cloak, flag, blade"), "{error}");
}

#[test]
fn a_done_step_records_what_was_used() {
    let mut project = project();
    mark(&mut project, &one("cloak", Step::Base), true);
    choose(&mut project, "cloak", &[("dark", 1.0), ("light", 2.0)]).unwrap();
    let base = step(&project, "cloak", Step::Base);
    assert!(base.done && base.is_chosen());
}

// Painting

#[test]
fn steps_are_marked_alone_or_by_area_and_taken_back() {
    let mut project = project();
    mark(&mut project, &one("Cloak", Step::Base), true);
    assert_eq!(project.done_steps(), [at("cloak", Step::Base)]);
    mark(&mut project, &whole("cloak"), true);
    let progress = project.progress();
    assert_eq!(
        (progress.done, progress.total, progress.optional_done),
        (1, 3, 2)
    );
    mark(&mut project, &one("cloak", Step::Highlight), false);
    let done = [at("cloak", Step::Shadow), at("cloak", Step::Base)];
    assert_eq!(project.done_steps(), done);

    let paints = shelf();
    let shelf = Shelf::new(&paints);
    let missing = project.mark(&one("flag", Step::Shadow), true, &shelf);
    assert!(missing.unwrap_err().contains("Its steps: base"));
    assert!(project.mark(&whole("boots"), true, &shelf).is_err());
}

#[test]
fn a_step_can_be_done_without_owning_its_paint() {
    let mut paints = shelf();
    paints[1].owned = false;
    let mut project = project();
    let step = one("cloak", Step::Base);
    let marked = project.mark(&step, true, &Shelf::new(&paints)).unwrap();
    assert_eq!(marked[0].not_owned[0].code, "middle");
    assert_eq!(project.progress().done, 1);
}

#[test]
fn the_next_step_skips_optional_ones_and_names_them() {
    let mut project = project();
    let next = project.next().unwrap();
    assert_eq!(next.at, at("cloak", Step::Base));
    assert_eq!(next.optional_before, [Step::Shadow]);
    assert_eq!(next.then, Some(at("flag", Step::Base)));

    mark(&mut project, &one("cloak", Step::Base), true);
    let next = project.next().unwrap();
    assert_eq!(next.at, at("flag", Step::Base));
    assert!(next.optional_before.is_empty());

    mark(&mut project, &whole("flag"), true);
    mark(&mut project, &whole("blade"), true);
    let shown = view(&project, &shelf());
    assert!(shown.next.is_none());
    let open = [at("cloak", Step::Shadow), at("cloak", Step::Highlight)];
    assert_eq!(shown.only_optional, open);

    mark(&mut project, &whole("cloak"), true);
    let shown = view(&project, &shelf());
    assert!(shown.next.is_none() && shown.only_optional.is_empty());
}

#[test]
fn a_bought_paint_is_used_unmixed_and_written_when_the_step_is_done() {
    let mut paints = shelf();
    paints[3].owned = true;
    let mut project = project();
    let shown = view(&project, &paints);
    let flag = &shown.plan.areas[1].steps[0];
    let used = flag.result.recommended.as_ref().unwrap();
    assert_eq!(used.ingredients[0].paint.code, "red");
    assert_eq!(flag.result.advice, Advice::UseOwned);
    assert!(shown.plan.shopping_list.needed.is_empty());
    let changes: Vec<_> = shown
        .shelf_changes
        .iter()
        .map(|(at, _)| at.clone())
        .collect();
    assert_eq!(changes, [at("flag", Step::Base)]);
    assert_eq!(step(&project, "flag", Step::Base).advice, Advice::Buy);

    project
        .mark(&whole("flag"), true, &Shelf::new(&paints))
        .unwrap();
    let base = step(&project, "flag", Step::Base);
    let recipe = base.recipe.as_ref().unwrap();
    assert_eq!(recipe.ingredients[0].paint.code, "red");
    assert_eq!(recipe.from, Some(RecipeFrom::Tool));
    assert_eq!((base.advice, &base.suggested), (Advice::UseOwned, &None));
    assert_eq!(base.alternatives[0].ingredients[0].paint.code, "middle");
}

#[test]
fn a_chosen_recipe_wins_over_a_bought_paint() {
    let mut project = project();
    choose(&mut project, "flag", &[("dark", 1.0), ("light", 1.0)]).unwrap();
    let mut paints = shelf();
    paints[3].owned = true;
    let shown = view(&project, &paints);
    let used = shown.plan.areas[1].steps[0]
        .result
        .recommended
        .as_ref()
        .unwrap();
    assert_eq!(used.ingredients.len(), 2);
    project
        .mark(&whole("flag"), true, &Shelf::new(&paints))
        .unwrap();
    assert!(step(&project, "flag", Step::Base).is_chosen());
}

#[test]
fn shelf_changes_are_named_for_open_steps_only() {
    let changes = |project: &Project, paints: &[ResolvedPaint]| view(project, paints).shelf_changes;
    let mut project = project();
    assert!(changes(&project, &shelf()).is_empty());

    let mut paints = shelf();
    paints[1].owned = false;
    let found = changes(&project, &paints);
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(found[0].0, at("cloak", Step::Base));
    assert!(matches!(&found[0].1, ShelfChange::PaintMissing(p) if p[0].code == "middle"));

    let moved = |l: f64| {
        let mut paints = shelf();
        paints[0].measured_colour = Some(Colour::Lab([l, 0.0, 0.0]));
        paints
    };
    let distance =
        |l: f64| paint_core::colour::delta_e(Lab::new(DARK[0], 0.0, 0.0), Lab::new(l, 0.0, 0.0));
    let limit = (0..1000)
        .map(|n| DARK[0] + f64::from(n) / 100.0)
        .find(|l| distance(*l) >= MOVED_LIMIT)
        .unwrap();
    assert!(changes(&project, &moved(limit - 0.02)).is_empty());
    let found = changes(&project, &moved(limit + 0.02));
    assert!(matches!(found[..], [(_, ShelfChange::ColourMoved(by))] if by >= MOVED_LIMIT));

    mark(&mut project, &whole("cloak"), true);
    assert!(changes(&project, &moved(60.0)).is_empty());
}

#[test]
fn notes_are_set_replaced_and_removed() {
    let mut project = project();
    project.set_note(None, "three models").unwrap();
    project.set_note(Some("Cloak"), " thin it ").unwrap();
    let shown = view(&project, &shelf());
    assert_eq!(shown.note.as_deref(), Some("three models"));
    assert_eq!(shown.plan.areas[0].note.as_deref(), Some("thin it"));
    project.set_note(Some("cloak"), "thinner").unwrap();
    assert_eq!(project.areas[0].note.as_deref(), Some("thinner"));
    project.set_note(Some("cloak"), "").unwrap();
    project.set_note(None, "  ").unwrap();
    assert_eq!(project, self::project());
    assert!(project.set_note(Some("boots"), "x").is_err());
}

// Highlights

#[test]
fn a_project_from_before_the_highlights_is_written_back_unchanged() {
    let old = include_str!("details/project-before-highlights.json");
    let project = Project::parse(old.as_bytes()).unwrap();
    assert_eq!(project.to_json(), old);
    let mut steps = project.areas.iter().flat_map(|a| &a.steps);
    assert!(steps.any(|s| s.step == Step::Highlight && s.optional));
}

#[test]
fn steps_have_one_order_and_are_there_once() {
    let step = |name: &str| mixed(name, false, "light", LIGHT);
    let with = |names: &[&str]| {
        let mut file = file();
        file["areas"] = json!([area("cloak", names.iter().map(|n| step(n)).collect())]);
        parse(&file)
    };
    let all = ["shadow", "base", "highlight", "dry_brush", "edges"];
    let project = with(&all).unwrap();
    let written: Value = serde_json::from_str(&project.to_json()).unwrap();
    for (step, name) in project.areas[0].steps.iter().zip(all) {
        assert_eq!(step.step.name(), name);
    }
    assert_eq!(written["areas"][0]["steps"][4]["step"], "edges");
    for wrong in [&["base", "edges", "dry_brush"][..], &["edges", "edges"]] {
        let problem = with(wrong).unwrap_err();
        assert!(problem.contains("highlight, dry_brush, edges"), "{problem}");
    }
}

// Effects

fn mud() -> Value {
    json!({
        "effect": "mud", "how_much": "lot",
        "places": [{ "picture": "front", "strokes": [
            { "points": [[0.1, 0.2], [0.3, 0.4]], "radius": 0.02 },
            { "shape": [[0.1, 0.1], [0.2, 0.1], [0.2, 0.2]], "erase": true },
        ] }],
        "steps": [mixed("main", false, "middle", MIDDLE)],
    })
}

fn with_effects(effects: Value) -> Value {
    let mut file = file();
    file["effects"] = effects;
    file
}

fn of(effect: Effect, step: Step) -> StepAt {
    StepAt {
        of: Owner::Effect(effect),
        step,
    }
}

#[test]
fn effects_are_saved_and_read_back() {
    let mut file = with_effects(json!([mud()]));
    file["areas"][0]["input"]["material"] = json!("cloth");
    file["areas"][0]["leave_out"] =
        json!({ "highlight": [{ "points": [[0.5, 0.5]], "radius": 0.1 }] });
    let project = parse(&file).unwrap();
    assert_eq!(project.areas[0].input.material, Some(Material::Cloth));
    assert_eq!(project.areas[0].leave_out.of(Step::Highlight).len(), 1);
    assert!(project.areas[0].leave_out.of(Step::Edges).is_empty());
    assert_eq!(project.effects[0].how_much, HowMuch::Lot);
    assert_eq!(project.effects[0].strokes("Front").len(), 2);
    assert_eq!(
        Project::parse(project.to_json().as_bytes()).unwrap(),
        project
    );
    // Without any, the file has no word about them.
    let plain = self::project().to_json();
    for word in ["effects", "leave_out", "material"] {
        assert!(!plain.contains(word), "{word}");
    }
}

#[test]
fn damaged_effects_are_named() {
    let change = |change: &dyn Fn(&mut Value)| {
        let mut file = with_effects(json!([mud()]));
        change(&mut file);
        parse(&file).unwrap_err()
    };
    let stroke = |file: &mut Value| {
        file["effects"][0]["places"][0]["strokes"][1] =
            json!({ "points": [[0.1, 7]], "radius": 0.1 });
    };
    let error = change(&stroke);
    for word in ["effect mud", "picture front", "stroke 2", "0 to 1"] {
        assert!(error.contains(word), "{word}: {error}");
    }
    type Change = fn(&mut Value);
    let wrong: [(Change, &str); 8] = [
        (|f| f["effects"][0]["effect"] = json!("snow"), "effect snow"),
        (
            |f| f["effects"][0]["how_much"] = json!("much"),
            "how_much|much",
        ),
        (
            |f| f["effects"][0]["places"][0]["picture"] = json!("back"),
            "no such picture",
        ),
        (|f| f["effects"][0]["places"] = json!([]), "places is empty"),
        (
            |f| f["effects"][0]["places"][0]["strokes"][0]["erase"] = json!(true),
            "no stroke adds",
        ),
        (
            |f| f["effects"][0]["steps"][0]["step"] = json!("dark"),
            "steps are main",
        ),
        (
            |f| f["effects"] = json!([mud(), mud()]),
            "once, in the order",
        ),
        (
            |f| f["areas"][0]["leave_out"] = json!({ "edges": [{ "radius": 0.1 }] }),
            "area 1 (cloak): leave_out edges: stroke 1",
        ),
    ];
    for (change_it, text) in wrong {
        let error = change(&change_it);
        let is_told = text.split('|').any(|t| error.contains(t));
        assert!(is_told, "{text}: {error}");
    }
}

#[test]
fn an_area_has_no_steps_of_effects() {
    let mut wrong = file();
    wrong["areas"][1]["steps"][0]["step"] = json!("main");
    assert!(parse(&wrong).unwrap_err().contains("area 2 (flag)"));
    wrong = file();
    wrong["areas"][0]["input"]["steps"] = json!(["base", "rust"]);
    let error = parse(&wrong).unwrap_err();
    assert!(
        error.contains("edges") && !error.contains("dark"),
        "{error}"
    );
}

#[test]
fn steps_of_effects_come_after_all_areas() {
    let mut project = parse(&with_effects(json!([mud()]))).unwrap();
    assert_eq!(project.progress().total, 4);
    let next = project.next().unwrap();
    assert_eq!(next.at, at("cloak", Step::Base));
    for area in ["cloak", "flag", "blade"] {
        mark(&mut project, &whole(area), true);
    }
    assert_eq!(project.next().unwrap().at, of(Effect::Mud, Step::Main));
    let all: StepRef = serde_json::from_value(json!({ "effect": "mud" })).unwrap();
    mark(&mut project, &all, true);
    assert_eq!(project.next(), None);
    let done = project.done_steps();
    assert_eq!(done.last().unwrap().to_string(), "mud main");
    let shown = serde_json::to_value(done.last()).unwrap();
    assert_eq!(shown, json!({ "effect": "mud", "step": "main" }));
}

#[test]
fn a_step_is_named_by_area_or_effect() {
    let read = |value: Value| serde_json::from_value::<StepRef>(value).map_err(|e| e.to_string());
    assert!(read(json!({ "area": "cloak" })).is_ok());
    for wrong in [
        json!({ "step": "base" }),
        json!({ "area": "cloak", "effect": "mud" }),
    ] {
        assert!(read(wrong).unwrap_err().contains("either area or effect"));
    }
    let mut project = parse(&with_effects(json!([mud()]))).unwrap();
    let paints = shelf();
    let shelf = Shelf::new(&paints);
    let wrong: StepRef = serde_json::from_value(json!({ "effect": "rust" })).unwrap();
    let error = project.mark(&wrong, true, &shelf).unwrap_err();
    assert!(error.contains("no effect rust") && error.contains("mud"));
    let own = json!({ "effect": "mud", "step": "main", "ingredients": [
        { "paint": { "code": "dark" }, "drops": 1 },
    ] });
    let own = serde_json::from_value(own).unwrap();
    project.choose_recipe(&KubelkaMunk, &shelf, &own).unwrap();
    let step = project
        .step_on(&of(Effect::Mud, Step::Main), &shelf)
        .unwrap();
    assert_eq!(step.recipe_from, RecipeFrom::Own);
    let view = view(&project, &paints);
    assert_eq!(view.plan.effects[0].steps.len(), 1);
    assert!(
        view.plan
            .take_from_shelf
            .needed
            .iter()
            .any(|p| p.code == "dark")
    );
}

#[test]
fn strokes_follow_their_picture() {
    let mut file = with_effects(json!([mud()]));
    file["pictures"].as_array_mut().unwrap().push(json!({
        "label": "back", "kind": "reference", "file": "aaaa.png", "id": "aaaa",
        "added": "2026-12-29",
    }));
    let mut project = parse(&file).unwrap();
    project
        .relabel_picture("front", Some("left"), None)
        .unwrap();
    assert_eq!(project.effects[0].strokes("left").len(), 2);
    assert!(project.remove_picture("back").unwrap().is_empty());
    assert_eq!(project.remove_picture("left").unwrap(), [Effect::Mud]);
    assert!(project.effects.is_empty());
}

#[test]
fn a_saved_recipe_of_two_series_stays() {
    let mut paints = shelf();
    paints[0].range = Some("Another".into());
    let mut changed = project();
    let drops = [("dark", 1.0), ("light", 1.0)];
    let error = choose_on(&mut changed, &paints, "cloak", &drops).unwrap_err();
    assert!(error.contains("never mixed"), "{error}");

    choose(&mut changed, "cloak", &drops).unwrap();
    let text = serde_json::to_string(&changed).unwrap();
    assert!(text.contains("\"light\""));
    let shown = changed.view(&KubelkaMunk, &Shelf::new(&paints), &[]);
    let base = shown.plan.areas[0]
        .steps
        .iter()
        .find(|s| s.step == Step::Base);
    let recipe = base.unwrap().result.recommended.as_ref().unwrap();
    assert_eq!(recipe.ingredients.len(), 2);
}

// Paints that the user cannot get

fn without(
    project: &mut Project,
    paints: &[ResolvedPaint],
    gone: &str,
    with: &With,
) -> Result<Vec<String>, String> {
    let gone = paints.iter().find(|p| p.code == gone).unwrap();
    let steps = project.replace_paint(&KubelkaMunk, &Shelf::new(paints), gone, with)?;
    Ok(steps.iter().map(ToString::to_string).collect())
}

/// A pink that stands for the red.
fn with_pink() -> (Vec<ResolvedPaint>, With) {
    let mut paints = shelf();
    let red = paints.iter_mut().find(|p| p.code == "red").unwrap();
    red.unavailable = true;
    let pink = paint("pink", [55.0, 50.0, 20.0], false);
    paints.push(pink.clone());
    (paints, With::Paint(Box::new(pink)))
}

#[test]
fn only_a_paint_to_buy_is_taken_by_the_user() {
    let mut file = file();
    let base = |file: &mut Value| file["areas"][1]["steps"][0].take();
    let waiting = base(&mut file);
    let with = |change: fn(&mut Value)| {
        let mut file = file.clone();
        let mut step = waiting.clone();
        step["suggested_by_user"] = json!(true);
        change(&mut step);
        file["areas"][1]["steps"][0] = step;
        parse(&file)
    };
    let read = with(|_| {}).unwrap();
    assert!(read.to_json().contains("\"suggested_by_user\": true"));
    assert!(!project().to_json().contains("suggested_by_user"));
    for broken in [
        with(|s| s["advice"] = json!("mix")),
        with(|s| {
            s.as_object_mut().unwrap().remove("suggested");
        }),
    ] {
        let error = broken.unwrap_err();
        assert!(
            error.contains("suggested_by_user needs suggested"),
            "{error}"
        );
    }
}

#[test]
fn a_step_waits_for_the_paint_that_was_taken_and_uses_it_once_owned() {
    let (mut paints, pink) = with_pink();
    let mut project = project();
    assert_eq!(
        without(&mut project, &paints, "red", &pink).unwrap(),
        ["flag base"]
    );
    let base = step(&project, "flag", Step::Base);
    assert!(base.suggested_by_user && !base.is_chosen());
    assert_eq!(base.suggested.as_ref().unwrap().code, "pink");
    let seen = view(&project, &paints);
    assert_eq!(codes(&seen.plan.shopping_list.needed), ["pink"]);
    assert!(seen.plan.shopping_list.optional.is_empty());
    parse(&serde_json::from_str(&project.to_json()).unwrap()).unwrap();

    paints.last_mut().unwrap().owned = true;
    let shelf = Shelf::new(&paints);
    project.mark(&whole("flag"), true, &shelf).unwrap();
    let seen = view(&project, &paints);
    assert!(seen.plan.shopping_list.needed.is_empty());
    let shown = recipes(&seen.plan);
    assert!(shown.iter().any(|r| r.contains("pink")), "{shown:?}");
}

#[test]
fn taking_a_paint_to_buy_ends_an_earlier_choice() {
    let (paints, pink) = with_pink();
    let mut project = project();
    choose(&mut project, "flag", &[("dark", 1.0), ("light", 1.0)]).unwrap();
    assert!(step(&project, "flag", Step::Base).is_chosen());
    without(&mut project, &paints, "red", &pink).unwrap();
    let base = step(&project, "flag", Step::Base);
    assert!(!base.is_chosen());
    let seen = view(&project, &paints);
    assert_eq!(codes(&seen.plan.shopping_list.needed), ["pink"]);
}

#[test]
fn an_own_mix_takes_the_lost_paint_off_the_list() {
    let (paints, _) = with_pink();
    let mut project = project();
    without(&mut project, &paints, "red", &With::Mix).unwrap();
    let base = step(&project, "flag", Step::Base);
    assert!(base.is_chosen() && base.suggested.is_none());
    let list = view(&project, &paints).plan.shopping_list;
    assert!(list.needed.is_empty() && list.optional.is_empty());
    let none = without(&mut project, &paints, "red", &With::Mix);
    assert!(none.unwrap_err().starts_with("no open step needs"));
}

#[test]
fn a_recipe_of_the_user_drops_a_paint_that_cannot_be_got() {
    for (unavailable, left) in [(false, true), (true, false)] {
        let mut paints = shelf();
        paints
            .iter_mut()
            .find(|p| p.code == "red")
            .unwrap()
            .unavailable = unavailable;
        let mut project = project();
        choose_on(&mut project, &paints, "flag", &[("middle", 1.0)]).unwrap();
        let base = step(&project, "flag", Step::Base);
        assert_eq!(base.suggested.is_some(), left);
    }
}

#[test]
fn a_part_of_a_mix_is_replaced_and_done_steps_stay() {
    let paints = shelf();
    let mut project = project();
    mark(&mut project, &one("cloak", Step::Base), true);
    let done = step(&project, "cloak", Step::Base).clone();
    let steps = project.needing(&paints[1]);
    assert!(steps.iter().all(|(at, _)| at.to_string() != "cloak base"));
    // The mix of the flag is only until the red is bought.
    assert!(steps.iter().all(|(at, _)| at.to_string() != "flag base"));
    let shadow = step(&project, "cloak", Step::Shadow).aim.as_ref().unwrap();
    let needing = project.needing(&paints[0]);
    assert_eq!(needing.len(), 1);
    assert_eq!(needing[0].0, at("cloak", Step::Shadow));
    assert_eq!(needing[0].1.colour, shadow.lab());
    let changed = without(&mut project, &paints, "dark", &With::Mix).unwrap();
    assert_eq!(changed, ["cloak shadow"]);
    let shadow = step(&project, "cloak", Step::Shadow);
    let used = &shadow.recipe.as_ref().unwrap().ingredients;
    assert!(used.iter().all(|i| i.paint.code != "dark"));
    assert_eq!(step(&project, "cloak", Step::Base), &done);
}

#[test]
fn a_metallic_is_replaced_also_in_what_the_area_is_planned_from() {
    let mut paints = shelf();
    let gold = ResolvedPaint {
        product_type: ProductType::Metallic,
        mixable: false,
        ..paint("gold", [75.0, 5.0, 40.0], false)
    };
    paints.push(gold.clone());
    let mut project = project();
    let mix = without(&mut project.clone(), &paints, "silver", &With::Mix);
    assert!(mix.unwrap_err().contains("cannot be mixed"));
    let with = With::Paint(Box::new(gold));
    without(&mut project, &paints, "silver", &with).unwrap();
    let blade = &project.areas[project.area("blade").unwrap()];
    assert_eq!(blade.steps[0].paint.as_ref().unwrap().code, "gold");
    assert_eq!(blade.steps[0].advice, Advice::Buy);
    let input = blade.input.paint.as_ref().unwrap();
    assert_eq!(input.code.as_deref(), Some("gold"));
    assert!(codes(&view(&project, &paints).plan.shopping_list.needed).contains(&"gold"));
}
