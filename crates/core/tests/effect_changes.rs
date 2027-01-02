//! Effects that are added, changed and removed in a project.

mod common;

use common::{
    METALLICS, PAINTER,
    knight::{ARMOUR, CLOAK, Knight, area},
    lab, outline, painter, painter_with_gloss, painter_without_metallics, paints_with,
};
use paint_core::{
    advice::Advice,
    catalogue::ProductType,
    colour::{Lab, delta_e},
    edit::{Did, compare},
    effects::{BRIGHT_ENOUGH, Effect, HowMuch, NEAR_USUAL, glaze_over, is_bare_metal},
    mixer::KubelkaMunk,
    plan::{Pictures, Source, Step},
    project::{Owner, Project, ProjectEffect, ProjectPicture, Shelf, StepAt, StepRef},
    projects::Stored,
    replan::{ChangeKind, Replanned},
    shows::Lies,
};
use serde_json::{Value, json};

fn knight() -> Knight {
    let mut knight = Knight::new();
    knight.paints = painter();
    knight
}

fn save(knight: &Knight, stored: &Stored, new: Replanned) -> Stored {
    let saved = knight
        .store
        .save_change(stored, new.project, &new.pictures)
        .unwrap();
    assert_eq!(
        knight.store.find(&saved.project.name).unwrap().project,
        saved.project
    );
    saved
}

fn with(knight: &Knight, stored: &Stored, change: Value) -> Stored {
    save(knight, stored, knight.replan(stored, change))
}

fn effect(project: &Project, effect: Effect) -> &ProjectEffect {
    &project.effects[project.effect(effect).unwrap()]
}

fn size(_: &ProjectPicture) -> Option<(u32, u32)> {
    Some((100, 100))
}

fn lies(knight: &Knight, stored: &Stored, of: Effect) -> Lies {
    let project = &stored.project;
    let plan = project
        .view(&KubelkaMunk, &Shelf::new(&knight.paints), &[])
        .plan;
    project.lies(&plan, effect(project, of), size)
}

fn mud_on(area: &str) -> Value {
    json!({ "effects": [{ "effect": "mud", "on": [{ "areas": [area] }] }] })
}

fn at(of: Effect, step: Step) -> StepAt {
    StepAt {
        of: Owner::Effect(of),
        step,
    }
}

#[test]
fn an_effect_is_added_on_an_area_and_kept() {
    let knight = knight();
    let stored = knight.save();
    let before = stored.project.areas.clone();
    let new = knight.replan(&stored, mud_on("Armour"));
    let kinds: Vec<_> = new.changes.iter().map(|c| (c.at.clone(), c.kind)).collect();
    assert_eq!(kinds, [(at(Effect::Mud, Step::Main), ChangeKind::Added)]);
    let stored = save(&knight, &stored, new);
    assert_eq!(stored.project.areas, before);
    let mud = effect(&stored.project, Effect::Mud);
    assert_eq!(mud.how_much, HowMuch::Some);
    assert_eq!(mud.places.len(), 1);
    assert_eq!(mud.places[0].picture, "front");
    assert_eq!(lies(&knight, &stored, Effect::Mud).on, ["armour"]);
}

#[test]
fn effects_stay_in_painting_order_and_more_places_are_added() {
    let knight = knight();
    let stored = knight.save();
    let stored = with(
        &knight,
        &stored,
        json!({ "effects": [
        { "effect": "blood", "on": [{ "areas": ["pack"] }] },
        { "effect": "chips", "how_much": "lot", "on": [{ "picture": "front", "shapes": [outline(ARMOUR)] }] },
    ] }),
    );
    let order: Vec<_> = stored.project.effects.iter().map(|e| e.effect).collect();
    assert_eq!(order, [Effect::Chips, Effect::Blood]);
    let stored = with(
        &knight,
        &stored,
        json!({ "effects": [
        { "effect": "blood", "how_much": "little", "on": [
            { "picture": "front", "strokes": [{ "points": [[0.1, 0.1], [0.3, 0.6]], "radius": 0.1 }] }
        ] },
    ] }),
    );
    let blood = effect(&stored.project, Effect::Blood);
    assert_eq!(blood.how_much, HowMuch::Little);
    let labels: Vec<_> = blood.places.iter().map(|p| p.picture.as_str()).collect();
    assert_eq!(labels, ["front", "back"]);
    assert_eq!(lies(&knight, &stored, Effect::Blood).on, ["cloak", "pack"]);
    assert_eq!(
        effect(&stored.project, Effect::Chips).how_much,
        HowMuch::Lot
    );
}

#[test]
fn places_are_taken_away_and_replaced() {
    let knight = knight();
    let stored = knight.save();
    let stored = with(
        &knight,
        &stored,
        json!({ "effects": [
        { "effect": "mud", "on": [{ "areas": ["cloak", "armour", "pack"] }], "not_on": [{ "areas": ["cloak"] }] }
    ] }),
    );
    assert_eq!(lies(&knight, &stored, Effect::Mud).on, ["armour", "pack"]);
    let stored = with(
        &knight,
        &stored,
        json!({ "effects": [
        { "effect": "mud", "only_on": [{ "areas": ["belt"] }] }
    ] }),
    );
    // The other picture is not named, so it stays.
    assert_eq!(lies(&knight, &stored, Effect::Mud).on, ["belt", "pack"]);
    let error = knight
        .try_replan(
            &stored,
            json!({ "effects": [
            { "effect": "mud", "not_on": [{ "areas": ["belt", "pack"] }] }
        ] }),
        )
        .unwrap_err();
    assert!(error.contains("remove_effects"), "{error}");
}

#[test]
fn strokes_stay_when_the_area_below_changes_or_goes() {
    let knight = knight();
    let stored = with(&knight, &knight.save(), mud_on("armour"));
    let places = effect(&stored.project, Effect::Mud).places.clone();
    let moved = with(
        &knight,
        &stored,
        json!({ "areas": [
        { "name": "armour", "outlines": [outline([0.6, 0.1, 0.9, 0.5])] }
    ] }),
    );
    assert_eq!(effect(&moved.project, Effect::Mud).places, places);
    let gone = with(&knight, &moved, json!({ "remove_areas": ["armour"] }));
    assert_eq!(effect(&gone.project, Effect::Mud).places, places);
    assert!(lies(&knight, &gone, Effect::Mud).on.is_empty());
}

#[test]
fn areas_are_named_as_before_they_are_renamed() {
    let knight = knight();
    let stored = with(
        &knight,
        &knight.save(),
        json!({
            "rename_areas": [{ "name": "armour", "new_name": "plates" }],
            "effects": [{ "effect": "mud", "on": [{ "areas": ["armour"] }] }],
        }),
    );
    assert_eq!(lies(&knight, &stored, Effect::Mud).on, ["plates"]);
}

#[test]
fn a_material_decides_where_it_shows_but_keeps_recipes_and_strokes() {
    let knight = knight();
    let stored = knight.save();
    let steps = area(&stored.project, "cloak").steps.clone();
    let stored = with(
        &knight,
        &stored,
        json!({
            "areas": [{ "name": "cloak", "material": "cloth" }, { "name": "armour", "material": "metal" }],
            "effects": [{ "effect": "rust", "on": [{ "areas": ["cloak", "armour"] }] }],
        }),
    );
    assert_eq!(area(&stored.project, "cloak").steps, steps);
    let now = lies(&knight, &stored, Effect::Rust);
    assert_eq!(now.on, ["armour"]);
    let [(name, reason)] = now.skipped.as_slice() else {
        panic!("{now:?}")
    };
    assert_eq!(
        reason.sentence(Effect::Rust, name),
        "cloak: rust does not suit cloth"
    );
    let before = effect(&stored.project, Effect::Rust).clone();
    let later = with(
        &knight,
        &stored,
        json!({ "areas": [
        { "name": "cloak", "material": null }, { "name": "armour", "material": "wood" }
    ] }),
    );
    assert_eq!(*effect(&later.project, Effect::Rust), before);
    assert_eq!(lies(&knight, &later, Effect::Rust).on, ["cloak"]);
}

#[test]
fn errors_name_the_effect_and_what_can_be_done() {
    let knight = knight();
    let stored = with(
        &knight,
        &knight.save(),
        json!({ "areas": [
        { "name": "cloak", "material": "cloth" }, { "name": "belt", "material": "leather" }
    ] }),
    );
    let on = |areas: Value| json!([{ "areas": areas }]);
    let cases = [
        (
            json!({ "effect": "mud" }),
            vec!["mud is new", "areas, shapes or strokes"],
        ),
        (
            json!({ "effect": "rust", "on": on(json!(["cloak", "belt"])) }),
            vec![
                "cloak: rust does not suit cloth",
                "belt: rust does not suit leather",
                "Nothing was changed",
            ],
        ),
        (
            json!({ "effect": "mud", "on": [{ "picture": "front", "shapes": [outline([0.92, 0.92, 0.99, 0.99])] }] }),
            vec!["mud", "outside of every area", "cloak, armour, belt"],
        ),
        (
            json!({ "effect": "mud", "on": on(json!(["boots"])) }),
            vec!["boots", "cloak"],
        ),
        (
            json!({ "effect": "mud", "on": [{ "shapes": [outline(ARMOUR)] }] }),
            vec!["mud", "front, back"],
        ),
        (
            json!({ "effect": "mud", "on": [{}] }),
            vec!["mud", "areas", "shapes", "strokes"],
        ),
        (
            json!({ "effect": "mud", "on": on(json!(["armour"])), "colours": { "dark": "#332211" } }),
            vec!["mud has no step dark", "main"],
        ),
        (
            json!({ "effect": "mud", "on": on(json!(["armour"])), "only_on": on(json!(["belt"])) }),
            vec!["only_on"],
        ),
        (
            json!({ "effect": "mud", "on": [{ "picture": "back", "areas": ["armour"] }] }),
            vec!["armour", "front", "back"],
        ),
    ];
    for (change, parts) in cases {
        let error = knight
            .try_replan(&stored, json!({ "effects": [change] }))
            .unwrap_err();
        for part in parts {
            assert!(error.contains(part), "{part}: {error}");
        }
    }
    let simple = knight.save_simple("Simple");
    let error = knight.try_replan(&simple, mud_on("cloak")).unwrap_err();
    assert!(error.contains("outline at least one area"), "{error}");
    let error = knight
        .try_replan(&stored, json!({ "remove_effects": ["mud"] }))
        .unwrap_err();
    assert!(error.contains("no effect mud"), "{error}");
}

#[test]
fn all_effects_get_near_recipes_from_what_is_owned() {
    let knight = knight();
    let stored = with(
        &knight,
        &knight.save(),
        json!({
            "areas": [{ "name": "armour", "material": "metal" }],
            "effects": Effect::ALL.map(|e| json!({ "effect": e, "on": [{ "areas": ["armour"] }] })),
        }),
    );
    assert_eq!(stored.project.effects.len(), 5);
    for own in &stored.project.effects {
        let steps: Vec<_> = own.steps.iter().map(|s| s.step).collect();
        assert_eq!(steps, own.effect.steps(), "{:?}", own.effect);
        for step in &own.steps {
            assert_eq!(step.source, Source::Usual);
            if step.step == Step::Metal {
                assert_eq!(step.paint.as_ref().unwrap().code, "72.052");
                assert_eq!(step.advice, Advice::UseOwned);
                continue;
            }
            let recipe = step.recipe.as_ref().unwrap();
            let [usual, aim] =
                [&step.original_colour, &step.aim].map(|c| c.as_ref().unwrap().lab());
            assert!(delta_e(usual, aim) <= NEAR_USUAL, "{:?}", own.effect);
            assert!(delta_e(aim, recipe.predicted.lab()) < 0.01);
            assert!(recipe.ingredients.len() <= 2, "{:?}", own.effect);
            assert!(step.suggested.is_none());
        }
    }
    let shelf = Shelf::new(&knight.paints);
    let view = stored.project.view(&KubelkaMunk, &shelf, &[]);
    assert!(
        view.plan
            .effects
            .iter()
            .flat_map(|e| &e.steps)
            .all(|s| !s.less_vivid)
    );
    let code = |of: Effect| {
        let first = &effect(&stored.project, of).steps[0];
        first.recipe.as_ref().unwrap().ingredients[0]
            .paint
            .code
            .clone()
    };
    assert_eq!(code(Effect::Mud), "72.043");
    assert_eq!(code(Effect::Blood), "72.011");
    assert_eq!(code(Effect::Chips), "72.045");
}

#[test]
fn without_a_near_paint_the_rules_of_areas_hold() {
    let mut knight = Knight::new();
    knight.paints = paints_with(&["72.001", "72.051"]);
    let stored = with(
        &knight,
        &knight.save(),
        json!({ "effects": [
        { "effect": "blood", "on": [{ "areas": ["armour"] }] }
    ] }),
    );
    let step = &effect(&stored.project, Effect::Blood).steps[0];
    assert_eq!(step.source, Source::Usual);
    assert_eq!(step.advice, Advice::Buy);
    let usual = Effect::Blood.usual_colour(Step::Main).unwrap();
    assert!(delta_e(step.aim.as_ref().unwrap().lab(), usual) < 0.01);
    let list = knight.store.shopping(&[], &knight.paints).unwrap();
    let wanted = list.needed.iter().flat_map(|w| &w.needed_for);
    assert!(
        wanted
            .clone()
            .any(|(_, at)| *at == self::at(Effect::Blood, Step::Main))
    );
}

#[test]
fn bare_metal_needs_metal_below_and_a_metallic_on_the_shelf() {
    let chips = json!({ "effects": [{ "effect": "chips", "on": [{ "areas": ["armour"] }] }] });
    let steps = |knight: &Knight, stored: &Stored| {
        let own = effect(&stored.project, Effect::Chips).steps.iter();
        let _ = knight;
        own.map(|s| s.step).collect::<Vec<_>>()
    };
    let knight = knight();
    let stored = with(&knight, &knight.save(), chips.clone());
    assert_eq!(steps(&knight, &stored), [Step::Dark]);
    let made = |material: &str| json!({ "areas": [{ "name": "armour", "material": material }] });
    let metal = with(&knight, &stored, made("metal"));
    assert_eq!(steps(&knight, &metal), [Step::Dark, Step::Metal]);
    let wood = with(&knight, &metal, made("wood"));
    assert_eq!(steps(&knight, &wood), [Step::Dark]);

    let mut without = Knight::new();
    without.paints = painter_without_metallics();
    let stored = with(&without, &without.save(), made("metal"));
    let stored = with(&without, &stored, chips.clone());
    assert_eq!(steps(&without, &stored), [Step::Dark]);

    // Gold alone is no bare metal.
    let mut gold = Knight::new();
    gold.paints = painter_without_metallics();
    let codes: Vec<_> = gold
        .paints
        .iter()
        .filter(|p| p.owned)
        .map(|p| p.code.clone())
        .collect();
    let mut codes: Vec<_> = codes.iter().map(String::as_str).collect();
    codes.push(METALLICS[1]);
    gold.paints = paints_with(&codes);
    let stored = with(&gold, &gold.save(), made("metal"));
    assert_eq!(steps(&gold, &with(&gold, &stored, chips)), [Step::Dark]);
}

#[test]
fn colours_and_paints_can_be_chosen_and_taken_back() {
    let knight = knight();
    let stored = with(&knight, &knight.save(), mud_on("armour"));
    let usual = effect(&stored.project, Effect::Mud).steps.clone();
    let of = |field: &str, value: Value| json!({ "effects": [{ "effect": "mud", field: { "main": value } }] });
    let green = with(&knight, &stored, of("colours", json!("#4A5A30")));
    let step = &effect(&green.project, Effect::Mud).steps[0];
    assert_eq!(step.source, Source::Given);
    assert!(
        delta_e(
            step.original_colour.as_ref().unwrap().lab(),
            lab([0x4A, 0x5A, 0x30])
        ) < 0.1
    );
    assert_eq!(
        effect(&green.project, Effect::Mud).places,
        effect(&stored.project, Effect::Mud).places
    );
    let back = with(&knight, &green, of("colours", Value::Null));
    assert_eq!(effect(&back.project, Effect::Mud).steps, usual);

    let wash = with(&knight, &back, of("paints", json!({ "code": "73.200" })));
    let step = &effect(&wash.project, Effect::Mud).steps[0];
    assert_eq!(step.paint.as_ref().unwrap().code, "73.200");
    assert!(step.recipe.is_none());
    let back = with(&knight, &wash, of("paints", Value::Null));
    assert_eq!(effect(&back.project, Effect::Mud).steps, usual);

    let error = knight.try_replan(&stored, json!({ "effects": [
        { "effect": "mud", "colours": { "main": "#4A5A30" }, "paints": { "main": { "code": "73.200" } } }
    ] })).unwrap_err();
    assert!(error.contains("both a colour and a paint"), "{error}");
}

#[test]
fn a_colour_can_be_a_place_in_a_picture() {
    let knight = knight();
    let stored = knight.save();
    let new = knight.replan(
        &stored,
        json!({ "effects": [{
        "effect": "mud", "on": [{ "areas": ["armour"] }],
        "colours": { "main": { "picture": "back", "at": [0.1, 0.9] } },
    }] }),
    );
    let step = &effect(&new.project, Effect::Mud).steps[0];
    let blue = step.original_colour.as_ref().unwrap().lab();
    assert!(blue.b < -15.0, "{blue:?}");
    assert_eq!(new.points.len(), 1);
}

#[test]
fn a_glaze_keeps_the_colour_from_its_first_stroke() {
    let knight = knight();
    let colours = |hex: &str| json!({ "base": hex });
    let stored = with(
        &knight,
        &knight.save(),
        json!({ "areas": [
        { "name": "cloak", "colours": colours("#D8C040") },
        { "name": "armour", "colours": colours("#E0E0E0") },
    ] }),
    );
    let stroke = |from: [f64; 2], to: [f64; 2]| {
        json!([{ "picture": "front", "strokes": [
        { "points": [from, to], "radius": 0.1 }
    ] }])
    };
    let stored = with(
        &knight,
        &stored,
        json!({ "effects": [
        { "effect": "glaze", "on": stroke([0.2, 0.3], [0.2, 0.7]) }
    ] }),
    );
    let usual = |stored: &Stored| {
        let step = &effect(&stored.project, Effect::Glaze).steps[0];
        step.original_colour.as_ref().unwrap().lab()
    };
    let shelf = Shelf::new(&knight.paints);
    let plan = stored.project.view(&KubelkaMunk, &shelf, &[]).plan;
    let cloak = plan.areas.iter().find(|a| a.name == "cloak").unwrap();
    let base: Lab = cloak.base_colour().unwrap();
    assert!(base.l >= BRIGHT_ENOUGH);
    assert!(delta_e(usual(&stored), glaze_over(base)) < 0.1);
    let steps = effect(&stored.project, Effect::Glaze).steps.clone();
    let more = with(
        &knight,
        &stored,
        json!({ "effects": [
        { "effect": "glaze", "on": stroke([0.75, 0.1], [0.75, 0.8]) }
    ] }),
    );
    assert_eq!(effect(&more.project, Effect::Glaze).steps, steps);
    assert_eq!(lies(&knight, &more, Effect::Glaze).on, ["cloak", "armour"]);
}

#[test]
fn a_dark_area_gets_no_glaze() {
    let knight = knight();
    let stored = with(
        &knight,
        &knight.save(),
        json!({ "areas": [
        { "name": "cloak", "colours": { "base": "#202428" }, "steps": ["base"] }
    ] }),
    );
    let error = knight
        .try_replan(
            &stored,
            json!({ "effects": [
        { "effect": "glaze", "on": [{ "areas": ["cloak"] }] }
    ] }),
        )
        .unwrap_err();
    assert!(error.contains("cloak: too dark for a glaze"), "{error}");
}

#[test]
fn done_steps_stay_and_are_lost_only_with_consent() {
    let knight = knight();
    let stored = with(&knight, &knight.save(), mud_on("armour"));
    let mut project = stored.project.clone();
    let shelf = Shelf::new(&knight.paints);
    let step = StepRef {
        of: Owner::Effect(Effect::Mud),
        step: None,
    };
    project.mark(&step, true, &shelf).unwrap();
    let stored = knight
        .store
        .save_change(&stored, project, &Pictures::default())
        .unwrap();
    let new = knight.replan(
        &stored,
        json!({ "effects": [
        { "effect": "mud", "colours": { "main": "#4A5A30" } }
    ] }),
    );
    assert_eq!(new.changes[0].kind, ChangeKind::Kept);
    assert_eq!(
        effect(&new.project, Effect::Mud),
        effect(&stored.project, Effect::Mud)
    );
    let remove = json!({ "remove_effects": ["mud"] });
    let error = knight.try_replan(&stored, remove).unwrap_err();
    assert!(error.contains("mud main"), "{error}");
    let new = knight.replan(
        &stored,
        json!({ "remove_effects": ["mud"], "lose_done": true }),
    );
    assert!(new.project.effects.is_empty());
    assert_eq!(new.changes[0].kind, ChangeKind::Removed);
}

#[test]
fn a_new_paint_changes_effects_only_when_asked() {
    let mut knight = Knight::new();
    knight.paints = paints_with(&["72.001", "72.051", "72.008"]);
    let stored = with(&knight, &knight.save(), mud_on("armour"));
    knight.paints = painter();
    let other = with(
        &knight,
        &stored,
        json!({ "effects": [{ "effect": "mud", "how_much": "lot" }] }),
    );
    assert_eq!(
        effect(&other.project, Effect::Mud).steps,
        effect(&stored.project, Effect::Mud).steps
    );
    let use_shelf = json!({ "use_shelf": true });
    let new = knight.replan(&other, use_shelf);
    let step = &effect(&new.project, Effect::Mud).steps[0];
    let codes: Vec<_> = step
        .recipe
        .as_ref()
        .unwrap()
        .ingredients
        .iter()
        .map(|i| i.paint.code.as_str())
        .collect();
    assert_eq!(codes, ["72.043"]);
    let kept = with(&knight, &other, json!({ "use_shelf": true, "keep": true }));
    let step = &effect(&kept.project, Effect::Mud).steps[0];
    assert!(step.declined.is_some());
}

#[test]
fn it_says_when_it_hardly_differs() {
    let knight = knight();
    let stored = with(
        &knight,
        &knight.save(),
        json!({ "areas": [
        { "name": "cloak", "paint": { "code": "72.043" } }
    ] }),
    );
    let on_cloak = with(&knight, &stored, mud_on("cloak"));
    assert!(lies(&knight, &on_cloak, Effect::Mud).hardly_differs);
    let both = with(&knight, &on_cloak, mud_on("armour"));
    assert!(!lies(&knight, &both, Effect::Mud).hardly_differs);
}

#[test]
fn what_changed_can_be_told_and_taken_back() {
    let knight = knight();
    let stored = knight.save();
    let shelf = Shelf::new(&knight.paints);
    let did = |a: &Stored, b: &Stored| {
        let all = compare(&a.project, &b.project, &shelf).into_iter();
        all.map(|d| match d {
            Did::EffectAdded(e) => format!("added {}", e.name()),
            Did::EffectRemoved(e) => format!("removed {}", e.name()),
            Did::EffectChanged(e) => format!("changed {}", e.name()),
            Did::Recipe { at, .. } => format!("recipe {at}"),
            other => format!("{other:?}"),
        })
        .collect::<Vec<_>>()
    };
    let mud = with(&knight, &stored, mud_on("armour"));
    assert_eq!(did(&stored, &mud), ["added mud"]);
    let lot = with(
        &knight,
        &mud,
        json!({ "effects": [
        { "effect": "mud", "how_much": "lot", "colours": { "main": "#4A5A30" } }
    ] }),
    );
    assert_eq!(did(&mud, &lot), ["changed mud", "recipe mud main"]);
    let undone = knight.store.undo("Knight", &lot.revision).unwrap();
    assert_eq!(undone.after.project.effects, mud.project.effects);
    let gone = with(&knight, &undone.after, json!({ "remove_effects": ["mud"] }));
    assert_eq!(did(&undone.after, &gone), ["removed mud"]);
}

#[test]
fn each_step_says_how_in_few_words() {
    for effect in Effect::ALL {
        for step in effect.steps() {
            for has_gloss in [false, true] {
                let how = effect.how(*step, has_gloss);
                assert!(how.split_whitespace().count() <= 12, "{how}");
            }
        }
    }
    let how = |paints| {
        let mut knight = Knight::new();
        knight.paints = paints;
        let blood = json!({ "effects": [{ "effect": "blood", "on": [{ "areas": ["armour"] }] }] });
        let stored = with(&knight, &knight.save(), blood);
        let view = stored
            .project
            .view(&KubelkaMunk, &Shelf::new(&knight.paints), &[]);
        view.plan.effects[0].how(Step::Main)
    };
    assert!(how(painter()).contains("dry matt"));
    assert!(how(painter_with_gloss()).contains("cover with gloss varnish"));
}

#[test]
fn layers_know_where_they_show() {
    let knight = knight();
    let stored = with(
        &knight,
        &knight.save(),
        json!({
            "areas": [{ "name": "armour", "material": "metal" }, { "name": "cloak", "material": "cloth" }],
            "effects": [
                { "effect": "chips", "on": [{ "areas": ["armour", "cloak"] }] },
                { "effect": "mud", "on": [{ "areas": ["pack"] }] },
            ],
        }),
    );
    use paint_core::weathering::Shows;
    let shelf = Shelf::new(&knight.paints);
    let plan = stored.project.view(&KubelkaMunk, &shelf, &[]).plan;
    let front = stored.project.layers(&plan, "front");
    assert_eq!(front.len(), 1);
    assert_eq!(front[0].shows, [Shows::No, Shows::OnMetal, Shows::Yes]);
    assert!(front[0].second.is_some());
    let back = stored.project.layers(&plan, "back");
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].effect, Effect::Mud);
    let everywhere = |effect| stored.project.layer_everywhere(&plan, "front", effect);
    assert!(everywhere(Effect::Blood).is_some_and(|l| l.strokes.is_none()));
    assert!(everywhere(Effect::Rust).is_some());
    let _ = CLOAK;
}

#[test]
fn only_metallics_without_a_colour_of_their_own_are_bare_metal() {
    let of_colour = ["copper", "tin", "gold", "bronze", "brass"];
    let bare = ["silver", "aluminium", "chrome"];
    let paints = painter();
    let metallics = paints
        .iter()
        .filter(|p| p.product_type == ProductType::Metallic);
    for paint in metallics {
        let Some(colour) = paint.lab() else { continue };
        let name = paint.name.to_lowercase();
        let has = |words: &[&str]| {
            let mut parts = name.split(|c: char| !c.is_alphabetic());
            parts.any(|part| words.contains(&part))
        };
        let counts = is_bare_metal(colour);
        if has(&of_colour) {
            assert!(!counts, "{}", paint.label());
        } else if has(&bare) {
            // It is brown.
            assert_eq!(counts, paint.code != "WP3185", "{}", paint.label());
        }
    }
}

#[test]
fn the_silver_of_the_user_is_their_bare_metal() {
    let on_armour = json!({
        "areas": [{ "name": "armour", "material": "metal" }],
        "effects": [{ "effect": "chips", "on": [{ "areas": ["armour"] }] }],
    });
    let with_codes = |metallics: &[&str]| {
        let mut knight = Knight::new();
        let mut codes: Vec<_> = PAINTER.to_vec();
        codes.retain(|code| !METALLICS.contains(code));
        codes.extend(metallics);
        knight.paints = paints_with(&codes);
        knight
    };
    let metal = |knight: &Knight| {
        let stored = with(knight, &knight.save(), on_armour.clone());
        let steps = effect(&stored.project, Effect::Chips).steps.clone();
        let metal = steps.into_iter().find(|s| s.step == Step::Metal);
        metal.map(|s| serde_json::to_string(&s).unwrap())
    };
    let all = metal(&with_codes(&METALLICS)).expect("a step for bare metal");
    assert!(all.contains("72.052"), "{all}");
    assert_eq!(metal(&with_codes(&METALLICS[1..])), None);
}
