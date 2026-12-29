mod common;

use std::{
    fs,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use common::*;
use paint_core::{
    edit::{Did, NoteInput, ProjectEdit},
    message::Problem,
    plan::Step,
    project::{StepAt, StepRef},
    projects::{DataError, Stored},
};
use paint_desktop::{
    memory::{MemoryFile, Remember},
    work::{Ask, Change, Changed, Outcome, PictureSize, ProjectChange, Told, Touched, Work},
};
use serde_json::json;

fn begin(data: &Path) -> (Work, Arc<AtomicUsize>) {
    let woken = Arc::new(AtomicUsize::new(0));
    let count = woken.clone();
    let wake = Arc::new(move || {
        count.fetch_add(1, Ordering::SeqCst);
    });
    (Work::start(data, wake), woken)
}

fn next(work: &Work) -> Told {
    let start = Instant::now();
    loop {
        // The comparison with the shelf has its own thread, so it comes at any time.
        if let Some(told) = work.next().filter(|t| !matches!(t, Told::Compared(..))) {
            return told;
        }
        assert!(start.elapsed() < Duration::from_secs(8), "no answer");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn answers_come_in_order_and_each_wakes_the_window() {
    let knight = knight();
    let folder = knight.save().folder();
    let (work, woken) = begin(&data(&knight));
    work.ask(Ask::Project(folder.clone()));
    work.ask(Ask::Projects);
    let Told::Project(name, Ok(Some(loaded))) = next(&work) else {
        panic!("not the project");
    };
    assert_eq!(name, folder);
    assert_eq!(loaded.view.name, "Knight");
    assert!(matches!(next(&work), Told::Projects(Ok(list)) if list.projects.len() == 1));
    assert_eq!(woken.load(Ordering::SeqCst), 2);
}

#[test]
fn a_failure_is_told_and_the_next_call_still_works() {
    let knight = knight();
    let folder = knight.save().folder();
    let file = data(&knight).join("shelf.json");
    let good = fs::read(&file).unwrap();
    fs::write(&file, "{ not json").unwrap();
    let (work, _) = begin(&data(&knight));
    work.ask(Ask::Project(folder));
    let Told::Project(_, Err(error)) = next(&work) else {
        panic!("not a failure");
    };
    assert!(error.to_string().contains("shelf.json"));
    fs::write(&file, good).unwrap();
    work.ask(Ask::Again);
    assert!(matches!(next(&work), Told::Project(_, Ok(Some(_)))));
}

#[test]
fn changes_by_others_are_noticed_without_asking() {
    let knight = knight();
    let stored = knight.save();
    let (work, _) = begin(&data(&knight));
    work.ask(Ask::Project(stored.folder()));
    next(&work);
    change(&knight, &stored, |p| p.name = "Paladin".into());
    assert!(matches!(next(&work), Told::Project(_, Ok(Some(l))) if l.view.name == "Paladin"));
}

#[test]
fn pictures_are_reduced_and_large_ones_come_first() {
    let knight = knight();
    let photo = image::RgbImage::from_pixel(3000, 1500, image::Rgb([90, 90, 90]));
    photo.save(knight.file("front.png")).unwrap();
    let stored = Arc::new(knight.save_simple("Large"));
    let picture = &stored.project.pictures[0];
    let (work, _) = begin(&data(&knight));
    for _ in 0..3 {
        work.ask_picture(&stored, picture, PictureSize::Small);
    }
    work.ask_picture(&stored, picture, PictureSize::Large);
    let mut order = Vec::new();
    for _ in 0..4 {
        let Told::Picture((_, size), Ok(picture)) = next(&work) else {
            panic!("no picture");
        };
        let longest = match size {
            PictureSize::Large => 2048,
            PictureSize::Small => 360,
        };
        assert_eq!(picture.dimensions(), (longest, longest / 2));
        order.push(size);
    }
    // The first small one may have been started already.
    assert!(order[..2].contains(&PictureSize::Large), "{order:?}");
}

#[test]
fn finishing_saves_what_was_asked_for() {
    let dir = tempfile::tempdir().unwrap();
    let (mut work, _) = begin(dir.path());
    work.ask(Ask::Remember(Remember::Language("ru".into())));
    work.finish();
    let (memory, problem) = MemoryFile::new(dir.path()).load();
    assert_eq!(memory.language.as_deref(), Some("ru"));
    assert_eq!(problem, None);
}

fn step(area: &str, step: Step) -> StepRef {
    StepRef {
        area: area.into(),
        step: Some(step),
    }
}

/// Marks a step as the app does.
fn marking(seen: &Arc<Stored>, area: &str) -> ProjectChange {
    let at = StepAt {
        area: area.into(),
        step: Step::Base,
    };
    ProjectChange {
        seen: seen.clone(),
        touches: vec![Touched::Step(at)],
        change: Change::Edit(Box::new(ProjectEdit {
            done: vec![step(area, Step::Base)],
            ..Default::default()
        })),
    }
}

fn surface(seen: &Arc<Stored>, area: &str) -> ProjectChange {
    let change = json!({ "areas": [{ "name": area, "surface": "textured", "steps": null }] });
    ProjectChange {
        seen: seen.clone(),
        touches: vec![Touched::Area(area.into())],
        change: Change::Plan(Box::new(core::knight::replan_from(change))),
    }
}

/// The answer to a change, without what is read again beside it.
fn changed(work: &Work) -> (u64, Outcome<Box<Changed>>) {
    loop {
        if let Told::Changed(number, outcome) = next(work) {
            return (number, outcome);
        }
    }
}

fn is_refused(outcome: &Outcome<Box<Changed>>) -> bool {
    let error = outcome.as_ref().unwrap_err();
    matches!(&**error, DataError::Request(Problem::ProjectChanged(name)) if name == "Knight")
}

fn is_done(stored: &Stored, area: &str) -> bool {
    core::knight::step(&stored.project, area, Step::Base).done
}

#[test]
fn a_change_is_applied_to_the_newest_state() {
    let knight = knight();
    let seen = Arc::new(knight.save());
    let (work, _) = begin(&data(&knight));
    // Someone else changes other parts of the project after the app has read it.
    change(&knight, &seen, |p| {
        p.note = Some("By the agent".into());
        p.areas[1].steps[1].done = true;
    });
    work.ask(Ask::Change(1, marking(&seen, "cloak")));
    work.ask(Ask::Change(2, surface(&seen, "belt")));
    let (number, outcome) = changed(&work);
    let first = outcome.unwrap();
    assert_eq!(number, 1);
    assert!(matches!(&first.did[..], [Did::Marked { done: true, .. }]));
    assert_eq!(first.loaded.view.progress.done, 2);
    let (number, outcome) = changed(&work);
    assert_eq!(number, 2);
    assert!(matches!(&outcome.unwrap().did[..], [Did::AreaChanged(a), ..] if a == "belt"));
    let now = knight.store.find("Knight").unwrap();
    assert_eq!(now.project.note.as_deref(), Some("By the agent"));
    assert!(is_done(&now, "cloak") && is_done(&now, "armour"));
}

#[test]
fn a_change_is_refused_if_someone_else_changed_the_same() {
    let knight = knight();
    let seen = Arc::new(knight.save());
    let (work, _) = begin(&data(&knight));
    let others = change(&knight, &seen, |p| {
        p.areas[0].steps[1].recipe.as_mut().unwrap().ingredients[0].drops += 1;
        p.areas[2].input.outlines[0][0] = vec![0.51, 0.91];
        p.note = Some("By the agent".into());
    });
    let note = NoteInput {
        area: None,
        text: "Mine".into(),
    };
    let note = ProjectChange {
        seen: seen.clone(),
        touches: vec![Touched::Note],
        change: Change::Edit(Box::new(ProjectEdit {
            notes: vec![note],
            ..Default::default()
        })),
    };
    let same = [marking(&seen, "cloak"), surface(&seen, "belt"), note];
    for (number, change) in (1..).zip(same) {
        work.ask(Ask::Change(number, change));
        assert!(is_refused(&changed(&work).1), "{number}");
    }
    assert_eq!(
        knight.store.find("Knight").unwrap().revision,
        others.revision
    );
    // The same change on what is seen now is saved.
    work.ask(Ask::Change(4, marking(&Arc::new(others), "cloak")));
    assert!(changed(&work).1.is_ok());
}

#[test]
fn a_new_area_needs_a_name_that_is_still_free() {
    let knight = knight();
    let seen = Arc::new(knight.save());
    let (work, _) = begin(&data(&knight));
    let area = json!({ "name": "boots", "picture": "front",
        "outlines": [core::outline(core::knight::BELT)] });
    let adding = |seen: &Arc<Stored>, name: &str| {
        let mut area = area.clone();
        area["name"] = json!(name);
        ProjectChange {
            seen: seen.clone(),
            touches: vec![Touched::Area(name.into())],
            change: Change::Plan(Box::new(core::knight::replan_from(
                json!({ "areas": [area] }),
            ))),
        }
    };
    work.ask(Ask::Change(1, adding(&seen, "boots")));
    let added = changed(&work).1.unwrap();
    assert!(matches!(&added.did[..], [Did::AreaAdded(a)] if a == "boots"));
    work.ask(Ask::Change(2, adding(&seen, "boots")));
    assert!(is_refused(&changed(&work).1));
}

#[test]
fn a_change_that_is_not_possible_changes_nothing() {
    let knight = knight();
    let seen = Arc::new(knight.save());
    let (work, _) = begin(&data(&knight));
    work.ask(Ask::Project(seen.folder()));
    work.ask(Ask::Change(1, {
        let mut change = marking(&seen, "cloak");
        change.change = Change::Edit(Box::new(ProjectEdit {
            done: vec![step("cloak", Step::Base), step("nose", Step::Base)],
            ..Default::default()
        }));
        change
    }));
    // What is there now is shown again before the refusal, so that the next attempt starts from it.
    for _ in ["when it was opened", "again"] {
        assert!(matches!(next(&work), Told::Project(_, Ok(Some(_)))));
    }
    assert!(changed(&work).1.is_err());
    assert_eq!(knight.store.find("Knight").unwrap().revision, seen.revision);
    // Saving fails too without a folder to write to.
    fs::remove_dir_all(knight.projects()).unwrap();
    work.ask(Ask::Change(2, marking(&seen, "cloak")));
    assert!(is_refused(&changed(&work).1));
}

#[test]
fn a_change_is_taken_back_unless_another_one_followed() {
    let knight = knight();
    let seen = Arc::new(knight.save());
    let (work, _) = begin(&data(&knight));
    work.ask(Ask::Change(1, marking(&seen, "cloak")));
    let done = changed(&work).1.unwrap().loaded.stored;
    work.ask(Ask::Undo(2, done.clone()));
    let (number, outcome) = changed(&work);
    let undone = outcome.unwrap();
    assert_eq!((number, undone.undone), (2, true));
    assert_eq!(undone.loaded.stored.revision, seen.revision);
    work.ask(Ask::Undo(3, done));
    assert!(is_refused(&changed(&work).1));
}

#[test]
fn the_window_never_calls_the_core_itself() {
    let src = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
    let calls = [
        "ProjectStore",
        "ShelfStore",
        "KubelkaMunk",
        ".view(&",
        "open_picture(",
    ];
    let mut files: Vec<_> = ["lib.rs", "look.rs", "state.rs"]
        .map(|f| Path::new(src).join(f))
        .to_vec();
    for folder in ["views", "state"] {
        let inside = fs::read_dir(format!("{src}/{folder}")).unwrap();
        files.extend(inside.map(|f| f.unwrap().path()));
    }
    for file in files {
        let code = fs::read_to_string(&file).unwrap();
        let code = code.split("#[cfg(test)]").next().unwrap();
        for call in calls {
            assert!(!code.contains(call), "{call} in {}", file.display());
        }
    }
}
