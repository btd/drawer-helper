mod common;

use std::fs;

use common::{
    SHELF,
    knight::{ARMOUR, CLOAK, Knight, area, files_in, on},
    store_with_mixes,
};
use paint_core::{
    advice::{Advice, Recipe},
    catalogue::{ColourUsed, ResolvedPaint},
    colour::{Lab, delta_e},
    mixer::KubelkaMunk,
    plan::{PictureInput, PictureKind, Pictures, Step},
    project::{Project, Shelf, ShelfChange, StepRef},
    projects::{ProjectMix, ProjectShopping, Replace, Stored},
    solver::Verdict,
};
use serde_json::{Value, json};

fn names(knight: &Knight) -> Vec<String> {
    let listing = knight.store.list().unwrap();
    listing
        .projects
        .iter()
        .map(|p| p.project.name.clone())
        .collect()
}

fn set_note(knight: &Knight, stored: &Stored, text: &str) -> Result<Stored, String> {
    let mut project = stored.project.clone();
    project.set_note(None, text).unwrap();
    let saved = knight
        .store
        .save_change(stored, project, &Pictures::default());
    saved.map_err(|e| e.to_string())
}

/// Sets the time of the last change by hand.
fn changed_at(knight: &Knight, folder: &str, time: &str) {
    let file = knight.projects().join(folder).join("project.json");
    let mut json: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    json["changed"] = json!(time);
    fs::write(file, json.to_string()).unwrap();
}

fn mark_done(knight: &Knight, stored: &Stored, area: &str) -> Stored {
    let mut project = stored.project.clone();
    let all = StepRef::area(area, None);
    project
        .mark(&all, true, &Shelf::new(&knight.paints))
        .unwrap();
    let saved = knight
        .store
        .save_change(stored, project, &Pictures::default());
    saved.unwrap()
}

fn add(knight: &Knight, stored: &Stored, inputs: Value) -> Stored {
    let inputs: Vec<PictureInput> = serde_json::from_value(inputs).unwrap();
    let mut pictures = stored.pictures(|_| false);
    pictures.add_all(&inputs).unwrap();
    let mut project = stored.project.clone();
    project.add_pictures(&pictures);
    knight
        .store
        .save_change(stored, project, &pictures)
        .unwrap()
}

// Files

#[test]
fn folders_are_named_after_the_project_and_the_day() {
    let knight = Knight::new();
    for name in ["Рыцарь", "Knight!", "knight?", "CON", "!!!"] {
        knight.save_simple(name);
    }
    let folders = files_in(&knight.projects());
    let without_date = |f: &String| {
        let (name, rest) = f.split_at(f.find("-20").unwrap());
        format!("{name}{}", &rest[11..])
    };
    let mut short: Vec<_> = folders.iter().map(without_date).collect();
    short.sort();
    assert_eq!(short, ["con", "knight", "knight-2", "project", "рыцарь"]);
    assert_eq!(names(&knight).len(), 5);
}

#[test]
fn copies_are_equal_and_do_not_need_the_originals() {
    let knight = Knight::new();
    let front = fs::read(knight.file("front.png")).unwrap();
    let stored = knight.save();
    fs::remove_file(knight.file("front.png")).unwrap();
    fs::remove_file(knight.file("back.png")).unwrap();

    let folder = knight.projects().join(&files_in(&knight.projects())[0]);
    let copies = files_in(&folder.join("pictures"));
    assert_eq!(copies.len(), 2);
    let own = stored.project.find_picture("Front").unwrap();
    assert_eq!(
        fs::read(folder.join("pictures").join(&own.file)).unwrap(),
        front
    );
    let again = knight.store.find("Knight").unwrap();
    assert!(
        again
            .open_pictures()
            .iter()
            .all(|(_, p)| matches!(p, Ok(Some(_))))
    );
}

#[test]
fn a_file_with_two_labels_is_kept_once() {
    let knight = Knight::new();
    let front = knight.file("front.png");
    let request = knight.request(
        json!([{ "label": "front", "file": front }, { "label": "detail", "file": front }]),
        json!([on("front", "cloak", CLOAK), on("detail", "armour", ARMOUR)]),
    );
    let stored = knight.save_as("Knight", &request).unwrap();
    assert_eq!(stored.project.pictures.len(), 1);
    assert_eq!(
        area(&stored.project, "armour").input.picture.as_deref(),
        Some("front")
    );
}

#[test]
fn an_interruption_leaves_the_old_or_the_new_state() {
    let knight = Knight::new();
    let stored = knight.save();
    let folder = knight.projects().join(&files_in(&knight.projects())[0]);
    let copies = folder.join("pictures");

    // Stopped after copying a picture, or while writing.
    let unused = copies.join("0123456789abcdef.png");
    fs::write(&unused, "x").unwrap();
    fs::write(copies.join(".tmpabc"), "x").unwrap();
    fs::write(folder.join(".tmpabc"), "x").unwrap();
    fs::write(copies.join("my own.txt"), "x").unwrap();
    let again = knight.store.find("Knight").unwrap();
    assert_eq!(again.project, stored.project);
    assert_eq!(again.revision, stored.revision);

    // A new project whose file was not written yet.
    fs::create_dir_all(knight.projects().join("orc-2026-12-29/pictures")).unwrap();
    assert_eq!(names(&knight), ["Knight"]);

    set_note(&knight, &again, "x").unwrap();
    assert_eq!(files_in(&copies).len(), 3);
    assert!(copies.join("my own.txt").exists() && !unused.exists());
    assert_eq!(files_in(&folder), ["pictures", "project.json", "undo.json"]);
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_written_keeps_the_old_state() {
    use std::os::unix::fs::PermissionsExt;
    let knight = Knight::new();
    let stored = knight.save_simple("Knight");
    let folder = knight.projects().join(&files_in(&knight.projects())[0]);
    let allow = |mode| fs::set_permissions(&folder, fs::Permissions::from_mode(mode)).unwrap();
    allow(0o555);
    let error = set_note(&knight, &stored, "x").unwrap_err();
    allow(0o755);
    assert!(error.contains("previous state is intact"), "{error}");
    assert_eq!(
        knight.store.find("Knight").unwrap().revision,
        stored.revision
    );
}

#[test]
fn a_damaged_project_is_listed_and_left_alone() {
    let knight = Knight::new();
    knight.save_simple("Orc");
    let file = knight
        .projects()
        .join(&files_in(&knight.projects())[0])
        .join("project.json");
    let broken = fs::read_to_string(&file)
        .unwrap()
        .replace("\"base\",", "\"bass\",");
    fs::write(&file, &broken).unwrap();
    knight.save_simple("Knight");

    let listing = knight.store.list().unwrap();
    assert_eq!(names(&knight), ["Knight"]);
    assert_eq!(listing.damaged.len(), 1);
    assert!(listing.damaged[0].file.contains("orc"));
    let problem = &listing.damaged[0].problem;
    assert!(problem.contains("area 1 (cloak)"), "{problem}");
    let missing = knight.store.find("Orc").unwrap_err().to_string();
    assert!(missing.contains("cannot be read"), "{missing}");
    assert_eq!(fs::read_to_string(&file).unwrap(), broken);
    let bought = knight.store.shopping(&[], &knight.paints).unwrap();
    assert_eq!(bought.not_read.len(), 1);
}

// Names and revisions

#[test]
fn a_project_is_found_by_its_name_or_a_unique_part() {
    let knight = Knight::new();
    let empty = knight.store.find("x").unwrap_err().to_string();
    assert!(empty.contains("none is saved yet"), "{empty}");
    for name in ["Knight", "Space Knight", "Orc boss"] {
        knight.save_simple(name);
    }
    let find = |name: &str| knight.store.find(name).map(|p| p.project.name);
    assert_eq!(find(" knight ").unwrap(), "Knight");
    assert_eq!(find("ORC").unwrap(), "Orc boss");
    let several = find("night").unwrap_err().to_string();
    assert!(several.contains("\"Knight\"") && several.contains("\"Space Knight\""));
    assert!(!several.contains("Orc"));
    let unknown = find("elf").unwrap_err().to_string();
    assert!(unknown.contains("Orc boss"), "{unknown}");
    assert!(find("").is_err());
}

#[test]
fn the_list_starts_with_unfinished_and_last_changed_projects() {
    let knight = Knight::new();
    for (name, day) in [("a", "10"), ("b", "12"), ("c", "11")] {
        knight.save_simple(name);
        let folder = files_in(&knight.projects());
        let folder = folder.iter().find(|f| f.starts_with(name)).unwrap();
        changed_at(&knight, folder, &format!("2026-12-{day}T10:00:00Z"));
    }
    assert_eq!(names(&knight), ["b", "c", "a"]);
    let b = knight.store.find("b").unwrap();
    let mut project = b.project.clone();
    project.finished = true;
    knight
        .store
        .save_change(&b, project, &Pictures::default())
        .unwrap();
    assert_eq!(names(&knight), ["c", "a", "b"]);
}

#[test]
fn a_name_is_used_once() {
    let knight = Knight::new();
    let first = knight.save_simple("Knight");
    let error = knight
        .save_as(" KNIGHT", &knight.simple())
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("0 of 3 steps") && error.contains(&first.revision),
        "{error}"
    );
    assert_eq!(files_in(&knight.projects()).len(), 1);

    let orc = knight.save_simple("Orc");
    let rename = |to: &str| {
        let mut project = orc.project.clone();
        project.name = to.into();
        knight
            .store
            .save_change(&orc, project, &Pictures::default())
    };
    assert!(rename("knight").is_err());
    assert!(rename(" ").is_err());
    assert_eq!(rename("ORC").unwrap().project.name, "ORC");
}

#[test]
fn renaming_keeps_the_folder() {
    let knight = Knight::new();
    let stored = knight.save_simple("Knight");
    let folders = files_in(&knight.projects());
    let mut project = stored.project.clone();
    project.name = "Paladin".into();
    knight
        .store
        .save_change(&stored, project, &Pictures::default())
        .unwrap();
    assert_eq!(names(&knight), ["Paladin"]);
    assert_eq!(files_in(&knight.projects()), folders);
}

#[test]
fn an_old_revision_changes_nothing() {
    let knight = Knight::new();
    let old = knight.save_simple("Knight");
    let new = set_note(&knight, &old, "first").unwrap();
    assert_ne!(old.revision, new.revision);

    let error = set_note(&knight, &old, "second").unwrap_err();
    assert!(error.contains("Nothing was changed") && error.contains("project_open"));
    assert!(knight.store.find_revision("Knight", &old.revision).is_err());
    assert!(knight.store.delete("Knight", &old.revision).is_err());
    let now = knight.store.find_revision("Knight", &new.revision).unwrap();
    assert_eq!(now.project.note.as_deref(), Some("first"));

    // An edit by hand counts too.
    let folder = &files_in(&knight.projects())[0];
    changed_at(&knight, folder, "2026-12-01T10:00:00Z");
    assert!(set_note(&knight, &new, "third").is_err());
}

#[test]
fn replacing_needs_the_revision_and_consent_to_lose_done_steps() {
    let knight = Knight::new();
    let stored = mark_done(&knight, &knight.save(), "belt");
    let replace = |name: &str, revision: &str, lose_done| {
        let request = knight.simple();
        let project = knight.project(name, &request);
        let replace = Replace {
            revision: revision.into(),
            lose_done,
        };
        let pictures = request.open().unwrap();
        let saved = knight.store.save_new(project, &pictures, Some(&replace));
        saved.map_err(|e| e.to_string())
    };
    assert!(
        replace("Orc", &stored.revision, true)
            .unwrap_err()
            .contains("no project")
    );
    assert!(
        replace("Knight", "123", true)
            .unwrap_err()
            .contains("Nothing was changed")
    );
    let lost = replace("Knight", &stored.revision, false).unwrap_err();
    assert!(
        lost.contains("belt base") && lost.contains("lose_done"),
        "{lost}"
    );

    let folders = files_in(&knight.projects());
    let new = replace("knight", &stored.revision, true).unwrap();
    assert_eq!(files_in(&knight.projects()), folders);
    assert_eq!(new.project.areas.len(), 1);
    assert_eq!(new.project.created, stored.project.created);
    let copies = knight.projects().join(&folders[0]).join("pictures");
    assert_eq!(files_in(&copies).len(), 2, "for taking the change back");
    set_note(&knight, &new, "new").unwrap();
    assert_eq!(files_in(&copies).len(), 1);
}

#[test]
fn deleting_leaves_files_of_the_user() {
    let knight = Knight::new();
    let stored = knight.save();
    let folder = knight.projects().join(&files_in(&knight.projects())[0]);
    fs::write(folder.join("ideas.txt"), "x").unwrap();
    fs::write(folder.join("pictures/photo.jpg"), "x").unwrap();
    let deleted = knight.store.delete("knight", &stored.revision).unwrap();
    assert_eq!((deleted.name.as_str(), deleted.pictures), ("Knight", 2));
    assert_eq!(deleted.left.len(), 2, "{:?}", deleted.left);
    assert_eq!(files_in(&folder), ["ideas.txt", "pictures"]);
    assert_eq!(files_in(&folder.join("pictures")), ["photo.jpg"]);
    assert!(names(&knight).is_empty());

    let orc = knight.save_simple("Orc");
    knight.store.delete("Orc", &orc.revision).unwrap();
    assert_eq!(files_in(&knight.projects()).len(), 1);
    assert!(knight.file("front.png").exists());
}

// Pictures

#[test]
fn added_pictures_are_kept_byte_for_byte_and_once() {
    let knight = Knight::new();
    let stored = knight.save_simple("Knight");
    let back = knight.file("back.png");
    let input = json!([{ "label": "my model", "file": back, "kind": "own_model" }]);
    let added = add(&knight, &stored, input.clone());
    assert_eq!(added.project.areas, stored.project.areas);
    let own = added.project.find_picture("my model").unwrap();
    assert_eq!(own.kind, PictureKind::OwnModel);
    let folder = knight
        .projects()
        .join(&files_in(&knight.projects())[0])
        .join("pictures");
    let copy = folder.join(&own.file);
    assert_eq!(fs::read(&copy).unwrap(), fs::read(&back).unwrap());
    assert!(matches!(&added.open_pictures()[..], [_, (_, Ok(None))]));

    // Adding it again repairs a damaged copy.
    fs::write(&copy, "x").unwrap();
    assert!(added.open_pictures()[1].1.is_err());
    let again = add(&knight, &added, input);
    assert_eq!(again.project.pictures.len(), 2);
    assert!(again.open_pictures()[1].1.is_ok());
}

#[test]
fn a_picture_in_use_stays_and_an_unused_copy_goes() {
    let knight = Knight::new();
    let stored = knight.save();
    let progress = common::picture(knight.dir.path(), "progress.png", (30, 30), &[]);
    let input = json!([{ "label": "day 1", "file": progress, "kind": "progress" }]);
    let added = add(&knight, &stored, input);
    let mut project = added.project.clone();
    let error = project.remove_picture("back").unwrap_err();
    assert!(
        error.contains("pack") && error.contains("project_replan"),
        "{error}"
    );
    assert!(
        project
            .remove_picture("side")
            .unwrap_err()
            .contains("front, back, day 1")
    );
    project.remove_picture("Day 1").unwrap();
    let removed = knight
        .store
        .save_change(&added, project, &Pictures::default())
        .unwrap();
    assert_eq!(removed.project.pictures.len(), 2);
    let folder = knight
        .projects()
        .join(&files_in(&knight.projects())[0])
        .join("pictures");
    assert_eq!(files_in(&folder).len(), 3, "for taking the change back");
    set_note(&knight, &removed, "new").unwrap();
    assert_eq!(files_in(&folder).len(), 2);
}

#[test]
fn areas_follow_a_new_label() {
    let knight = Knight::new();
    let stored = knight.save();
    let mut project = stored.project.clone();
    project
        .relabel_picture("back", Some(" rear "), None)
        .unwrap();
    project
        .relabel_picture("front", None, Some(PictureKind::OwnModel))
        .unwrap();
    assert_eq!(
        area(&project, "pack").input.picture.as_deref(),
        Some("rear")
    );
    assert_eq!(
        project.find_picture("front").unwrap().kind,
        PictureKind::OwnModel
    );
    assert!(
        project
            .relabel_picture("rear", Some("FRONT"), None)
            .is_err()
    );
    assert!(project.relabel_picture("rear", Some(""), None).is_err());
    assert!(project.relabel_picture("rear", None, None).is_err());
    project.relabel_picture("rear", Some("Rear"), None).unwrap();
    let saved = knight
        .store
        .save_change(&stored, project, &Pictures::default())
        .unwrap();
    assert!(saved.open_pictures().iter().all(|(_, p)| p.is_ok()));
}

// Shopping

fn bought(list: &ProjectShopping) -> [Vec<(String, Vec<String>)>; 2] {
    [&list.needed, &list.optional].map(|wants| {
        let reasons = |w: &paint_core::projects::ProjectWant| {
            let steps = w.needed_for.iter();
            steps
                .map(|(project, at)| format!("{project}: {at}"))
                .collect()
        };
        wants
            .iter()
            .map(|w| (w.paint.code.clone(), reasons(w)))
            .collect()
    })
}

/// Saves a project whose only step uses a paint.
fn uses(knight: &Knight, name: &str, code: &str, optional: bool) -> Stored {
    let mut own = knight.paints.clone();
    own.iter_mut()
        .filter(|p| p.code == code)
        .for_each(|p| p.owned = true);
    let other = Knight {
        dir: tempfile::tempdir().unwrap(),
        paints: own,
        store: knight.store.clone(),
    };
    fs::copy(knight.file("front.png"), other.file("front.png")).unwrap();
    let area = json!({ "name": "coat", "paint": { "code": code }, "steps": ["base"] });
    let request = other.request(
        json!([{ "label": "front", "file": other.file("front.png") }]),
        json!([area]),
    );
    let mut project = other.project(name, &request);
    project.areas[0].steps[0].optional = optional;
    knight
        .store
        .save_new(project, &Pictures::default(), None)
        .unwrap()
}

#[test]
fn one_list_names_each_paint_once_for_all_projects() {
    let mut knight = Knight::new();
    let (red, green) = ("72.010", "72.029");
    uses(&knight, "Orc", red, true);
    let first = uses(&knight, "Knight", red, false);
    uses(&knight, "Elf", green, true);
    uses(&knight, "Dwarf", "72.001", false);
    let shop = |knight: &Knight, names: &[&str]| {
        let names: Vec<_> = names.iter().map(|n| (*n).to_owned()).collect();
        knight.store.shopping(&names, &knight.paints).unwrap()
    };
    let all = shop(&knight, &[]);
    let [needed, optional] = bought(&all);
    assert_eq!((needed.len(), optional.len(), all.projects), (1, 1, 4));
    assert_eq!(needed[0].0, red);
    let mut reasons = needed[0].1.clone();
    reasons.sort();
    assert_eq!(reasons, ["Knight: coat base", "Orc: coat base"]);
    assert_eq!(optional[0], (green.into(), vec!["Elf: coat base".into()]));

    // Finished projects count only when they are named, and done steps never.
    let mut project = first.project.clone();
    project.finished = true;
    let finished = knight
        .store
        .save_change(&first, project, &Pictures::default())
        .unwrap();
    let [needed, optional] = bought(&shop(&knight, &[]));
    assert!(needed.is_empty());
    assert_eq!(optional.len(), 2);
    assert_eq!(bought(&shop(&knight, &["knight"]))[0].len(), 1);
    assert_eq!(shop(&knight, &["knight", "Knight"]).projects, 1);
    mark_done(&knight, &finished, "coat");
    assert!(bought(&shop(&knight, &["knight"]))[0].is_empty());
    assert!(
        knight
            .store
            .shopping(&["ghost".into()], &knight.paints)
            .is_err()
    );

    // A paint bought since is not listed, and one given away is.
    let own = |paints: &mut Vec<ResolvedPaint>, code: &str, owned: bool| {
        paints
            .iter_mut()
            .filter(|p| p.code == code)
            .for_each(|p| p.owned = owned);
    };
    own(&mut knight.paints, green, true);
    own(&mut knight.paints, "72.001", false);
    let [needed, optional] = bought(&shop(&knight, &[]));
    assert_eq!(
        needed[0],
        ("72.001".into(), vec!["Dwarf: coat base".into()])
    );
    assert_eq!(optional.len(), 1);
}

#[test]
fn a_done_step_of_an_area_stays_when_the_file_is_read_again() {
    let knight = Knight::new();
    let stored = mark_done(&knight, &knight.save(), "cloak");
    let again = knight.store.find("Knight").unwrap();
    assert_eq!(again.project, stored.project);
    let cloak = area(&again.project, "cloak");
    assert!(cloak.steps.iter().all(|s| s.done) && cloak.steps[0].step == Step::Shadow);
}

// Worth a swatch

#[test]
fn only_mixed_paints_of_open_steps_with_a_catalogue_colour_are_worth_a_swatch() {
    let mut knight = Knight::new();
    let stored = knight.save();
    let worth = |knight: &Knight| {
        let worth = knight.store.worth_a_swatch(&knight.paints).unwrap();
        let of = |w: &paint_core::projects::ProjectWant| (w.paint.code.clone(), w.needed_for.len());
        worth.iter().map(of).collect::<Vec<_>>()
    };
    // In the recipe in use, and not in the alternatives.
    let expected = |project: &paint_core::project::Project| {
        let areas = project.areas.iter().flat_map(|a| &a.steps);
        let mut all: Vec<(String, usize)> = Vec::new();
        for step in areas.filter(|s| !s.done && s.advice != Advice::Buy) {
            for part in step.recipe.iter().flat_map(|r| &r.ingredients) {
                match all.iter_mut().find(|(code, _)| *code == part.paint.code) {
                    Some((_, count)) => *count += 1,
                    None => all.push((part.paint.code.clone(), 1)),
                }
            }
        }
        all.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        all
    };
    let all = worth(&knight);
    assert!(all.len() > 1);
    assert_eq!(all, expected(&stored.project));

    let first = all[0].0.clone();
    let set = |knight: &mut Knight, change: &dyn Fn(&mut ResolvedPaint)| {
        let mut own = knight.paints.iter_mut();
        change(own.find(|p| p.code == first).unwrap());
    };
    for used in [ColourUsed::Photo, ColourUsed::Measured] {
        set(&mut knight, &|p| p.colour_used = Some(used));
        assert_eq!(worth(&knight), all[1..], "{used:?}");
    }
    set(&mut knight, &|p| p.colour_used = Some(ColourUsed::Chart));
    set(&mut knight, &|p| p.owned = false);
    assert_eq!(worth(&knight), all[1..]);
    set(&mut knight, &|p| p.owned = true);

    let done = mark_done(&knight, &stored, "cloak");
    assert_eq!(worth(&knight), expected(&done.project));
    assert_ne!(worth(&knight), all);

    // One that cannot be read does not hide the others.
    let damaged = knight.projects().join("damaged");
    fs::create_dir(&damaged).unwrap();
    fs::write(damaged.join("project.json"), "{").unwrap();
    assert_eq!(worth(&knight), expected(&done.project));

    let mut finished = done.project.clone();
    finished.finished = true;
    let saved = knight
        .store
        .save_change(&done, finished, &Pictures::default());
    saved.unwrap();
    assert_eq!(worth(&knight), []);
}

// Measured mixes

/// The shelf of the knight with a measured mix.
fn taught(parts: &[(String, u8)], colour: Lab) -> Vec<ResolvedPaint> {
    let codes = [&SHELF[..], &["72.040", "72.045"]].concat();
    let parts = parts.iter().map(|(code, drops)| (code.as_str(), *drops));
    let (_dir, store) = store_with_mixes(&codes, &[(parts.collect(), colour)]);
    store.paints().unwrap()
}

#[test]
fn an_open_step_shows_the_real_colour_of_its_mix() {
    let knight = Knight::new();
    let stored = knight.save();
    let view = |project: &Project, paints: &[ResolvedPaint]| {
        project.view(&KubelkaMunk, &Shelf::new(paints), &[])
    };
    let before = view(&stored.project, &knight.paints);
    let steps = before.plan.areas.iter().flat_map(|a| &a.steps);
    let two = |s: &&paint_core::plan::PlanStep| {
        let recipe = s.result.recommended.as_ref();
        let is_near = s.result.verdict != Some(Verdict::OutOfReach);
        is_near && recipe.is_some_and(|r| r.ingredients.len() == 2)
    };
    let step = steps.clone().find(two).unwrap();
    let old = step.result.recommended.clone().unwrap();
    let parts: Vec<_> = (old.ingredients.iter())
        .map(|i| (i.paint.code.clone(), i.drops))
        .collect();
    let is_it = |recipe: &Recipe| {
        let codes = recipe.ingredients.iter();
        codes
            .map(|i| (i.paint.code.clone(), i.drops))
            .eq(parts.iter().cloned())
    };
    let recipe = |project: &Project, paints: &[ResolvedPaint]| {
        let view = view(project, paints);
        let steps = view.plan.areas.iter().flat_map(|a| &a.steps);
        let mut results = steps.map(|s| s.result.clone());
        let found = results.find(|r| r.recommended.as_ref().is_some_and(is_it));
        (found.unwrap(), view.shelf_changes)
    };

    // Lighter than calculated. The program cannot know it from the saved step.
    let real = Lab::new(old.predicted.l + 16.0, old.predicted.a, old.predicted.b);
    let paints = taught(&parts, real);
    let (now, changes) = recipe(&stored.project, &paints);
    let shown = now.recommended.as_ref().unwrap();
    assert!(shown.is_measured() && delta_e(shown.predicted, real) < 0.5);
    let aim = now.target.lab().unwrap();
    assert!((shown.delta_e - delta_e(aim, shown.predicted)).abs() < 0.01);
    assert_eq!(now.verdict, Some(Verdict::of(shown.delta_e)));
    assert_ne!(now.verdict, step.result.verdict);
    assert_ne!(now.advice, step.result.advice);
    assert!(now.difference.is_some());
    assert!(matches!(changes[..], [(_, ShelfChange::ColourMoved(by)), ..] if by > 2.0));

    // Nothing is written, and a painted step stays as it was.
    assert_eq!(knight.store.find("Knight").unwrap().project, stored.project);
    let mut done = stored.project.clone();
    for area in &stored.project.areas {
        let whole = StepRef::area(&area.input.name, None);
        done.mark(&whole, true, &Shelf::new(&knight.paints))
            .unwrap();
    }
    let (now, changes) = recipe(&done, &paints);
    assert_eq!(now.recommended.unwrap().predicted, old.predicted);
    assert!(changes.is_empty());

    // Other drops of the same paints were measured: the step stays, and something new is offered.
    let other: Vec<_> = [(0, 1), (1, 4)]
        .map(|(part, drops): (usize, u8)| (parts[part].0.clone(), drops))
        .to_vec();
    let paints = taught(&other, Lab::new(real.l - 30.0, real.a, real.b));
    let (now, changes) = recipe(&stored.project, &paints);
    let shown = now.recommended.unwrap();
    assert!(!shown.is_measured());
    assert_eq!(shown.predicted, old.predicted);
    assert!(
        matches!(changes[..], [(_, ShelfChange::ColourMoved(_)), ..]),
        "{changes:?}"
    );
}

#[test]
fn a_new_plan_uses_a_measured_mix() {
    let mut knight = Knight::new();
    let before = knight.project("Knight", &knight.simple());
    let recipe = before.areas[0].steps.iter().find_map(|s| {
        let recipe = s.recipe.as_ref()?;
        (recipe.ingredients.len() > 1).then_some(recipe)
    });
    let parts: Vec<_> = (recipe.unwrap().ingredients.iter())
        .map(|i| (i.paint.code.clone(), i.drops))
        .collect();
    knight.paints = taught(&parts, Lab::new(90.0, 5.0, 60.0));
    assert_ne!(knight.project("Knight", &knight.simple()), before);
}

/// The mixes of the projects with these paints: codes with drops, and how many steps use each.
fn mixes(knight: &Knight, paints: &[ResolvedPaint]) -> Vec<(Vec<(String, u8)>, usize)> {
    let mixes = knight.store.mixes(paints).unwrap();
    let of = |m: &ProjectMix| {
        let parts = m.ingredients.iter();
        let parts = parts.map(|i| (i.paint.code.clone(), i.drops)).collect();
        (parts, m.needed_for.len())
    };
    mixes.iter().map(of).collect()
}

#[test]
fn each_mix_of_the_open_steps_is_there_once() {
    let knight = Knight::new();
    let stored = knight.save();
    let all = mixes(&knight, &knight.paints);
    assert!(all.len() > 1);
    let steps = stored.project.areas.iter().flat_map(|a| &a.steps);
    let used = steps.filter(|s| s.advice != Advice::Buy);
    let used = used.filter_map(|s| s.recipe.as_ref());
    let used = used.filter(|r| r.ingredients.len() > 1).count();
    assert_eq!(all.iter().map(|(_, steps)| steps).sum::<usize>(), used);

    // The same areas in a second project add steps, and no mixes.
    let request = knight.request(
        knight.front_and_back(),
        json!([common::knight::on("front", "cape", CLOAK)]),
    );
    knight.save_as("Another", &request).unwrap();
    let both = mixes(&knight, &knight.paints);
    assert_eq!(both.len(), all.len());
    assert!(both.iter().map(|(_, steps)| steps).sum::<usize>() > used);

    mark_done(&knight, &stored, "cloak");
    let count = |all: &[(Vec<(String, u8)>, usize)]| all.iter().map(|(_, s)| s).sum::<usize>();
    assert!(count(&mixes(&knight, &knight.paints)) < count(&both));

    let missing = all[0].0[0].0.clone();
    let mut paints = knight.paints.clone();
    for paint in paints.iter_mut().filter(|p| p.code == missing) {
        paint.owned = false;
    }
    let left = mixes(&knight, &paints);
    let has = |(parts, _): &(Vec<(String, u8)>, usize)| parts.iter().any(|(c, _)| *c == missing);
    assert!(!left.iter().any(has));

    for stored in knight.store.list().unwrap().projects {
        let mut finished = stored.project.clone();
        finished.finished = true;
        let saved = (knight.store).save_change(&stored, finished, &Pictures::default());
        saved.unwrap();
    }
    assert!(mixes(&knight, &knight.paints).is_empty());
}

#[test]
fn the_nearest_mix_that_is_not_measured_is_proposed() {
    let knight = Knight::new();
    knight.save();
    let all = knight.store.mixes(&knight.paints).unwrap();
    let first = ProjectMix::proposed(&all).unwrap();
    assert!(all.iter().all(|m| m.distance >= all[first].distance));
    let parts = all[first].ingredients.iter();
    let parts: Vec<_> = parts.map(|i| (i.paint.code.clone(), i.drops)).collect();
    let paints = taught(&parts, all[first].predicted);
    let after = knight.store.mixes(&paints).unwrap();
    assert!(after[first].measured);
    let next = ProjectMix::proposed(&after).unwrap();
    assert_ne!(next, first);

    let mut equal = all.clone();
    for mix in &mut equal {
        mix.distance = 1.0;
    }
    assert_eq!(ProjectMix::proposed(&equal), Some(0));
    for mix in &mut equal {
        mix.measured = true;
    }
    assert_eq!(ProjectMix::proposed(&equal), None);
}
