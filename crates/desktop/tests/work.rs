mod common;
#[path = "../../core/tests/models/mod.rs"]
mod shapes;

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
    colour::Lab,
    edit::{Did, NoteInput, ProjectEdit},
    effects::{Effect, HowMuch},
    highlights::Reason,
    message::{ModelProblem, Problem},
    model::View,
    painting::Coat,
    plan::{Step, Tones},
    project::{StepAt, StepRef},
    projects::{DataError, Stored},
    stl::Model,
    strokes::Stroke,
    weathering::{Layer, Shows},
};
use paint_desktop::{
    memory::{MemoryFile, Remember},
    state::Brushing,
    work::{
        AreaLook, Ask, Change, Changed, DrawnKey, EffectAsk, EffectLook, HighlightAsk, Known,
        ListFor, ModelAsk, Outcome, PaintId, PictureSize, PlanAsk, ProjectChange, Replaced,
        SmallPictures, Told, Touched, Ways, Work,
    },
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
    // The comparison with the shelf may have woken it too.
    assert!(woken.load(Ordering::SeqCst) >= 2);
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
    for _ in 0..5 {
        let Told::Picture((_, size), Ok(picture)) = next(&work) else {
            panic!("no picture");
        };
        let longest = match size {
            PictureSize::Large => 2048,
            PictureSize::Small => 800,
        };
        assert_eq!(picture.dimensions(), (longest, longest / 2));
        order.push(size);
    }
    // The first small one may have been started already.
    assert!(order[..2].contains(&PictureSize::Large), "{order:?}");
}

/// The file is read once for both forms, and the small one is there first.
#[test]
fn a_large_picture_brings_its_small_form() {
    let knight = knight();
    let stored = Arc::new(knight.save_simple("Large"));
    let (work, _) = begin(&data(&knight));
    let picture = &stored.project.pictures[0];
    work.ask_picture(&stored, picture, PictureSize::Large);
    for expected in [PictureSize::Small, PictureSize::Large] {
        let Told::Picture((id, size), Ok(_)) = next(&work) else {
            panic!("no picture");
        };
        assert_eq!((id, size), (picture.id.clone(), expected));
    }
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
    StepRef::area(area, Some(step))
}

/// Marks a step as the app does.
fn marking(seen: &Arc<Stored>, area: &str) -> ProjectChange {
    let at = StepAt::area(area, Step::Base);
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
    let mut files: Vec<_> = ["lib.rs", "state.rs"]
        .map(|f| Path::new(src).join(f))
        .to_vec();
    for folder in ["look", "views", "state"] {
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

/// Opens this model, and returns it with a view of its front.
fn open_model(work: &Work, number: u64, folder: &Path) -> (Arc<Model>, View) {
    work.model(ModelAsk::Open {
        number,
        folder: folder.to_owned(),
        files: None,
    });
    let mut read = Vec::new();
    loop {
        match next(work) {
            Told::ModelRead(now, count, _) if now == number => read.push(count),
            Told::ModelOpened(now, model) if now == number => {
                let model = model.unwrap();
                assert!(!read.is_empty() && read.is_sorted(), "{read:?}");
                let view = View::new(folder.to_owned(), &model);
                return (model, view);
            }
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn of_several_waiting_turns_only_the_last_is_drawn() {
    let knight = knight();
    let folder = shapes::folder_with(&shapes::cube_on_plate());
    let (work, _) = begin(&data(&knight));
    let (_, mut view) = open_model(&work, 1, folder.path());
    let mut last = view.clone();
    for step in 0..40 {
        view.turn[0] = f64::from(step);
        last = view.clone();
        work.model(ModelAsk::Draw(view.clone()));
    }
    let mut drawn = Vec::new();
    loop {
        let Told::ModelDrawn(1, view, picture, is_sharp) = next(&work) else {
            panic!("not drawn");
        };
        let side = picture.width().max(picture.height());
        assert_eq!(is_sharp, side > 1000, "coarse while it turns, {side}");
        drawn.push((view, is_sharp));
        if is_sharp {
            break;
        }
    }
    assert!(drawn.len() < 20, "{} of 40 were drawn", drawn.len());
    // The last one is drawn coarsely, and sharply as soon as the model rests.
    let end = &drawn[drawn.len() - 2..];
    assert_eq!(end, [(last.clone(), false), (last, true)]);
    thread::sleep(Duration::from_millis(200));
    assert!(work.next().is_none(), "it is drawn sharply only once");
}

#[test]
fn a_view_is_taken_while_the_model_turns() {
    let knight = knight();
    let folder = shapes::folder_with(&shapes::cube_on_plate());
    let (work, _) = begin(&data(&knight));
    let (model, view) = open_model(&work, 1, folder.path());
    let mut turned = view.clone();
    turned.turn = [45.0, 0.0];
    work.model(ModelAsk::Take(7, view.clone()));
    work.model(ModelAsk::Draw(turned));
    let drawn = loop {
        match next(&work) {
            Told::ViewTaken(number, drawn, small) => {
                assert_eq!(number, 7);
                assert!(small.width().max(small.height()) <= 800);
                break drawn;
            }
            Told::ModelDrawn(..) => {}
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(drawn.picture.id, model.picture(&view).picture.id);
}

#[test]
fn reading_stops_when_the_model_is_no_longer_wanted() {
    let knight = knight();
    let folder = shapes::folder_with(&shapes::cube_on_plate());
    let (work, _) = begin(&data(&knight));
    let open = |number| {
        work.model(ModelAsk::Open {
            number,
            folder: folder.path().to_owned(),
            files: None,
        });
    };
    for number in 1..=5 {
        open(number);
    }
    let mut finished = Vec::new();
    while finished.last() != Some(&5) {
        if let Told::ModelOpened(number, _) = next(&work) {
            finished.push(number);
        }
    }
    assert!(finished.len() < 5, "{finished:?}");
    open(6);
    work.model(ModelAsk::Close);
    thread::sleep(Duration::from_millis(300));
    while let Some(told) = work.next() {
        assert!(!matches!(told, Told::ModelDrawn(..)), "{told:?}");
    }
}

#[test]
fn a_closed_model_is_released() {
    let knight = knight();
    let folder = shapes::folder_with(&shapes::cube_on_plate());
    let (work, _) = begin(&data(&knight));
    let (model, view) = open_model(&work, 1, folder.path());
    let own = model;
    let model = Arc::downgrade(&own);
    drop(own);
    assert!(model.upgrade().is_some());
    work.model(ModelAsk::Close);
    let start = Instant::now();
    while model.upgrade().is_some() {
        assert!(start.elapsed() < Duration::from_secs(8), "it is kept");
        thread::sleep(Duration::from_millis(5));
    }
    work.model(ModelAsk::Draw(view));
    thread::sleep(Duration::from_millis(100));
    assert!(work.next().is_none());

    work.model(ModelAsk::Open {
        number: 2,
        folder: folder.path().join("gone"),
        files: None,
    });
    let Told::ModelOpened(2, Err(problem)) = next(&work) else {
        panic!("not a problem");
    };
    assert!(matches!(problem, ModelProblem::Folder { .. }));
}

#[test]
fn a_copied_picture_becomes_a_file() {
    use image::{ImageFormat, Rgba, RgbaImage};
    let knight = knight();
    let folder = tempfile::tempdir().unwrap();
    let (mut work, _) = begin(&data(&knight));
    let bytes = |picture: image::DynamicImage, format| {
        let mut bytes = std::io::Cursor::new(Vec::new());
        picture.write_to(&mut bytes, format).unwrap();
        bytes.into_inner()
    };
    let half_clear = RgbaImage::from_fn(8, 8, |x, y| Rgba([x as u8 * 30, y as u8 * 30, 99, 128]));
    let picture = image::DynamicImage::from(half_clear);
    let opaque = image::DynamicImage::from(picture.to_rgb8());
    let file = |name: &str| folder.path().join(name).join("Pasted picture.png");
    let mut kept = Vec::new();
    for (name, picture, format) in [
        ("png", &picture, ImageFormat::Png),
        ("webp", &picture, ImageFormat::WebP),
        ("jpeg", &opaque, ImageFormat::Jpeg),
        ("tiff", &picture, ImageFormat::Tiff),
        ("bmp", &opaque, ImageFormat::Bmp),
    ] {
        let bytes = bytes(picture.clone(), format);
        work.ask(Ask::Paste(file(name), bytes.clone()));
        work.ask(Ask::Paste(file(&format!("{name}-again")), bytes.clone()));
        kept.push((name, bytes));
    }
    work.ask(Ask::Paste(file("damaged"), b"BM no picture".to_vec()));
    work.finish();
    for (name, bytes) in kept {
        let written = fs::read(file(name)).unwrap();
        assert_eq!(written, fs::read(file(&format!("{name}-again"))).unwrap());
        if ["tiff", "bmp"].contains(&name) {
            assert_eq!(image::guess_format(&written).unwrap(), ImageFormat::Png);
            let read = image::load_from_memory(&written).unwrap();
            let same = if name == "tiff" { &picture } else { &opaque };
            assert_eq!(read.to_rgba8(), same.to_rgba8(), "{name}");
        } else {
            assert_eq!(written, bytes, "{name}");
        }
    }
    assert_eq!(fs::read(file("damaged")).unwrap(), b"BM no picture");
}

fn highlights_of(stored: &Arc<Stored>, number: u64, known: Known) -> HighlightAsk {
    HighlightAsk {
        number,
        stored: stored.clone(),
        area: AreaLook {
            picture: stored.project.pictures[0].clone(),
            outlines: vec![core::outline([0.1, 0.1, 0.9, 0.9])],
            others: Vec::new(),
            known,
            said: None,
            share: None,
            is_special: false,
        },
    }
}

/// What suits the area comes first, because its pictures take longer.
#[test]
fn only_the_newest_area_gets_pictures_of_its_highlights() {
    let knight = knight();
    let stored = Arc::new(knight.save_simple("Knight"));
    let (work, _) = begin(&data(&knight));
    let blue = Tones::plain(Lab::new(40.0, -5.0, -30.0));
    for number in 0..40 {
        work.highlights(highlights_of(&stored, number, Known::Given(blue)));
    }
    let mut suggested = Vec::new();
    let drawn = loop {
        match next(&work) {
            Told::Suggested(number, suggestion, tones) => {
                assert_eq!((suggestion.reason, tones), (Reason::NotKnown, Some(blue)));
                suggested.push(number);
            }
            Told::HighlightsDrawn(39, drawn) => break drawn,
            Told::HighlightsDrawn(..) => {}
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(suggested.last(), Some(&39));
    assert!(suggested.is_sorted());
    let (choices, pictures) = *drawn.unwrap();
    assert!(choices.not_visible.is_empty());
    assert!(
        pictures
            .iter()
            .all(|p| p.dimensions() == pictures[0].dimensions())
    );
    assert!(pictures[0] != pictures[1]);
}

#[test]
fn highlights_take_their_colour_from_the_picture_or_have_none() {
    let knight = knight();
    let stored = Arc::new(knight.save_simple("Knight"));
    let (work, _) = begin(&data(&knight));
    work.highlights(highlights_of(&stored, 1, Known::Outlined(None)));
    let Told::Suggested(1, _, Some(read)) = next(&work) else {
        panic!("no colour");
    };
    assert!(read.shadow.is_some() && read.highlight.is_some());
    assert!(matches!(next(&work), Told::HighlightsDrawn(1, Some(_))));
    work.highlights(highlights_of(&stored, 2, Known::Nothing));
    assert!(matches!(next(&work), Told::Suggested(2, _, None)));
    assert!(matches!(next(&work), Told::HighlightsDrawn(2, None)));
}

fn brown(effect: Effect) -> Layer {
    Layer {
        effect,
        how_much: HowMuch::Some,
        colour: Lab::new(25.0, 20.0, 25.0),
        second: None,
        shows: vec![Shows::Yes],
        strokes: None,
    }
}

fn effects_of(stored: &Arc<Stored>, number: u64, wanted: SmallPictures) -> EffectAsk {
    let blue = Tones::plain(Lab::new(60.0, -5.0, -30.0));
    EffectAsk {
        number,
        stored: stored.clone(),
        look: EffectLook {
            picture: stored.project.pictures[0].clone(),
            coats: vec![Coat::new(blue, &[core::outline([0.0, 0.0, 1.0, 1.0])])],
            wanted,
        },
    }
}

#[test]
fn effects_come_in_small_pictures_and_only_the_newest() {
    let knight = knight();
    let stored = Arc::new(knight.save_simple("Knight"));
    let (work, _) = begin(&data(&knight));
    for number in 0..20 {
        let wanted = SmallPictures::Amounts(brown(Effect::Mud));
        work.effects(effects_of(&stored, number, wanted));
    }
    let each = [Effect::Chips, Effect::Mud].map(brown).to_vec();
    work.effects(effects_of(&stored, 20, SmallPictures::Each(each)));
    let mut count = 0;
    let drawn = loop {
        match next(&work) {
            Told::EffectsDrawn(20, drawn) => break drawn,
            Told::EffectsDrawn(..) => count += 1,
            other => panic!("{other:?}"),
        }
    };
    assert!(count < 20, "all were drawn");
    assert_eq!(drawn.len(), 2);
    assert!(drawn[0].is_some() && drawn[0] != drawn[1]);
}

#[test]
fn a_picture_is_drawn_with_its_effects() {
    let knight = knight();
    let stored = Arc::new(knight.save_simple("Knight"));
    let (work, _) = begin(&data(&knight));
    let picture = stored.project.pictures[0].clone();
    let look = effects_of(&stored, 0, SmallPictures::Each(Vec::new())).look;
    let mut key = DrawnKey {
        picture: picture.id.clone(),
        is_grey: false,
        coats: look.coats,
        layers: Vec::new(),
        above: picture.above(),
    };
    let draw = |key: &DrawnKey| {
        work.ask_drawn(&stored, vec![(picture.clone(), key.clone())]);
        match next(&work) {
            Told::Drawn(own, Ok(drawn)) if own == *key => drawn,
            other => panic!("{other:?}"),
        }
    };
    let clean = draw(&key);
    let line = Stroke::line(&[[0.2, 0.3], [0.2, 0.7]], 0.1, false).unwrap();
    key.layers = vec![Layer {
        strokes: Some(vec![line]),
        ..brown(Effect::Mud)
    }];
    let muddy = draw(&key);
    let (width, _) = clean.dimensions();
    let changed = clean.enumerate_pixels();
    let changed = changed.filter(|(x, y, p)| muddy.get_pixel(*x, *y) != *p);
    let changed: Vec<_> = changed.map(|(x, ..)| x).collect();
    assert!(!changed.is_empty());
    assert!(changed.iter().all(|x| *x < width / 2));
    key.layers.clear();
    assert!(draw(&key) == clean);
}

#[test]
fn an_effect_is_planned_while_it_is_brushed() {
    let knight = knight();
    let stored = Arc::new(knight.save());
    let (work, _) = begin(&data(&knight));
    let mut own = Brushing::new(Effect::Mud, &stored.project.pictures[0].id, &stored);
    own.stroke(&[[0.2, 0.3], [0.2, 0.7]], 0.1);
    let change = own.wants_plan(&stored, 7).unwrap();
    assert!(own.wants_plan(&stored, 8).is_none());
    work.plan_effect(PlanAsk {
        number: 7,
        stored: stored.clone(),
        paints: Arc::new(knight.paints.clone()),
        effect: Effect::Mud,
        change,
    });
    let planned = match next(&work) {
        Told::EffectPlanned(7, Ok(planned)) => planned,
        other => panic!("{other:?}"),
    };
    assert_eq!(planned.plan.steps.len(), 1);
    assert_eq!(planned.lies.on, ["cloak"]);
    own.planned(6, Err("old".into()));
    assert!(own.is_planning());
    own.planned(7, Ok(planned));
    assert!(!own.is_planning() && own.planned.is_some());
}

/// Two projects that need a metallic paint which the knight does not have.
fn two_with_gold(knight: &core::knight::Knight) -> [Stored; 2] {
    ["Dragon", "Orc"].map(|name| {
        let axe = json!([{ "name": "axe", "paint": { "code": "72.056" } }]);
        save_areas(knight, name, axe)
    })
}

fn gold() -> PaintId {
    PaintId {
        vendor: "Vallejo".into(),
        code: "72.056".into(),
    }
}

fn is_marked(knight: &core::knight::Knight) -> bool {
    let paints = core::store_in(&data(knight)).paints().unwrap();
    gold().find(&paints).unwrap().unavailable
}

fn ways(work: &Work) -> Box<Ways> {
    loop {
        if let Told::Ways(paint, _, found) = next(work) {
            assert_eq!(paint, gold());
            return found.unwrap();
        }
    }
}

fn replaced(work: &Work) -> Box<Replaced> {
    loop {
        if let Told::Replaced(7, done) = next(work) {
            return done.unwrap();
        }
    }
}

#[test]
fn a_paint_is_replaced_in_several_projects_and_comes_back_in_all() {
    let knight = knight();
    let [dragon, _] = two_with_gold(&knight);
    let (work, _) = begin(&data(&knight));
    work.ask(Ask::Project(dragon.folder()));
    work.ask(Ask::CannotGet(gold(), true));
    work.ask(Ask::Ways(Some((gold(), ListFor::All))));
    let found = ways(&work);
    assert!(is_marked(&knight));
    assert_eq!(found.needing.projects.len(), 2);
    let way = &found.found.ways[0];
    let what = Box::new((found.found.paint.clone(), way.taken()));
    work.ask(Ask::Replace(7, what, found.needing.projects.clone()));
    let done = replaced(&work);
    assert_eq!((done.projects.len(), done.left_out.len()), (2, 0));
    let own = done.open.unwrap();
    assert!(!own.undone && !own.did.is_empty());
    assert_eq!(own.loaded.view.name, "Dragon");
    // What is shown is read again after every change.
    assert!(ways(&work).needing.steps.is_empty());

    work.ask(Ask::TakeBack(7, done.projects));
    let back = replaced(&work);
    assert_eq!((back.projects.len(), back.left_out.len()), (2, 0));
    assert!(back.open.unwrap().undone);
    assert_eq!(ways(&work).needing.steps.len(), 2);
    assert!(is_marked(&knight));
}

#[test]
fn a_project_that_someone_else_changed_is_left_out() {
    let knight = knight();
    let [dragon, orc] = two_with_gold(&knight);
    let (work, _) = begin(&data(&knight));
    work.ask(Ask::Ways(Some((gold(), ListFor::All))));
    let found = ways(&work);
    change(&knight, &orc, |p| p.note = Some("Mine".into()));
    let what = Box::new((found.found.paint.clone(), found.found.ways[0].taken()));
    work.ask(Ask::Replace(7, what, found.needing.projects.clone()));
    let done = replaced(&work);
    assert_eq!(done.projects[0].name, dragon.project.name);
    assert!(done.open.is_none());
    let [left] = &done.left_out[..] else {
        panic!("{done:?}");
    };
    assert!(left.to_string().contains("Orc"), "{left}");
}

#[test]
fn only_the_project_of_the_list_is_changed() {
    let knight = knight();
    let [_, orc] = two_with_gold(&knight);
    let (work, _) = begin(&data(&knight));
    work.ask(Ask::Ways(Some((gold(), ListFor::Project(orc.folder())))));
    let found = ways(&work);
    assert_eq!(found.needing.projects, [orc.seen()]);
}
