mod common;

use std::fs;

use common::{
    knight::{ARMOUR, BELT, CLOAK, Knight, PACK, area, files_in, on, step},
    outline,
};
use paint_core::{
    catalogue::ResolvedPaint,
    colour::delta_e,
    mixer::KubelkaMunk,
    plan::{Pictures, PlanStep, RecipeFrom, Size, Step},
    project::{Project, ProjectArea, Shelf, StepRef},
    projects::Stored,
    replacements::{With, replace_in},
    replan::{ChangeKind, Replanned},
    strokes::{LeaveOut, Stroke},
};
use serde_json::{Value, json};

/// Steps, recipes and size: what must not change in an area that is not named.
fn kept(area: &ProjectArea) -> impl PartialEq + std::fmt::Debug {
    (
        area.input.clone(),
        area.steps.clone(),
        area.size,
        area.note.clone(),
    )
}

fn others_are_kept(stored: &Stored, new: &Project, changed: &[&str]) {
    for old in &stored.project.areas {
        if !changed.contains(&old.name()) {
            assert_eq!(kept(old), kept(area(new, old.name())), "{}", old.name());
        }
    }
}

fn save(knight: &Knight, stored: &Stored, new: Replanned) -> Stored {
    let saved = knight
        .store
        .save_change(stored, new.project, &new.pictures)
        .unwrap();
    let again = knight.store.find(&saved.project.name).unwrap();
    assert_eq!(again.project, saved.project);
    saved
}

fn mark(knight: &Knight, stored: &Stored, name: &str, step: Option<Step>) -> Stored {
    let mut project = stored.project.clone();
    let wanted = StepRef::area(name, step);
    project
        .mark(&wanted, true, &Shelf::new(&knight.paints))
        .unwrap();
    knight
        .store
        .save_change(stored, project, &Pictures::default())
        .unwrap()
}

fn names(project: &Project) -> Vec<&str> {
    project.areas.iter().map(ProjectArea::name).collect()
}

fn kinds(new: &Replanned) -> Vec<(String, ChangeKind)> {
    new.changes
        .iter()
        .map(|c| (c.at.to_string(), c.kind))
        .collect()
}

/// Writes nonsense into the copy of a picture.
fn damage(knight: &Knight, stored: &Stored, label: &str) {
    let folder = knight.projects().join(&files_in(&knight.projects())[0]);
    let file = &stored.project.find_picture(label).unwrap().file;
    fs::write(folder.join("pictures").join(file), "x").unwrap();
}

#[test]
fn only_the_named_area_is_planned_again() {
    let knight = Knight::new();
    let stored = knight.save();
    let change = json!({ "areas": [
        { "name": "Cloak", "picture": "back", "outlines": [outline(CLOAK)] }
    ] });
    let new = knight.replan(&stored, change);
    others_are_kept(&stored, &new.project, &["cloak"]);
    let [before, after] = [&stored.project, &new.project].map(|p| area(p, "cloak"));
    assert_eq!(after.input.picture.as_deref(), Some("back"));
    assert_eq!(after.name(), "cloak");
    let base = |a: &ProjectArea| a.steps[1].original_colour.as_ref().unwrap().lab();
    assert!(delta_e(base(before), base(after)) > 4.0);
    assert!((after.share - before.share).abs() < 1e-9);
    assert_eq!(after.size, before.size);
    assert!(!after.share_estimated);
    assert!(new.changes.iter().all(|c| c.at.of.is_area("cloak")));

    // The share also stays when something else changes later.
    let share = before.share;
    let saved = save(&knight, &stored, new);
    let later = knight.replan(
        &saved,
        json!({ "areas": [{ "name": "belt", "surface": "textured" }] }),
    );
    assert!((area(&later.project, "cloak").share - share).abs() < 0.02);
}

#[test]
fn a_moved_area_needs_new_outlines() {
    let knight = Knight::new();
    let stored = knight.save();
    let error = knight
        .try_replan(
            &stored,
            json!({ "areas": [{ "name": "cloak", "picture": "back" }] }),
        )
        .unwrap_err();
    assert!(
        error.contains("outlines") && error.contains("front"),
        "{error}"
    );
}

#[test]
fn fields_are_merged() {
    let knight = Knight::new();
    let mut stored = knight.save();
    let input = |stored: &Stored| area(&stored.project, "armour").input.clone();
    let change = |stored: &Stored, mut fields: Value| {
        fields["name"] = json!("armour");
        let new = knight.replan(stored, json!({ "areas": [fields] }));
        save(&knight, stored, new)
    };
    stored = change(
        &stored,
        json!({ "surface": "flat", "colours": { "base": "#808080", "highlight": "#c0c0c0" } }),
    );
    assert_eq!(input(&stored).outlines.len(), 1);
    stored = change(
        &stored,
        json!({ "colours": { "highlight": null, "shadow": "#202020" } }),
    );
    let colours = input(&stored).colours;
    assert_eq!(colours.base, Some(json!("#808080")));
    assert_eq!(
        (colours.shadow, colours.highlight),
        (Some(json!("#202020")), None)
    );

    stored = change(&stored, json!({ "paint": { "code": "72.096" } }));
    assert!(input(&stored).colours.base.is_none() && input(&stored).paint.is_some());
    stored = change(&stored, json!({ "colours": { "highlight": null } }));
    assert!(input(&stored).paint.is_some());
    stored = change(&stored, json!({ "colours": { "base": "#808080" } }));
    assert!(input(&stored).paint.is_none());
    stored = change(&stored, json!({ "colours": null, "surface": null }));
    let last = input(&stored);
    assert!(last.surface.is_none() && last.colours.base.is_none());
}

#[test]
fn a_wrong_change_says_what_is_wrong() {
    let knight = Knight::new();
    let stored = knight.save();
    let table = [
        (json!({}), "nothing to change"),
        (
            json!({ "pictures": [{ "label": "x", "file": knight.file("back.png") }] }),
            "project_update",
        ),
        (json!({ "areas": [{ "surface": "flat" }] }), "no name"),
        (json!({ "areas": [{ "name": "belt", "size": 1 }] }), "size"),
        (
            json!({ "areas": [{ "name": "belt", "colour": null }] }),
            "colour",
        ),
        (
            json!({ "areas": [{ "name": "belt", "surface": "wet" }] }),
            "belt",
        ),
        (
            json!({ "areas": [{ "name": "belt" }, { "name": "Belt" }] }),
            "twice",
        ),
        (
            json!({ "areas": [{ "name": "belt" }], "remove_areas": ["belt"] }),
            "both",
        ),
        (
            json!({ "areas": [{ "name": "belt", "outlines": null }] }),
            "belt: it needs outlines",
        ),
        (
            json!({ "areas": [{ "name": "belt", "share": 2 }] }),
            "share",
        ),
        (
            json!({ "areas": [{ "name": "boots", "outlines": [outline(BELT)] }] }),
            "front, back",
        ),
        (
            json!({ "remove_areas": ["boots"] }),
            "cloak, armour, belt, pack",
        ),
        (
            json!({ "order": ["cloak", "belt"] }),
            "cloak, armour, belt, pack",
        ),
        (
            json!({ "order": ["cloak", "belt", "belt", "pack"] }),
            "each area once",
        ),
    ];
    for (change, expected) in table {
        let error = knight
            .try_replan(&stored, change.clone())
            .expect_err(expected);
        assert!(error.contains(expected), "{change}: {error}");
    }
    assert_eq!(
        knight.store.find("Knight").unwrap().revision,
        stored.revision
    );
}

#[test]
fn areas_are_added_removed_and_ordered() {
    let knight = Knight::new();
    let stored = knight.save();
    let change = json!({
        "areas": [{ "name": "gem", "colours": { "base": "#208040" }, "share": 0.02 }],
        "remove_areas": ["Armour"],
        "order": ["gem", "pack", "belt", "cloak"],
    });
    let new = knight.replan(&stored, change);
    assert_eq!(names(&new.project), ["gem", "pack", "belt", "cloak"]);
    others_are_kept(&stored, &new.project, &["armour"]);
    assert_eq!(area(&new.project, "gem").size, Size::Small);
    let kinds = kinds(&new);
    assert_eq!(kinds[0], ("gem base".into(), ChangeKind::Added));
    assert!(
        kinds[1..]
            .iter()
            .all(|(at, k)| at.starts_with("armour") && *k == ChangeKind::Removed)
    );
    save(&knight, &stored, new);

    let order = knight.replan(
        &stored,
        json!({ "order": ["pack", "belt", "armour", "cloak"] }),
    );
    assert!(order.changes.is_empty());
    others_are_kept(&stored, &order.project, &[]);
}

#[test]
fn a_new_picture_can_come_with_the_change() {
    let knight = Knight::new();
    let stored = knight.save();
    let side = common::picture(
        knight.dir.path(),
        "side.png",
        (100, 100),
        &[(PACK, common::knight::shaded(60.0, 20.0, 30.0))],
    );
    let new = knight.replan(
        &stored,
        json!({ "areas": [on("side", "pack", PACK)], "pictures": [{ "label": "side", "file": side }] }),
    );
    others_are_kept(&stored, &new.project, &["pack"]);
    // The back is no longer used, but stays.
    let states: Vec<_> = new
        .opened
        .iter()
        .map(|(l, p)| (l.as_str(), p.as_ref().unwrap().is_some()))
        .collect();
    assert_eq!(states, [("front", true), ("back", false), ("side", true)]);
    let saved = save(&knight, &stored, new);
    assert!(saved.open_pictures().iter().all(|(_, p)| p.is_ok()));

    // A second label for a known file means the known picture.
    let again = json!({
        "areas": [on("rear", "strap", PACK)],
        "pictures": [{ "label": "rear", "file": knight.file("back.png") }],
    });
    let new = knight.replan(&saved, again);
    assert_eq!(
        area(&new.project, "strap").input.picture.as_deref(),
        Some("back")
    );
    assert_eq!(new.project.pictures.len(), 3);
    assert_eq!(new.pictures.same[0].kept_as, "back");
}

#[test]
fn a_damaged_picture_stops_only_changes_that_measure_in_it() {
    let knight = Knight::new();
    let stored = knight.save();
    damage(&knight, &stored, "front");
    let texture = |name: &str| json!({ "areas": [{ "name": name, "surface": "textured" }] });
    let new = knight.replan(&stored, texture("pack"));
    others_are_kept(&stored, &new.project, &["pack"]);
    assert!(new.opened[0].1.is_err());
    let share = |project: &Project| area(project, "cloak").share;
    assert!((share(&new.project) - share(&stored.project)).abs() < 1e-9);

    let error = knight.try_replan(&stored, texture("cloak")).unwrap_err();
    assert!(
        error.contains("damaged") && error.contains("Nothing was changed"),
        "{error}"
    );
    let moved = json!({ "areas": [on("back", "cloak", CLOAK)] });
    assert!(knight.try_replan(&stored, moved).is_ok());
}

// Highlights

fn step_names(area: &ProjectArea) -> Vec<Step> {
    area.steps.iter().map(|s| s.step).collect()
}

/// Changes one area and saves.
fn change(knight: &Knight, stored: &Stored, name: &str, mut fields: Value) -> Stored {
    fields["name"] = json!(name);
    let new = knight.replan(stored, json!({ "areas": [fields] }));
    save(knight, stored, new)
}

#[test]
fn an_unchanged_area_keeps_its_steps() {
    let knight = Knight::new();
    let mut stored = knight.save();
    // Saved before highlights could be chosen: a flat area with optional steps, and one colour.
    let mut project = stored.project.clone();
    let armour = project.areas.iter_mut().find(|a| a.name() == "armour");
    for step in &mut armour.unwrap().steps {
        step.optional = step.step != Step::Base;
    }
    let pack = project.areas.iter_mut().find(|a| a.name() == "pack");
    pack.unwrap().steps.retain(|s| s.step == Step::Base);
    let none = Pictures::default();
    stored = knight.store.save_change(&stored, project, &none).unwrap();

    let marks = |project: &Project| {
        let steps = project.areas.iter().flat_map(|a| &a.steps);
        steps.map(|s| (s.step, s.optional)).collect::<Vec<_>>()
    };
    let before = marks(&stored.project);
    // Other paints and other areas change no look.
    let shelf = knight.replan(&stored, json!({ "use_shelf": true }));
    assert_eq!(marks(&shelf.project), before);
    let gem = json!({ "name": "gem", "colours": { "base": "#208040" } });
    let added = knight.replan(&stored, json!({ "areas": [gem], "use_shelf": true }));
    assert_eq!(marks(&added.project)[..before.len()], before);
    let named = json!({ "areas": [{ "name": "pack", "colours": { "base": "#604020" } }] });
    assert_eq!(marks(&knight.replan(&stored, named).project), before);

    // Another place, another surface and a wish are reasons to look again.
    for fields in [
        json!({ "surface": "textured" }),
        json!({ "outlines": [outline([0.2, 0.2, 0.6, 0.8])] }),
        json!({ "steps": null }),
    ] {
        let pack = change(&knight, &stored, "pack", fields);
        assert!(step_names(area(&pack.project, "pack")).len() > 1);
        let undone = knight.store.undo("Knight", &pack.revision).unwrap();
        stored = undone.after;
        assert_eq!(marks(&stored.project), before);
    }
    let again = change(&knight, &stored, "armour", json!({ "steps": null }));
    assert!(
        area(&again.project, "armour")
            .steps
            .iter()
            .all(|s| !s.optional)
    );
}

#[test]
fn highlights_are_chosen_changed_and_removed() {
    let knight = Knight::new();
    let stored = knight.save();
    let all = change(&knight, &stored, "armour", json!({ "steps": Step::ALL }));
    let steps = |stored: &Stored| step_names(area(&stored.project, "armour"));
    assert_eq!(steps(&all), Step::ALL);
    others_are_kept(&stored, &all.project, &["armour"]);

    // One colour changes, and the others stay.
    let edges = json!({ "colours": { "edges": "#fafafa" } });
    let bright = change(&knight, &all, "armour", edges);
    for other in [Step::Shadow, Step::Base, Step::Highlight, Step::DryBrush] {
        let of = |s: &Stored| step(&s.project, "armour", other).clone();
        assert_eq!(of(&bright), of(&all), "{other:?}");
    }
    // The colour goes with its step.
    let base = change(&knight, &bright, "armour", json!({ "steps": ["base"] }));
    assert_eq!(steps(&base), [Step::Base]);
    assert!(area(&base.project, "armour").input.colours.edges.is_none());
    let error = json!({ "areas": [{ "name": "armour", "colours": { "edges": "#fafafa" } }] });
    let error = knight.try_replan(&base, error).unwrap_err();
    assert!(error.contains("Add edges to steps"), "{error}");

    let undone = knight.store.undo("Knight", &base.revision).unwrap();
    assert_eq!(undone.after.project, bright.project);
}

#[test]
fn done_highlights_and_own_recipes_stay() {
    let knight = Knight::new();
    let all = change(
        &knight,
        &knight.save(),
        "armour",
        json!({ "steps": Step::ALL }),
    );
    let mut project = all.project.clone();
    let own = json!({ "area": "armour", "step": "dry_brush", "ingredients": [
        { "paint": { "code": "72.001" }, "drops": 1 }, { "paint": { "code": "72.051" }, "drops": 1 }
    ] });
    let own = serde_json::from_value(own).unwrap();
    let shelf = Shelf::new(&knight.paints);
    project.choose_recipe(&KubelkaMunk, &shelf, &own).unwrap();
    let none = Pictures::default();
    let all = knight.store.save_change(&all, project, &none).unwrap();
    let done = mark(&knight, &all, "armour", Some(Step::Edges));

    let changed = json!({ "steps": ["base", "highlight", "dry_brush"] });
    let changed = change(&knight, &done, "armour", changed);
    for kept in [Step::DryBrush, Step::Edges] {
        let recipe = |s: &Stored| step(&s.project, "armour", kept).recipe.clone();
        assert_eq!(recipe(&changed), recipe(&done), "{kept:?}");
    }
}

#[test]
fn a_paint_stays_when_other_colours_change() {
    let mut knight = Knight::new();
    let silver = common::paints_with(&["72.052"]).remove(0);
    knight.paints.push(silver);
    let paint = json!({ "paint": { "code": "72.052" } });
    let stored = change(&knight, &knight.save(), "armour", paint);
    let armour = |s: &Stored| area(&s.project, "armour").clone();
    assert_eq!(step_names(&armour(&stored)), [Step::Base]);
    let edges = json!({ "steps": ["base", "edges"], "colours": { "edges": "#fafafa" } });
    let bright = change(&knight, &stored, "armour", edges);
    assert_eq!(step_names(&armour(&bright)), [Step::Base, Step::Edges]);
    assert_eq!(armour(&bright).steps[0], armour(&stored).steps[0]);
    // The other way round: a new paint keeps the colour of the edges.
    let brown = json!({ "paint": { "code": "72.040" } });
    let brown = change(&knight, &bright, "armour", brown);
    assert_eq!(armour(&brown).input.colours.edges, Some(json!("#fafafa")));
}

// Work that is already done

#[test]
fn done_steps_stay_exactly_as_they_were_painted() {
    let knight = Knight::new();
    let stored = mark(&knight, &knight.save(), "armour", Some(Step::Shadow));
    let stored = mark(&knight, &stored, "armour", Some(Step::Highlight));
    let change = json!({ "areas": [
        { "name": "armour", "colours": { "base": "#7a3020" }, "steps": ["base"] }
    ] });
    let new = knight.replan(&stored, change);
    for done in [Step::Shadow, Step::Highlight] {
        assert_eq!(
            step(&new.project, "armour", done),
            step(&stored.project, "armour", done)
        );
    }
    let base = |p: &Project| step(p, "armour", Step::Base).clone();
    assert_ne!(base(&new.project).recipe, base(&stored.project).recipe);
    let expected = [
        ("armour shadow".into(), ChangeKind::Kept),
        ("armour base".into(), ChangeKind::Changed),
        ("armour highlight".into(), ChangeKind::Kept),
    ];
    assert_eq!(kinds(&new), expected);
    save(&knight, &stored, new);
}

#[test]
fn removing_done_steps_needs_consent() {
    let knight = Knight::new();
    let stored = mark(&knight, &knight.save(), "belt", None);
    let mut change = json!({ "remove_areas": ["belt"] });
    let error = knight.try_replan(&stored, change.clone()).unwrap_err();
    assert!(
        error.contains("belt base") && error.contains("lose_done"),
        "{error}"
    );
    change["lose_done"] = json!(true);
    assert_eq!(
        names(&knight.replan(&stored, change).project),
        ["cloak", "armour", "pack"]
    );
}

#[test]
fn updating_to_the_shelf_changes_only_open_steps() {
    let mut knight = Knight::new();
    let stored = mark(&knight, &knight.save(), "cloak", None);
    let stored = mark(&knight, &stored, "armour", Some(Step::Shadow));
    let same = knight.replan(&stored, json!({ "use_shelf": true }));
    assert_eq!(kinds(&same), [("armour shadow".into(), ChangeKind::Kept)]);
    assert_eq!(same.project.areas, stored.project.areas);

    let keep = ["72.001", "72.051"];
    knight
        .paints
        .iter_mut()
        .for_each(|p| p.owned = keep.contains(&p.code.as_str()));
    let new = knight.replan(&stored, json!({ "use_shelf": true }));
    assert_eq!(
        kept(area(&new.project, "cloak")),
        kept(area(&stored.project, "cloak"))
    );
    let shadow = |p: &Project| step(p, "armour", Step::Shadow).clone();
    assert_eq!(shadow(&new.project), shadow(&stored.project));
    let open = new
        .project
        .areas
        .iter()
        .flat_map(|a| &a.steps)
        .filter(|s| !s.done);
    for recipe in open.filter_map(|s| s.recipe.as_ref()) {
        assert!(
            recipe
                .ingredients
                .iter()
                .all(|i| keep.contains(&i.paint.code.as_str()))
        );
    }
    assert!(new.changes.iter().any(|c| c.kind == ChangeKind::Changed));
}

#[test]
fn a_chosen_recipe_stays_while_its_colour_does() {
    let knight = Knight::new();
    let stored = knight.save();
    let own = json!({ "area": "armour", "step": "base", "ingredients": [
        { "paint": { "code": "72.001" }, "drops": 1 }, { "paint": { "code": "72.051" }, "drops": 1 }
    ] });
    let mut project = stored.project.clone();
    let own = serde_json::from_value(own).unwrap();
    let shelf = Shelf::new(&knight.paints);
    project.choose_recipe(&KubelkaMunk, &shelf, &own).unwrap();
    project.set_note(Some("armour"), "two thin coats").unwrap();
    let stored = knight
        .store
        .save_change(&stored, project, &Pictures::default())
        .unwrap();
    let chosen = step(&stored.project, "armour", Step::Base)
        .recipe
        .clone()
        .unwrap();

    let new = knight.replan(
        &stored,
        json!({ "areas": [{ "name": "armour", "surface": "textured" }] }),
    );
    let base = step(&new.project, "armour", Step::Base);
    assert_eq!(
        base.recipe.as_ref().unwrap().ingredients,
        chosen.ingredients
    );
    assert_eq!(base.recipe.as_ref().unwrap().from, Some(RecipeFrom::Own));
    assert_eq!(
        area(&new.project, "armour").note.as_deref(),
        Some("two thin coats")
    );
    assert!(new.changes.iter().all(|c| !c.choice_dropped));

    let other = json!({ "areas": [{ "name": "armour", "colours": { "base": "#7a3020" } }] });
    let new = knight.replan(&stored, other);
    let dropped: Vec<_> = new.changes.iter().filter(|c| c.choice_dropped).collect();
    assert_eq!(dropped.len(), 1);
    assert_eq!(dropped[0].at.to_string(), "armour base");
    assert!(!step(&new.project, "armour", Step::Base).is_chosen());
}

#[test]
fn working_out_a_change_saves_nothing() {
    let knight = Knight::new();
    let stored = knight.save();
    let folder = knight.projects().join(&files_in(&knight.projects())[0]);
    let before = files_in(&folder.join("pictures"));
    let side = common::picture(
        knight.dir.path(),
        "side.png",
        (50, 50),
        &[(ARMOUR, common::knight::shaded(50.0, 0.0, 9.0))],
    );
    knight.replan(
        &stored,
        json!({ "areas": [on("side", "gem", ARMOUR)], "pictures": [{ "label": "side", "file": side }] }),
    );
    assert_eq!(files_in(&folder.join("pictures")), before);
    assert_eq!(
        knight.store.find("Knight").unwrap().revision,
        stored.revision
    );
}

#[test]
fn a_paint_bought_after_painting_does_not_change_the_done_step() {
    let mut knight = Knight::new();
    let request = knight.request(
        knight.front_and_back(),
        json!([{ "name": "flag", "colours": { "base": "#535d69", "highlight": "#9fa8b2" } }]),
    );
    let stored = knight.save_as("Knight", &request).unwrap();
    let stored = mark(&knight, &stored, "flag", Some(Step::Base));
    let suggested = step(&stored.project, "flag", Step::Base).suggested.clone();
    let code = suggested.unwrap().code;
    let bought = knight.paints.iter_mut().find(|p| p.code == code);
    bought.unwrap().owned = true;

    let new = knight.replan(&stored, json!({ "use_shelf": true }));
    let base = new
        .changes
        .iter()
        .find(|c| c.at.step == Step::Base)
        .unwrap();
    assert_eq!(base.kind, ChangeKind::Kept);
    let recipe = |s: &Option<PlanStep>| {
        let recipe = s.as_ref().unwrap().result.recommended.clone().unwrap();
        let used = recipe.ingredients.iter();
        used.map(|i| (i.paint.code.clone(), i.drops))
            .collect::<Vec<_>>()
    };
    assert_eq!(recipe(&base.before), recipe(&base.after));
}

// Keeping the recipes after the shelf changed

/// Leaves only these paints on the shelf.
fn own_only(knight: &mut Knight, codes: &[&str]) {
    let owned = |p: &paint_core::catalogue::ResolvedPaint| codes.contains(&p.code.as_str());
    for paint in &mut knight.paints {
        paint.owned = owned(paint);
    }
}

fn offers(new: &Replanned) -> Vec<(String, bool)> {
    let changed = new.changes.iter().filter(|c| c.kind == ChangeKind::Changed);
    changed.map(|c| (c.at.to_string(), c.declined)).collect()
}

#[test]
fn keeping_remembers_only_what_was_declined() {
    let mut knight = Knight::new();
    let stored = mark(&knight, &knight.save(), "cloak", None);
    let shelf = json!({ "use_shelf": true });
    let keep = json!({ "use_shelf": true, "keep": true });
    let nothing = knight.try_replan(&stored, keep.clone()).unwrap_err();
    assert!(nothing.contains("nothing to keep"), "{nothing}");

    own_only(&mut knight, &["72.001", "72.051", "72.045"]);
    let first = offers(&knight.replan(&stored, shelf.clone()));
    assert!(!first.is_empty() && first.iter().all(|(_, declined)| !declined));

    let kept = knight.replan(&stored, keep.clone());
    let mut without = kept.project.clone();
    let mut remembered = 0;
    for step in without.areas.iter_mut().flat_map(|a| &mut a.steps) {
        remembered += usize::from(step.declined.take().is_some());
    }
    assert_eq!(remembered, first.len());
    assert_eq!(without.areas, stored.project.areas);
    let cloak = &area(&kept.project, "cloak").steps;
    assert!(cloak.iter().all(|s| s.declined.is_none()));
    let kept = save(&knight, &stored, kept);
    assert_eq!(knight.store.find("Knight").unwrap().project, kept.project);

    // The same offers are known, and different ones are new.
    let again = offers(&knight.replan(&kept, shelf.clone()));
    assert!(again.iter().all(|(_, declined)| *declined));
    assert_eq!(again.len(), first.len());
    own_only(&mut knight, &["72.101", "72.119"]);
    let other = offers(&knight.replan(&kept, shelf.clone()));
    assert!(other.iter().any(|(_, declined)| !declined), "{other:?}");

    // Taking them removes the memory.
    let taken = knight.replan(&kept, shelf);
    let steps = || taken.project.areas.iter().flat_map(|a| &a.steps);
    assert!(steps().all(|s| s.declined.is_none()));
}

#[test]
fn an_offer_can_be_only_a_paint_to_buy() {
    let mut knight = Knight::new();
    let stored = knight.save();
    own_only(&mut knight, &[]);
    let kept = knight.replan(&stored, json!({ "use_shelf": true, "keep": true }));
    let steps = kept.project.areas.iter().flat_map(|a| &a.steps);
    let declined: Vec<_> = steps.filter_map(|s| s.declined.clone()).collect();
    assert!(!declined.is_empty());
    assert!(
        declined
            .iter()
            .all(|d| d.ingredients.is_empty() && d.suggested.is_some())
    );
    let kept = save(&knight, &stored, kept);
    let again = knight.replan(&kept, json!({ "use_shelf": true }));
    let changed = again.changes.iter().filter(|c| c.declined).count();
    assert_eq!(changed, declined.len());
}

#[test]
fn another_recipe_or_plan_forgets_what_was_declined() {
    let mut knight = Knight::new();
    let stored = knight.save();
    own_only(&mut knight, &["72.001", "72.051"]);
    let kept = knight.replan(&stored, json!({ "use_shelf": true, "keep": true }));
    let kept = save(&knight, &stored, kept);
    let remembers = |p: &Project, name: &str| step(p, name, Step::Base).declined.is_some();
    assert!(remembers(&kept.project, "pack") && remembers(&kept.project, "belt"));

    let mut project = kept.project.clone();
    let recipe = serde_json::from_value(json!({ "area": "pack", "step": "base",
        "ingredients": [{ "paint": { "code": "72.051" }, "drops": 1 }] }));
    let shelf = Shelf::new(&knight.paints);
    project
        .choose_recipe(&KubelkaMunk, &shelf, &recipe.unwrap())
        .unwrap();
    assert!(!remembers(&project, "pack") && remembers(&project, "belt"));

    let belt = json!({ "areas": [{ "name": "belt", "surface": "textured" }] });
    let new = knight.replan(&kept, belt).project;
    assert!(remembers(&new, "pack") && !remembers(&new, "belt"));
    let renamed = json!({ "rename_areas": [{ "name": "belt", "new_name": "strap" }] });
    let new = knight.replan(&kept, renamed).project;
    assert!(remembers(&new, "strap"));
}

#[test]
fn keeping_goes_alone_and_with_the_shelf() {
    let mut knight = Knight::new();
    let stored = knight.save();
    own_only(&mut knight, &["72.001"]);
    let picture = json!([{ "label": "x", "file": knight.file("back.png") }]);
    for (change, expected) in [
        (
            json!({ "keep": true, "order": ["belt"] }),
            "belongs to use_shelf",
        ),
        (
            json!({ "keep": true, "use_shelf": true, "remove_areas": ["belt"] }),
            "other changes",
        ),
        (
            json!({ "keep": true, "use_shelf": true, "areas": [{ "name": "belt" }] }),
            "other changes",
        ),
        (
            json!({ "keep": true, "use_shelf": true, "pictures": picture }),
            "other changes",
        ),
    ] {
        let error = knight.try_replan(&stored, change.clone()).unwrap_err();
        assert!(error.contains(expected), "{change}: {error}");
    }
}

#[test]
fn a_point_in_a_saved_or_new_picture_gives_a_colour() {
    let knight = Knight::new();
    let stored = knight.save_simple("Knight");
    let base = |project: &Project| step(project, "cloak", Step::Base).original_colour.clone();
    let colour =
        |colour: Value| json!({ "areas": [{ "name": "cloak", "colours": { "base": colour } }] });

    // The saved picture is not opened for outlines, so the point has to open it.
    let new = knight.replan(&stored, colour(json!({ "at": [0.25, 0.5] })));
    assert_eq!(new.points.len(), 1);
    assert_eq!(new.points[0].label, "front");
    let read = new.points[0].points[0].colour;
    assert_eq!(base(&new.project).unwrap().lab(), read);
    let input = serde_json::to_value(&area(&new.project, "cloak").input).unwrap();
    assert_eq!(
        input["colours"],
        json!({ "base": { "lab": [read.l, read.a, read.b] } })
    );

    let mut change = colour(json!({ "picture": "found", "at": [0.5, 0.5] }));
    change["pictures"] = json!([{ "label": "found", "file": knight.file("back.png") }]);
    let new = knight.replan(&stored, change);
    assert_eq!(new.points[0].label, "found");
    assert_ne!(new.points[0].points[0].colour, read);
    assert_eq!(new.project.pictures.len(), 2);

    let unknown = colour(json!({ "picture": "top", "at": [0.5, 0.5] }));
    let error = knight.try_replan(&stored, unknown).unwrap_err();
    assert!(error.contains("no picture \"top\""), "{error}");

    let copies = knight.projects().join(stored.folder()).join("pictures");
    fs::remove_dir_all(copies).unwrap();
    let error = knight.try_replan(&stored, colour(json!({ "at": [0.5, 0.5] })));
    let error = error.unwrap_err();
    assert!(error.starts_with("cloak base: "), "{error}");
}

// Highlights in places

const PART: [f64; 4] = [0.1, 0.1, 0.3, 0.5];

fn left_out(stored: &Stored, name: &str) -> LeaveOut {
    area(&stored.project, name).leave_out.clone()
}

/// A project whose cloak has edges that are left out in a part.
fn with_edges_left_out(knight: &Knight) -> Stored {
    let stored = knight.save();
    let fields = json!({
        "steps": ["shadow", "base", "edges"],
        "leave_out": { "edges": { "shapes": [outline(PART)] } },
    });
    change(knight, &stored, "cloak", fields)
}

#[test]
fn a_highlight_can_be_left_out_in_places_without_changing_its_recipe() {
    let knight = Knight::new();
    let stored = change(
        &knight,
        &knight.save(),
        "cloak",
        json!({ "steps": ["shadow", "base", "edges"] }),
    );
    let spots = json!({ "strokes": [{ "points": [[0.1, 0.1], [0.4, 0.4]], "radius": 0.03 }] });
    let new = knight.replan(
        &stored,
        json!({ "areas": [{ "name": "cloak", "leave_out": { "edges": spots } }] }),
    );
    others_are_kept(&stored, &new.project, &[]);
    assert!(new.changes.is_empty(), "{:?}", new.changes);
    let stored = save(&knight, &stored, new);
    assert_eq!(left_out(&stored, "cloak").edges.len(), 1);

    // A new place replaces the one before, and other highlights are not touched.
    let fields = json!({ "leave_out": {
        "edges": { "shapes": [outline(PART)] },
        "highlight": { "areas": ["cloak"] },
    } });
    let stored = change(&knight, &stored, "cloak", fields);
    let own = left_out(&stored, "cloak");
    assert_eq!(own.edges, [Stroke::shape(&outline(PART), false).unwrap()]);
    assert_eq!(
        own.highlight,
        [Stroke::shape(&outline(CLOAK), false).unwrap()]
    );

    let stored = change(
        &knight,
        &stored,
        "cloak",
        json!({ "leave_out": { "highlight": null } }),
    );
    let own = left_out(&stored, "cloak");
    assert!(own.highlight.is_empty() && own.edges.len() == 1);
    let stored = change(&knight, &stored, "cloak", json!({ "leave_out": null }));
    assert!(left_out(&stored, "cloak").is_empty());
}

#[test]
fn places_without_a_highlight_stay_as_long_as_the_picture_of_the_area_does() {
    let knight = Knight::new();
    let first = with_edges_left_out(&knight);
    let own = left_out(&first, "cloak");
    assert!(!own.is_empty());
    let with = |fields: &Value| {
        let mut fields = fields.clone();
        fields["name"] = json!("cloak");
        let change = json!({ "areas": [fields] });
        knight.replan(&first, change).project
    };
    for fields in [
        json!({ "steps": ["shadow", "base"] }),
        json!({ "colours": { "base": "#304050" } }),
        json!({ "outlines": [outline(PACK)] }),
    ] {
        let new = with(&fields);
        assert_eq!(area(&new, "cloak").leave_out, own, "{fields}");
    }
    let shelf = knight.replan(&first, json!({ "use_shelf": true }));
    assert_eq!(area(&shelf.project, "cloak").leave_out, own);
    let renamed = json!({
        "rename_areas": [{ "name": "cloak", "new_name": "cape" }],
        "areas": [{ "name": "cloak", "leave_out": { "dry_brush": { "areas": ["cloak"] } } }],
    });
    let renamed = knight.replan(&first, renamed).project;
    let cape = &area(&renamed, "cape").leave_out;
    assert_eq!((&cape.edges, cape.dry_brush.len()), (&own.edges, 1));

    for fields in [
        json!({ "picture": "back", "outlines": [outline([0.65, 0.1, 0.95, 0.7])] }),
        json!({ "outlines": null, "picture": null, "colours": { "base": "#304050" } }),
    ] {
        assert!(
            area(&with(&fields), "cloak").leave_out.is_empty(),
            "{fields}"
        );
    }
}

#[test]
fn the_app_says_exactly_where_a_highlight_is_left_out() {
    let knight = Knight::new();
    let stored = with_edges_left_out(&knight);
    let strokes = json!([
        { "points": [[0.1, 0.1]], "radius": 0.02 },
        { "points": [[0.1, 0.1]], "radius": 0.01, "erase": true },
    ]);
    let new = knight.replan(
        &stored,
        json!({ "leave_out": [["cloak", { "dry_brush": strokes }]] }),
    );
    let own = &area(&new.project, "cloak").leave_out;
    assert!(own.edges.is_empty() && own.dry_brush.len() == 2 && own.dry_brush[1].erases);
}

#[test]
fn a_wrong_place_without_a_highlight_says_what_is_wrong() {
    let knight = Knight::new();
    let stored = change(
        &knight,
        &knight.save(),
        "belt",
        json!({ "outlines": null, "picture": null, "colours": { "base": "#304050" } }),
    );
    let shape = json!({ "shapes": [outline(PART)] });
    for (name, leave_out, message) in [
        (
            "cloak",
            json!({ "shadow": shape }),
            "only highlights can be left out",
        ),
        ("cloak", json!({ "glow": shape }), "unknown variant"),
        (
            "cloak",
            json!({ "edges": {} }),
            "cloak: leave_out edges: a place needs areas",
        ),
        (
            "cloak",
            json!({ "edges": { "shapes": [outline(PART)], "picture": "back" } }),
            "cloak is outlined in the picture front, not in back",
        ),
        ("belt", json!({ "edges": shape }), "belt is not outlined"),
    ] {
        let wrong = json!({ "areas": [{ "name": name, "leave_out": leave_out }] });
        let error = knight.try_replan(&stored, wrong).unwrap_err();
        assert!(error.contains(message), "{error}");
    }
}

#[test]
fn a_paint_that_was_taken_stays_while_its_colour_does() {
    let mut knight = Knight::new();
    let stored = knight.save();
    let base = step(&stored.project, "armour", Step::Base);
    let gone = base.recipe.as_ref().unwrap().ingredients[0]
        .paint
        .code
        .clone();
    let find = |paints: &[ResolvedPaint], code: &str| {
        paints.iter().find(|p| p.code == code).unwrap().clone()
    };
    let gone = find(&knight.paints, &gone);
    let aim = base.aim.as_ref().unwrap().lab();
    let far = |p: &ResolvedPaint| p.lab().map_or(f64::INFINITY, |lab| delta_e(aim, lab));
    let all = knight.paints.iter();
    let all = all.filter(|p| p.can_be_bought() && p.mixable);
    let near = all.min_by(|a, b| far(a).total_cmp(&far(b))).unwrap();
    let code = near.code.clone();
    let new = With::Paint(Box::new(near.clone()));
    let seen = [stored.seen()];
    let changed = replace_in(
        &knight.store,
        &KubelkaMunk,
        &knight.paints,
        (&gone, &new),
        &seen,
    );
    assert!(changed.left_out.is_empty());
    let stored = knight.store.find("Knight").unwrap();
    assert!(step(&stored.project, "armour", Step::Base).suggested_by_user);

    let surface = json!({ "areas": [{ "name": "armour", "surface": "textured" }] });
    let new = knight.replan(&stored, surface.clone());
    let base = step(&new.project, "armour", Step::Base);
    assert!(base.suggested_by_user);
    assert_eq!(base.suggested.as_ref().unwrap().code, code);
    assert!(new.changes.iter().all(|c| !c.choice_dropped));

    let other = json!({ "areas": [{ "name": "armour", "colours": { "base": "#7a3020" } }] });
    let new = knight.replan(&stored, other);
    assert!(!step(&new.project, "armour", Step::Base).suggested_by_user);
    let dropped = new.changes.iter().filter(|c| c.choice_dropped);
    let dropped: Vec<_> = dropped.map(|c| c.at.to_string()).collect();
    assert!(dropped.contains(&"armour base".into()), "{dropped:?}");

    let taken = knight.paints.iter_mut().find(|p| p.code == code);
    taken.unwrap().unavailable = true;
    let new = knight.replan(&stored, surface);
    assert!(!step(&new.project, "armour", Step::Base).suggested_by_user);
}
