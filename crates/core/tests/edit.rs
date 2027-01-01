//! Changes of a project besides its plan, and the comparison of two states.

mod common;

use common::{
    knight::{Knight, area, step},
    painter_with_swatches,
};
use paint_core::{
    advice::Advice,
    catalogue::ResolvedPaint,
    edit::{Did, Edited, NoteInput, PictureChange, ProjectEdit, compare},
    mixer::KubelkaMunk,
    plan::{PictureKind, RecipeFrom, Step},
    project::{Project, Shelf, StepAt, StepRef, ToBuy},
    projects::Stored,
    replacements::With,
};
use serde_json::json;

fn all(area: &str) -> StepRef {
    StepRef::area(area, None)
}

fn apply(knight: &Knight, stored: &Stored, edit: &ProjectEdit) -> Result<Edited, String> {
    edit.apply(&KubelkaMunk, &Shelf::new(&knight.paints), stored)
}

fn differences(knight: &Knight, before: &Project, after: &Project) -> Vec<Did> {
    compare(before, after, &Shelf::new(&knight.paints))
}

/// The kinds of changes with what they are about.
fn short(did: &[Did]) -> Vec<String> {
    let one = |did: &Did| match did {
        Did::PictureRemoved(label) => format!("- picture {label}"),
        Did::PictureChanged {
            former,
            label,
            kind,
        } => format!("picture {former} = {label} {kind:?}"),
        Did::PictureAdded { label, .. } => format!("+ picture {label}"),
        Did::SamePicture(same) => format!("{} is {}", same.label, same.kept_as),
        Did::Recipe { at, .. } => format!("recipe {at}"),
        Did::Kept { at, kept } => format!("kept {at} {kept}"),
        Did::Marked { steps, done } => format!("{} steps {done}", steps.len()),
        Did::Note { area, removed } => {
            format!("note {} {removed}", area.as_deref().unwrap_or("project"))
        }
        Did::Renamed(name) => format!("name {name}"),
        Did::Finished(finished) => format!("finished {finished}"),
        Did::AreaAdded(name) => format!("+ {name}"),
        Did::AreaRemoved(name) => format!("- {name}"),
        Did::AreaChanged(name) => format!("changed {name}"),
        Did::AreaRenamed { former, name } => format!("{former} = {name}"),
        Did::EffectAdded(effect) => format!("+ {}", effect.name()),
        Did::EffectRemoved(effect) => format!("- {}", effect.name()),
        Did::EffectChanged(effect) => format!("changed {}", effect.name()),
        Did::OrderChanged => "order".into(),
    };
    did.iter().map(one).collect()
}

/// One of everything.
fn everything(knight: &Knight) -> ProjectEdit {
    let progress = common::picture(knight.dir.path(), "progress.png", (30, 30), &[]);
    let recipe = json!([{ "area": "armour", "step": "base", "ingredients": [
        { "paint": { "code": "72.051" }, "drops": 2 }, { "paint": { "code": "72.001" }, "drops": 1 },
    ] }]);
    ProjectEdit {
        done: vec![all("Cloak")],
        not_done: vec![StepRef::area("cloak", Some(Step::Highlight))],
        recipes: serde_json::from_value(recipe).unwrap(),
        notes: vec![
            NoteInput {
                area: Some("belt".into()),
                text: " thin ".into(),
            },
            NoteInput {
                area: None,
                text: "gift".into(),
            },
        ],
        rename: Some(" Paladin ".into()),
        finished: Some(true),
        add_pictures: serde_json::from_value(json!([
            { "label": "day 1", "file": progress, "kind": "progress" },
            { "label": "again", "file": knight.file("front.png") },
        ]))
        .unwrap(),
        change_pictures: vec![PictureChange {
            label: "back".into(),
            new_label: Some("rear".into()),
            kind: Some(PictureKind::OwnModel),
        }],
        remove_pictures: Vec::new(),
        add_drawn: Vec::new(),
        replace: None,
        buy: Vec::new(),
    }
}

#[test]
fn everything_of_an_edit_is_applied_and_reported() {
    let knight = Knight::new();
    let stored = knight.save();
    let edited = apply(&knight, &stored, &everything(&knight)).unwrap();
    assert_eq!(
        short(&edited.did),
        [
            "picture back = rear OwnModel",
            "+ picture day 1",
            "again is front",
            "recipe armour base",
            "3 steps true",
            "1 steps false",
            "note belt false",
            "note project false",
            "name Paladin",
            "finished true",
        ]
    );
    let project = &edited.project;
    assert_eq!((project.name.as_str(), project.finished), ("Paladin", true));
    assert_eq!(project.pictures.len(), 3);
    let done: Vec<_> = area(project, "cloak")
        .steps
        .iter()
        .map(|s| s.done)
        .collect();
    assert_eq!(done, [true, true, false]);
    let recipe = step(project, "armour", Step::Base).recipe.as_ref();
    assert_eq!(recipe.unwrap().from, Some(RecipeFrom::Own));
    assert_eq!(area(project, "belt").note.as_deref(), Some("thin"));
    let pack = &area(project, "pack").input;
    assert_eq!(pack.picture.as_deref(), Some("rear"));
    // Nothing is saved yet.
    assert_eq!(knight.store.find("Knight").unwrap().project, stored.project);

    let saved = knight
        .store
        .save_change(&stored, edited.project, &edited.pictures)
        .unwrap();
    assert!(saved.open_pictures().iter().all(|(_, p)| p.is_ok()));
}

#[test]
fn one_problem_refuses_the_whole_edit() {
    let knight = Knight::new();
    let stored = knight.save();
    let mut edit = everything(&knight);
    edit.done.push(all("boots"));
    let error = apply(&knight, &stored, &edit).unwrap_err();
    assert!(error.contains("cloak, armour, belt, pack"), "{error}");
    assert_eq!(knight.store.find("Knight").unwrap().project, stored.project);
}

#[test]
fn an_empty_edit_did_nothing() {
    let knight = Knight::new();
    let stored = knight.save();
    let edited = apply(&knight, &stored, &ProjectEdit::default()).unwrap();
    assert!(edited.did.is_empty());
    assert_eq!(edited.project, stored.project);
}

#[test]
fn an_area_that_is_renamed_and_changed_at_once_is_the_same_area() {
    let knight = Knight::new();
    let stored = knight.save();
    let change = json!({
        "rename_areas": [{ "name": "armour", "new_name": "plate" }],
        "areas": [{ "name": "armour", "steps": ["base"] }],
    });
    let new = knight.replan(&stored, change).project;
    let found = short(&differences(&knight, &stored.project, &new));
    assert_eq!(found[..2], ["armour = plate", "changed plate"], "{found:?}");
    let back = short(&differences(&knight, &new, &stored.project));
    assert_eq!(back[..2], ["plate = armour", "changed armour"], "{back:?}");
}

#[test]
fn comparing_finds_what_an_edit_did_and_the_way_back() {
    let knight = Knight::new();
    let stored = knight.save();
    let edited = apply(&knight, &stored, &everything(&knight)).unwrap();
    assert!(differences(&knight, &stored.project, &stored.project).is_empty());
    let mut found = short(&differences(&knight, &stored.project, &edited.project));
    found.sort();
    let mut expected = [
        "2 steps true",
        "recipe armour base",
        "+ picture day 1",
        "finished true",
        "name Paladin",
        "note belt false",
        "note project false",
        "picture back = rear OwnModel",
    ];
    expected.sort_unstable();
    assert_eq!(found, expected);
    let mut back = short(&differences(&knight, &edited.project, &stored.project));
    back.sort();
    let mut expected = [
        "2 steps false",
        "recipe armour base",
        "- picture day 1",
        "finished false",
        "name Knight",
        "note belt true",
        "note project true",
        "picture rear = back Reference",
    ];
    expected.sort_unstable();
    assert_eq!(back, expected);
}

#[test]
fn comparing_finds_changes_of_the_areas() {
    let knight = Knight::new();
    let stored = knight.save();
    let before = &stored.project;
    let boots = json!({ "name": "boots", "colours": { "base": "#804020" } });
    let changes = [
        (json!({ "areas": [boots] }), vec!["+ boots"]),
        (json!({ "remove_areas": ["belt"] }), vec!["- belt"]),
        (
            json!({ "rename_areas": [{ "name": "cloak", "new_name": "cape" }] }),
            vec!["cloak = cape"],
        ),
        (
            json!({ "order": ["pack", "cloak", "armour", "belt"] }),
            vec!["order"],
        ),
        (
            json!({ "areas": [{ "name": "belt", "colours": { "base": "#804020" } }] }),
            vec!["changed belt", "recipe belt base"],
        ),
    ];
    for (change, expected) in changes {
        let after = knight.replan(&stored, change.clone()).project;
        let found = short(&differences(&knight, before, &after));
        for part in &expected {
            assert!(found.iter().any(|f| f == part), "{change}: {found:?}");
        }
        let others = found.iter().filter(|f| !expected.contains(&f.as_str()));
        let others: Vec<_> = others.filter(|f| !f.starts_with("recipe belt")).collect();
        assert!(others.is_empty(), "{change}: {others:?}");
    }
}

#[test]
fn a_replaced_paint_is_reported_for_each_step_and_when_taken_back() {
    let knight = Knight::new();
    let stored = knight.save();
    let base = step(&stored.project, "armour", Step::Base);
    let gone = &base.recipe.as_ref().unwrap().ingredients[0].paint.code;
    let find = |code: &str| knight.paints.iter().find(|p| p.code == code).unwrap();
    let gone = find(gone).clone();
    let steps = stored.project.needing(&gone).len();
    for with in [With::Mix, With::Paint(Box::new(find("72.050").clone()))] {
        let edit = ProjectEdit {
            replace: Some((gone.clone(), with)),
            ..Default::default()
        };
        let edited = apply(&knight, &stored, &edit).unwrap();
        let did = short(&edited.did);
        assert_eq!(did.len(), steps);
        assert!(did.contains(&"recipe armour base".into()), "{did:?}");
        let undone = differences(&knight, &edited.project, &stored.project);
        assert_eq!(undone.len(), steps, "{:?}", short(&undone));

        assert!(edited.project.needing(&gone).is_empty());
    }
}

/// A knight whose cloak has a colour that no owned paint comes near.
fn far_from(colour: &str) -> (Knight, Stored) {
    let mut knight = Knight::new();
    knight.paints = painter_with_swatches();
    let areas = json!([
        { "name": "cloak", "steps": ["base"], "colours": { "base": colour } },
        { "name": "belt", "steps": ["base"], "colours": { "base": colour } },
    ]);
    let request = knight.request(knight.front_and_back(), areas);
    let stored = knight.save_as("Knight", &request).unwrap();
    (knight, stored)
}

const GREEN: &str = "#00FF40";

fn cloak() -> StepAt {
    serde_json::from_value::<ToBuy>(json!({ "area": "cloak", "step": "base", "paint": {} }))
        .unwrap()
        .at
}

/// The first offer to buy is taken for the cloak.
fn take_first(knight: &Knight, stored: &Stored) -> Edited {
    let offered = stored
        .project
        .step_on(&cloak(), &Shelf::new(&knight.paints));
    let offered = ToBuy::offered(cloak(), &offered.unwrap().result.closer[0]).unwrap();
    let edit = ProjectEdit {
        buy: vec![offered],
        ..Default::default()
    };
    apply(knight, stored, &edit).unwrap()
}

fn own(knight: &mut Knight, code: &str, owned: bool) {
    let paint = knight.paints.iter_mut();
    let paint = paint
        .filter(|p| p.vendor == "Vallejo")
        .find(|p| p.code == code);
    paint.unwrap().owned = owned;
}

fn names(paints: &[ResolvedPaint]) -> Vec<&str> {
    paints.iter().map(|p| p.name.as_str()).collect()
}

#[test]
fn a_mix_with_a_paint_to_buy_is_taken_bought_and_used() {
    let (mut knight, stored) = far_from(GREEN);
    let edited = take_first(&knight, &stored);
    assert_eq!(short(&edited.did), ["recipe cloak base"]);
    let base = step(&edited.project, "cloak", Step::Base);
    assert_eq!((base.advice, base.suggested_by_user), (Advice::Buy, true));
    assert_eq!(base.suggested_mix.len(), 2);
    assert!(base.recipe.is_some(), "an own way stands beside it");
    let other = step(&edited.project, "belt", Step::Base);
    assert_eq!(other, step(&stored.project, "belt", Step::Base));
    let read = Project::parse(edited.project.to_json().as_bytes()).unwrap();
    assert_eq!(read, edited.project);

    let shelf = Shelf::new(&knight.paints);
    let wants = edited.project.to_buy(&shelf);
    let wanted: Vec<_> = wants.iter().map(|w| w.paint.clone()).collect();
    assert_eq!(names(&wanted), ["Bile Green"]);
    let shown = edited.project.step_on(&cloak(), &shelf).unwrap().result;
    assert_eq!(shown.suggested_mix.as_ref().unwrap().ingredients.len(), 2);
    assert_eq!(shown.closer[0].ingredients.len(), 2);
    drop(shelf);

    own(&mut knight, "72.122", true);
    let shelf = Shelf::new(&knight.paints);
    let used = edited.project.step_on(&cloak(), &shelf).unwrap().result;
    let recipe = used.recommended.unwrap();
    let drops: Vec<_> = recipe
        .ingredients
        .iter()
        .map(|i| (i.paint.name.as_str(), i.drops))
        .collect();
    assert_eq!(drops, [("Bile Green", 2), ("Jade Green", 1)]);
    assert!(edited.project.to_buy(&shelf).is_empty());
}

#[test]
fn a_mix_with_a_paint_to_buy_is_checked_when_read() {
    let (knight, stored) = far_from(GREEN);
    let taken = take_first(&knight, &stored).project.to_json();
    let taken: serde_json::Value = serde_json::from_str(&taken).unwrap();
    let with = |change: fn(&mut serde_json::Value)| {
        let mut file = taken.clone();
        change(&mut file["areas"][0]["steps"][0]);
        Project::parse(file.to_string().as_bytes())
    };
    with(|_| {}).unwrap();
    let broken: [fn(&mut serde_json::Value); 4] = [
        |step| step["suggested_by_user"] = json!(false),
        |step| step["suggested"]["code"] = json!("72.001"),
        |step| {
            step["suggested_mix"].as_array_mut().unwrap().pop();
        },
        |step| step["suggested_mix"][0]["drops"] = json!(0),
    ];
    for change in broken {
        let error = with(change).unwrap_err().to_string();
        assert!(error.contains("suggested_mix"), "{error}");
    }
}

#[test]
fn taking_a_mix_with_a_paint_to_buy_is_taken_back() {
    let (knight, stored) = far_from(GREEN);
    let taken = take_first(&knight, &stored);
    let saved = knight
        .store
        .save_change(&stored, taken.project, &taken.pictures)
        .unwrap();
    let undone = knight.store.undo("Knight", &saved.revision).unwrap();
    assert_eq!(undone.after.project, stored.project);
    let did = differences(&knight, &saved.project, &undone.after.project);
    assert_eq!(short(&did), ["recipe cloak base"]);
}

#[test]
fn taking_a_paint_stays_with_the_colour_and_ends_with_another_choice() {
    let (mut knight, stored) = far_from(GREEN);
    let taken = take_first(&knight, &stored);
    let taken = knight
        .store
        .save_change(&stored, taken.project, &taken.pictures)
        .unwrap();
    let base = |project: &Project| step(project, "cloak", Step::Base).clone();

    let same = knight.replan(&taken, json!({ "use_shelf": true })).project;
    assert_eq!(
        base(&same).suggested_mix,
        base(&taken.project).suggested_mix
    );
    let change = json!({ "areas": [{ "name": "cloak", "colours": { "base": "#FF0000" } }] });
    let other = knight.replan(&taken, change).project;
    assert!(base(&other).suggested_mix.is_empty() && !base(&other).suggested_by_user);

    let way = base(&taken.project).recipe.unwrap();
    let ingredients: Vec<_> = way
        .ingredients
        .iter()
        .map(|i| {
            json!({
                "paint": { "vendor": i.paint.vendor, "code": i.paint.code }, "drops": i.drops,
            })
        })
        .collect();
    let recipes = json!([{ "area": "cloak", "step": "base", "ingredients": ingredients }]);
    let edit = ProjectEdit {
        recipes: serde_json::from_value(recipes).unwrap(),
        ..Default::default()
    };
    let chosen = base(&apply(&knight, &taken, &edit).unwrap().project);
    assert!(chosen.is_chosen() && chosen.suggested.is_none() && chosen.suggested_mix.is_empty());
    assert_eq!(chosen.advice, Advice::NotReachable);

    let paints = knight.paints.iter();
    let gone = paints.clone().find(|p| p.code == "72.122").unwrap().clone();
    let edit = ProjectEdit {
        replace: Some((gone, With::Mix)),
        ..Default::default()
    };
    let without = base(&apply(&knight, &taken, &edit).unwrap().project);
    assert!(without.suggested.is_none() && without.suggested_mix.is_empty());

    // The owned half of the mix is gone.
    own(&mut knight, "72.026", false);
    let new = knight.replan(&taken, json!({ "use_shelf": true })).project;
    assert!(base(&new).suggested_mix.is_empty() && !base(&new).suggested_by_user);
}

#[test]
fn a_mix_is_a_difference_of_its_own() {
    let (knight, stored) = far_from(GREEN);
    let mixed = take_first(&knight, &stored).project;
    let pure: ToBuy = serde_json::from_value(
        json!({ "area": "cloak", "step": "base", "paint": { "vendor": "Vallejo", "code": "72.122" } }),
    )
    .unwrap();
    let edit = ProjectEdit {
        buy: vec![pure],
        ..Default::default()
    };
    let pure = apply(&knight, &stored, &edit).unwrap().project;
    assert!(step(&pure, "cloak", Step::Base).suggested_mix.is_empty());
    assert_eq!(
        short(&differences(&knight, &mixed, &pure)),
        ["recipe cloak base"]
    );
}

#[test]
fn what_cannot_be_bought_or_mixed_says_why() {
    let (mut knight, stored) = far_from(GREEN);
    let gone = knight.paints.iter_mut().find(|p| p.code == "72.006");
    gone.unwrap().unavailable = true;
    let take = |knight: &Knight, stored: &Stored, paint: &str, with: serde_json::Value| {
        let mut wanted = json!({ "area": "cloak", "step": "base", "paint": { "code": paint } });
        if !with.is_null() {
            wanted["with"] = with;
        }
        let edit = ProjectEdit {
            buy: vec![serde_json::from_value(wanted).unwrap()],
            ..Default::default()
        };
        apply(knight, stored, &edit).unwrap_err()
    };
    let with = |drops: f64, code: &str, own: f64| json!({ "drops": drops, "paint": { "code": code }, "paint_drops": own });
    let none = serde_json::Value::Null;
    for (paint, with, expected) in [
        ("72.051", none.clone(), "is owned already"),
        ("72.006", none.clone(), "cannot get"),
        ("72.053", none.clone(), "not a paint for plain colours"),
        ("72.122", with(1.0, "72.020", 1.0), "is not owned"),
        ("72.122", with(4.0, "72.026", 3.0), "at most 6 drops"),
        ("72.122", with(1.5, "72.026", 3.0), "whole numbers"),
        ("WP3019P", with(1.0, "72.026", 1.0), "never mixed"),
    ] {
        let error = take(&knight, &stored, paint, with);
        assert!(
            error.contains("cloak base") && error.contains(expected),
            "{error}"
        );
    }
    let done = ProjectEdit {
        done: vec![all("cloak")],
        ..Default::default()
    };
    let done = apply(&knight, &stored, &done).unwrap();
    let done = knight
        .store
        .save_change(&stored, done.project, &done.pictures)
        .unwrap();
    assert!(take(&knight, &done, "72.122", none).contains("is done"));
}

#[test]
fn a_chosen_way_stays_and_is_still_not_close() {
    let (knight, stored) = far_from("#130747");
    let second = &step(&stored.project, "cloak", Step::Base).alternatives[0];
    let code = second.ingredients[0].paint.code.clone();
    let recipes = json!([{ "area": "cloak", "step": "base",
        "ingredients": [{ "paint": { "code": code }, "drops": 1 }] }]);
    let edit = ProjectEdit {
        recipes: serde_json::from_value(recipes).unwrap(),
        ..Default::default()
    };
    let edited = apply(&knight, &stored, &edit).unwrap();
    let chosen = knight
        .store
        .save_change(&stored, edited.project, &edited.pictures)
        .unwrap();
    let change = json!({ "areas": [{ "name": "belt", "colours": { "base": "#FFFFFF" } }] });
    let new = knight.replan(&chosen, change).project;
    let base = step(&new, "cloak", Step::Base);
    assert_eq!(
        base.recipe.as_ref().unwrap().ingredients[0].paint.code,
        code
    );
    assert!(base.is_chosen());
    assert_eq!(base.advice, Advice::NotReachable);
    assert_eq!(
        new.step_on(&cloak(), &Shelf::new(&knight.paints))
            .unwrap()
            .result
            .closer
            .len(),
        2
    );
}
