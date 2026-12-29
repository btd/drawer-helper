//! Taking back the last change of a project.

mod common;

use std::{fs, path::PathBuf};

use common::knight::{Knight, files_in};
use paint_core::{
    edit::ProjectEdit,
    message::Problem,
    mixer::KubelkaMunk,
    project::Shelf,
    projects::{DataError, Replace, Stored},
};
use serde_json::{Value, json};

fn folder(knight: &Knight) -> PathBuf {
    knight.projects().join(&files_in(&knight.projects())[0])
}

fn bytes(knight: &Knight) -> String {
    fs::read_to_string(folder(knight).join("project.json")).unwrap()
}

fn update(knight: &Knight, stored: &Stored, edit: &ProjectEdit) -> Stored {
    let shelf = Shelf::new(&knight.paints);
    let edited = edit.apply(&KubelkaMunk, &shelf, stored).unwrap();
    let saved = knight
        .store
        .save_change(stored, edited.project, &edited.pictures);
    saved.unwrap()
}

fn rename(knight: &Knight, stored: &Stored, name: &str) -> Stored {
    let edit = ProjectEdit {
        rename: Some(name.into()),
        ..Default::default()
    };
    update(knight, stored, &edit)
}

fn nothing(result: Result<paint_core::projects::Undone, DataError>) -> bool {
    matches!(
        result,
        Err(DataError::Request(Problem::NothingToUndo(name))) if name == "Knight"
    )
}

#[test]
fn every_kind_of_change_is_taken_back_exactly() {
    let knight = Knight::new();
    let mut stored = knight.save();
    let progress = common::picture(knight.dir.path(), "progress.png", (30, 30), &[]);
    let from = |value: Value| serde_json::from_value(value).unwrap();
    let edits = [
        ProjectEdit {
            done: serde_json::from_value(json!([{ "area": "cloak" }])).unwrap(),
            ..Default::default()
        },
        ProjectEdit {
            recipes: serde_json::from_value(json!([{ "area": "armour", "step": "base",
                "ingredients": [{ "paint": { "code": "72.051" }, "drops": 1 }] }]))
            .unwrap(),
            ..Default::default()
        },
        ProjectEdit {
            notes: serde_json::from_value(json!([{ "area": "belt", "text": "thin" }])).unwrap(),
            finished: Some(true),
            ..Default::default()
        },
        ProjectEdit {
            add_pictures: from(json!([{ "label": "day 1", "file": progress }])),
            ..Default::default()
        },
        ProjectEdit {
            rename: Some("Paladin".into()),
            ..Default::default()
        },
    ];
    for edit in edits {
        let before = bytes(&knight);
        let changed = update(&knight, &stored, &edit);
        let name = &changed.project.name;
        let undone = knight.store.undo(name, &changed.revision).unwrap();
        assert_eq!(bytes(&knight), before);
        assert_eq!(undone.after.project, stored.project);
        assert_eq!(undone.after.revision, stored.revision);
        assert_eq!(undone.before.project, changed.project);
        stored = undone.after;
    }

    let boots = json!({ "name": "boots", "colours": { "base": "#804020" } });
    for change in [
        json!({ "areas": [boots] }),
        json!({ "areas": [{ "name": "belt", "surface": "flat" }] }),
        json!({ "rename_areas": [{ "name": "belt", "new_name": "strap" }] }),
        json!({ "remove_areas": ["belt", "pack"] }),
        json!({ "order": ["pack", "cloak", "armour", "belt"] }),
    ] {
        let before = bytes(&knight);
        let new = knight.replan(&stored, change);
        let changed = knight
            .store
            .save_change(&stored, new.project, &new.pictures)
            .unwrap();
        assert_ne!(bytes(&knight), before);
        stored = knight
            .store
            .undo("Knight", &changed.revision)
            .unwrap()
            .after;
        assert_eq!(bytes(&knight), before);
    }
}

#[test]
fn a_replaced_project_comes_back_with_its_pictures() {
    let knight = Knight::new();
    let stored = knight.save();
    let before = bytes(&knight);
    let request = knight.simple();
    let replace = Replace {
        revision: stored.revision.clone(),
        lose_done: false,
    };
    let project = knight.project("knight", &request);
    let replaced = knight
        .store
        .save_new(project, &request.open().unwrap(), Some(&replace))
        .unwrap();
    let undone = knight.store.undo("Knight", &replaced.revision).unwrap();
    assert_eq!(bytes(&knight), before);
    assert!(undone.after.open_pictures().iter().all(|(_, p)| p.is_ok()));
}

#[test]
fn taking_back_twice_brings_the_change_back() {
    let knight = Knight::new();
    let stored = knight.save();
    let back = update(
        &knight,
        &stored,
        &ProjectEdit {
            finished: Some(true),
            ..Default::default()
        },
    );
    let changed = bytes(&knight);
    let once = knight.store.undo("Knight", &back.revision).unwrap().after;
    let twice = knight.store.undo("Knight", &once.revision).unwrap().after;
    assert_eq!(bytes(&knight), changed);
    assert_eq!(twice.revision, back.revision);
}

#[test]
fn only_the_last_change_made_here_is_taken_back() {
    let knight = Knight::new();
    let stored = knight.save();
    assert!(nothing(knight.store.undo("Knight", &stored.revision)));
    let changed = rename(&knight, &stored, "KNIGHT");
    let changed = rename(&knight, &changed, "Paladin");
    let edit = ProjectEdit {
        rename: Some("Knight".into()),
        finished: Some(true),
        ..Default::default()
    };
    let changed = update(&knight, &changed, &edit);

    let old = knight.store.undo("Knight", &stored.revision).unwrap_err();
    assert!(old.to_string().contains("Nothing was changed"), "{old}");

    // By hand.
    let file = folder(&knight).join("project.json");
    let text = bytes(&knight);
    fs::write(&file, format!("{text}\n")).unwrap();
    let now = knight.store.find("Knight").unwrap();
    assert!(nothing(knight.store.undo("Knight", &now.revision)));

    fs::write(&file, &text).unwrap();
    let now = knight.store.find("Knight").unwrap();
    assert_eq!(now.revision, changed.revision);
    let undo = folder(&knight).join("undo.json");
    let good = fs::read_to_string(&undo).unwrap();
    for damaged in ["{", "{}", &good.replace("\"version\": 1", "\"version\": 2")] {
        fs::write(&undo, damaged).unwrap();
        assert!(nothing(knight.store.undo("Knight", &now.revision)));
    }
    fs::remove_file(&undo).unwrap();
    assert!(nothing(knight.store.undo("Knight", &now.revision)));

    // The next change starts anew.
    let next = rename(&knight, &now, "Orc");
    let undone = knight.store.undo("Orc", &next.revision).unwrap();
    assert_eq!(undone.after.revision, now.revision);
}

#[test]
fn removed_pictures_are_kept_until_the_next_change() {
    let knight = Knight::new();
    let stored = knight.save();
    let copies = || files_in(&folder(&knight).join("pictures")).len();
    let new = knight.replan(&stored, json!({ "remove_areas": ["pack"] }));
    let without_area = knight
        .store
        .save_change(&stored, new.project, &new.pictures)
        .unwrap();
    let edit = ProjectEdit {
        remove_pictures: vec!["back".into()],
        ..Default::default()
    };
    let removed = update(&knight, &without_area, &edit);
    assert_eq!(copies(), 2);
    let undone = knight.store.undo("Knight", &removed.revision).unwrap();
    assert!(undone.after.open_pictures().iter().all(|(_, p)| p.is_ok()));
    let again = knight.store.undo("Knight", &undone.after.revision).unwrap();
    assert_eq!(copies(), 2);
    rename(&knight, &again.after, "Paladin");
    assert_eq!(copies(), 1);
}

#[test]
fn a_former_name_that_is_used_again_is_refused() {
    let knight = Knight::new();
    let stored = knight.save_simple("Knight");
    let renamed = rename(&knight, &stored, "Paladin");
    knight.save_simple("knight");
    let result = knight.store.undo("Paladin", &renamed.revision);
    assert!(matches!(
        result,
        Err(DataError::Request(Problem::FormerNameUsed(name))) if name == "Knight"
    ));
    let now = knight.store.find("Paladin").unwrap();
    assert_eq!(now.revision, renamed.revision);
}

#[test]
fn a_stop_between_the_two_files_loses_nothing() {
    let knight = Knight::new();
    let stored = knight.save();
    let before = bytes(&knight);
    rename(&knight, &stored, "Paladin");
    // undo.json is written first, so this is the state after a stop.
    fs::write(folder(&knight).join("project.json"), &before).unwrap();
    let now = knight.store.find("Knight").unwrap();
    assert_eq!(now.project, stored.project);
    assert!(nothing(knight.store.undo("Knight", &now.revision)));
    let changed = rename(&knight, &now, "Orc");
    knight.store.undo("Orc", &changed.revision).unwrap();
    assert_eq!(bytes(&knight), before);
}

#[test]
fn deleting_removes_the_former_state_too() {
    let knight = Knight::new();
    let stored = knight.save();
    let changed = rename(&knight, &stored, "Paladin");
    let deleted = knight.store.delete("Paladin", &changed.revision).unwrap();
    assert!(deleted.left.is_empty());
    assert!(files_in(&knight.projects()).is_empty());
}
