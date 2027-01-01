//! Changes of a project besides its plan, and the comparison of two states.

mod common;

use common::knight::{Knight, area, step};
use paint_core::{
    edit::{Did, Edited, NoteInput, PictureChange, ProjectEdit, compare},
    mixer::KubelkaMunk,
    plan::{PictureKind, RecipeFrom, Step},
    project::{Project, Shelf, StepRef},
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
