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
use paint_desktop::{
    memory::{MemoryFile, Remember},
    work::{Ask, PictureSize, Told, Work},
};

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
        if let Some(told) = work.next() {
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
    files.extend(
        fs::read_dir(format!("{src}/views"))
            .unwrap()
            .map(|f| f.unwrap().path()),
    );
    for file in files {
        let code = fs::read_to_string(&file).unwrap();
        for call in calls {
            assert!(!code.contains(call), "{call} in {}", file.display());
        }
    }
}
