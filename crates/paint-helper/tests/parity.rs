//! The app and the agent reach the same outcomes from the same data.
#![cfg(feature = "desktop")]

mod common;
#[path = "../../core/tests/common/mod.rs"]
mod core;
#[path = "../../core/tests/models/mod.rs"]
mod shapes;

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use core::photo_of::{self, Shot, cell_of, photo_of_sheet};

use common::{ARMOUR, Answer, BELT, CLOAK, SHELF, Session, area, knight, with_paints};
use paint_core::{
    advice::{Recipe, TargetResult},
    catalogue::{PaintRef, ProductType, ResolvedPaint},
    colour::{Colour, Lab, difference, screen_hex},
    compromise::to_buy,
    edit::{PictureChange, ProjectEdit},
    effects::{Effect, HowMuch, Material},
    measure::{Measurement, ReferenceInput, TileInput},
    mix::Compared,
    model::{Drawn, Side, View as ModelView},
    painting::Details as Highlighted,
    photo::Area,
    places::PLACES_BRUSH,
    plan::{DrawnInput, PictureInput, PictureKind, PlanStep, Step},
    project::{OwnIngredient, Project, StepAt, View},
    projects::{ProjectWant, Seen, Stored},
    render::{amounts_picture, choices_picture, effects_picture},
    replacements::{Instead, WayKind},
    replan::{Replan, StepChange},
    shelf::{Details, NewPaint},
    stl::Model,
    swatches::SavedPhoto,
    weathering::Layer,
};
use paint_desktop::{
    memory::Remember,
    state::{
        AreaColour, Around, Brushing, Draft as TextDraft, EffectColour, Mixing, Outlining,
        PaintForm, Part as MixPart, Place, Ready, Refine, State, Swatch, Text, Tool, Wish,
        buy_change, colour_at, colour_change, colour_of, offer_change, parts_of, recipe_change,
    },
    work::{
        AreaLook, Ask, Change, Draft, DrawnKey, EffectAsk, EffectLook, HighlightAsk, Known,
        ListFor, Loaded, ModelAsk, NewProject, Opened, PaintId, Part, PictureSize, ProjectChange,
        Sketch, SmallPictures, Told, Touched, Want, Ways, Work,
    },
};
use serde_json::{Value, json};
use tempfile::TempDir;

/// The app on a copy of the agent's data.
struct App {
    work: Work,
    dir: TempDir,
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy(&path, &target);
        } else {
            fs::copy(&path, &target).unwrap();
        }
    }
}

/// The content of all saved files.
fn saved(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut folders = vec![dir.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e != "lock")
                && !path.ends_with("desktop.json")
            {
                let name = path.strip_prefix(dir).unwrap().to_owned();
                files.insert(name, fs::read(&path).unwrap());
            }
        }
    }
    files
}

/// Leaves out the second of the last change, and the revision that depends on it.
fn without_time(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            fields.retain(|name, _| !["changed", "after"].contains(&name.as_str()));
            fields.values_mut().for_each(without_time);
        }
        Value::Array(values) => values.iter_mut().for_each(without_time),
        // The former file as text.
        Value::String(text) if text.starts_with('{') => {
            let mut inner = serde_json::from_str(text).unwrap();
            without_time(&mut inner);
            *value = inner;
        }
        _ => {}
    }
}

impl App {
    fn beside(session: &Session) -> Self {
        let dir = tempfile::tempdir().unwrap();
        copy(session.dir.path(), dir.path());
        let work = Work::start(dir.path(), Arc::new(|| ()));
        work.ask(Ask::Remember(Remember::Language("ru".into())));
        Self { work, dir }
    }

    /// The app on the same data as the agent.
    fn on(session: &Session) -> Self {
        let work = Work::start(session.dir.path(), Arc::new(|| ()));
        let dir = tempfile::tempdir().unwrap();
        Self { work, dir }
    }

    /// The first answer that fits. Others are news about what is shown elsewhere.
    fn ask<T>(&self, ask: Ask, fits: impl Fn(Told) -> Option<T>) -> T {
        self.work.ask(ask);
        self.wait(fits)
    }

    fn wait<T>(&self, fits: impl Fn(Told) -> Option<T>) -> T {
        let start = Instant::now();
        loop {
            if let Some(told) = self.work.next()
                && let Some(found) = fits(told)
            {
                return found;
            }
            assert!(start.elapsed() < Duration::from_secs(20), "no answer");
            thread::sleep(Duration::from_millis(2));
        }
    }

    /// Drops news about what happened so far.
    fn catch_up(&self) {
        self.ask(Ask::LoadPhoto("none".into()), |told| {
            matches!(told, Told::PhotoLoaded(_)).then_some(())
        });
    }

    fn paints(&self) -> Arc<Vec<ResolvedPaint>> {
        self.ask(Ask::Shelf, |told| match told {
            Told::Shelf(paints) => Some(paints.unwrap()),
            _ => None,
        })
    }

    fn project(&self, folder: &str) -> Loaded {
        self.ask(Ask::Project(folder.into()), |told| match told {
            Told::Project(_, loaded) => Some(loaded.unwrap().unwrap()),
            _ => None,
        })
    }

    /// The project after the agent changed it. News about former changes may come first.
    fn follow(&self, changed: &Answer) -> Loaded {
        self.ask(Ask::Again, |told| match told {
            Told::Project(_, loaded) => loaded
                .unwrap()
                .filter(|l| changed.data["revision"] == *l.stored.revision),
            _ => None,
        })
    }

    fn change(&self, change: ProjectChange) -> Loaded {
        self.ask(Ask::Change(1, change), |told| match told {
            Told::Changed(1, changed) => Some(changed.unwrap().loaded),
            _ => None,
        })
    }

    /// Asks for a part of an outline, and gives the answer back.
    fn sketch(&self, own: &mut Outlining, ask: Option<Sketch>) {
        if let Some(ask) = ask {
            self.work.sketch(ask);
        }
        while own.is_waiting() {
            match self.wait(Some) {
                Told::SheetOpened((_, picture), opened) => own.sheet_opened(&picture, opened),
                Told::Outlined((_, picture), number, new) => own.outlined(&picture, number, new),
                Told::PointRead(number, read) => own.point_read(number, read),
                _ => {}
            }
        }
    }

    fn save_area(&self, own: &mut Outlining, now: &Arc<Stored>) -> Loaded {
        let Ready::Save(change) = own.ready(now, &Around::default()) else {
            panic!("{own:?}");
        };
        self.change(*change)
    }

    fn open_photo(&self) -> Opened {
        let photo = self.dir.path().join("card.png");
        self.ask(Ask::OpenPhoto(photo), |told| match told {
            Told::PhotoOpened(opened) => Some(opened.unwrap()),
            _ => None,
        })
    }

    #[track_caller]
    fn saved_the_same_as(&self, session: &Session) {
        let read = |dir: &Path| {
            let mut files = saved(dir);
            for (file, content) in &mut files {
                if file.starts_with("projects") && file.extension().is_some_and(|e| e == "json") {
                    let mut value = serde_json::from_slice(content).unwrap();
                    without_time(&mut value);
                    *content = value.to_string().into_bytes();
                }
            }
            files
        };
        assert!(read(self.dir.path()) == read(session.dir.path()));
    }
}

fn id(code: &str) -> PaintId {
    PaintId {
        vendor: "Vallejo".into(),
        code: code.into(),
    }
}

fn vallejo(code: &str) -> Value {
    json!({ "vendor": "Vallejo", "code": code })
}

fn recipe(recipe: &Recipe) -> Value {
    let parts = recipe.ingredients.iter();
    let parts = parts
        .map(|i| json!({ "paint": i.paint, "drops": i.drops, "colour_used": i.paint.colour_used }));
    let mut data = json!({
        "ingredients": parts.collect::<Vec<_>>(),
        "predicted_hex": screen_hex(recipe.predicted),
        "delta_e": (recipe.delta_e * 100.0).round() / 100.0,
    });
    if recipe.is_measured() {
        data["measured"] = json!(true);
    }
    data
}

#[track_caller]
fn same_result(app: &TargetResult, tool: &Value) {
    assert_eq!(json!(app.advice), tool["advice"]);
    assert_eq!(json!(app.verdict), tool["verdict"]);
    assert_eq!(json!(app.confidence), tool["confidence"]);
    let than = |own: &Recipe| {
        let wanted = app.target.lab().unwrap();
        json!(difference(wanted, own.predicted).to_string())
    };
    let mut best = app.best_in().into_iter();
    let mut ways = app.recommended.iter().chain(&app.alternatives).map(|own| {
        let mut data = recipe(own);
        if let Some(best) = best.next() {
            data["best_in"] = json!(best);
            data["difference"] = than(own);
        }
        data
    });
    let first = app.recommended.as_ref().and_then(|_| ways.next());
    assert_eq!(json!(first), tool["recommended"]);
    assert_eq!(json!(ways.collect::<Vec<_>>()), tool["alternatives"]);
    let to_buy = app.closer.iter().map(|own| {
        let mix = own.ingredients.len() > 1;
        json!({
            "paint": to_buy(own),
            "recipe": mix.then(|| recipe(own)),
            "delta_e": recipe(own)["delta_e"],
            "difference": than(own),
        })
    });
    let to_buy: Vec<_> = to_buy.collect();
    assert_eq!(json!(app.is_far().then_some(to_buy)), tool["closer"]);
    let mix = app.suggested_mix.as_ref().map(recipe);
    assert_eq!(json!(mix), tool["suggested_mix"]);
    let suggested = app.suggested.as_ref().map(|s| &s.paint);
    assert_eq!(json!(suggested), tool["suggested"]["paint"]);
}

#[track_caller]
fn same_step(app: &PlanStep, tool: &Value) {
    same_result(&app.result, tool);
    assert_eq!(json!(app.step), tool["step"]);
    assert_eq!(json!(app.done), tool["done"]);
    assert_eq!(json!(app.optional), tool["optional"]);
    assert_eq!(json!(app.recipe_from), tool["recipe_from"]);
}

#[track_caller]
fn same_project(app: &View, tool: &Value) {
    assert_eq!(app.name, tool["name"]);
    assert_eq!(json!(app.note), tool["note"]);
    assert_eq!(json!(app.finished), tool["finished"]);
    assert_eq!(json!(app.progress), tool["progress"]);
    assert_eq!(json!(app.pictures), tool["pictures"]);
    let areas = tool["areas"].as_array().unwrap();
    assert_eq!(app.plan.areas.len(), areas.len());
    for (own, theirs) in app.plan.areas.iter().zip(areas) {
        assert_eq!(own.name, theirs["name"]);
        assert_eq!(json!(own.note), theirs["note"]);
        let steps = theirs["steps"].as_array().unwrap();
        assert_eq!(own.steps.len(), steps.len());
        for (own, theirs) in own.steps.iter().zip(steps) {
            same_step(own, theirs);
        }
    }
    let changes = tool["shelf_changes"].as_array().unwrap();
    let places = |changes: &[Value]| -> Vec<_> {
        let place = |c: &Value| (c["area"].clone(), c["step"].clone());
        changes.iter().map(place).collect()
    };
    let own = app.shelf_changes.iter();
    let own: Vec<_> = own.map(|(at, _)| json!(at)).collect();
    assert_eq!(places(&own), places(changes));
}

#[tokio::test]
async fn projects_are_the_same() {
    let session = with_paints(&SHELF).await;
    let picture = knight(&session);
    let request = json!({ "name": "Knight", "picture": picture, "areas": [
        area("cloak", CLOAK, json!({ "surface": "textured" })),
        area("armour", ARMOUR, json!({ "surface": "flat" })),
        area("belt", BELT, json!({ "share": 0.03 })),
    ] });
    let first = session.call("project_save", request).await;
    let photo = session.dir.path().join("photo.png");
    image::RgbImage::from_pixel(60, 40, image::Rgb([90, 80, 70]))
        .save(&photo)
        .unwrap();
    let update = json!({
        "project": "Knight",
        "revision": first.data["revision"],
        "done": [{ "area": "cloak", "step": "shadow" }],
        "notes": [{ "area": "belt", "text": "two thin coats" }],
        "add_pictures": [{ "label": "photo", "file": photo, "kind": "progress" }],
    });
    session.call("project_update", update).await;
    // The recipes have to say that this one is missing.
    let lost = json!({ "paint": vallejo("72.021"), "owned": false });
    session.call("shelf_update", lost).await;

    let app = App::beside(&session);
    let list = app.ask(Ask::Projects, |told| match told {
        Told::Projects(list) => Some(list.unwrap()),
        _ => None,
    });
    let theirs = session.call("project_list", json!({})).await;
    let own: Vec<_> = list
        .projects
        .iter()
        .map(|stored| {
            let (project, progress) = (&stored.project, stored.project.progress());
            json!({
                "name": project.name, "finished": project.finished, "changed": project.changed,
                "done": progress.done, "total": progress.total, "areas": project.areas.len(),
                "pictures": project.pictures.len(),
            })
        })
        .collect();
    assert_eq!(json!(own), theirs.data["projects"]);

    let loaded = app.project(&list.projects[0].folder());
    let theirs = session
        .call("project_open", json!({ "project": "Knight" }))
        .await;
    assert_eq!(loaded.stored.revision, theirs.data["revision"]);
    assert_eq!(loaded.view.progress.done, 1);
    assert!(!loaded.view.shelf_changes.is_empty());
    same_project(&loaded.view, &theirs.data);

    let added = &loaded.stored.project.pictures[1];
    app.work
        .ask_picture(&loaded.stored, added, PictureSize::Large);
    let shown = app.wait(|told| match told {
        Told::Picture(_, picture) => Some(picture.unwrap()),
        _ => None,
    });
    let input = json!({ "project": "Knight", "picture": "photo" });
    let theirs = session.call("project_picture", input).await;
    let theirs = image::load_from_memory(&theirs.files[0]).unwrap().to_rgb8();
    assert_eq!(shown.dimensions(), theirs.dimensions());
    let pairs = shown.as_raw().iter().zip(theirs.as_raw());
    // The agent's picture is a JPEG.
    assert!(pairs.into_iter().all(|(a, b)| a.abs_diff(*b) <= 3));
    app.saved_the_same_as(&session);
}

/// A place in a picture as the tools take it.
fn place(picture: &str, at: [f64; 2]) -> Value {
    json!({ "picture": picture, "at": at })
}

#[tokio::test]
async fn starting_a_project_is_the_same() {
    let session = with_paints(&SHELF).await;
    let front = PathBuf::from(knight(&session));
    let side = session.dir.path().join("side.png");
    image::RgbImage::from_fn(90, 60, |x, _| {
        image::Rgb(if x < 45 { [150, 40, 40] } else { [70, 120, 60] })
    })
    .save(&side)
    .unwrap();
    let app = App::beside(&session);

    // The same project without areas on both sides.
    let picture = |file: &Path, label: &str| PictureInput {
        file: Some(file.to_owned()),
        model: None,
        label: label.into(),
        kind: PictureKind::Reference,
    };
    let pictures = vec![picture(&front, "knight"), picture(&side, "side")];
    let new = NewProject {
        name: "Knight".into(),
        pictures,
        ..Default::default()
    };
    let folder = app.ask(Ask::Create(1, new), |told| match told {
        Told::Created(1, stored) => Some(stored.unwrap().folder()),
        _ => None,
    });
    let theirs = json!({ "name": "Knight", "areas": [], "pictures": [
        { "file": front, "label": "knight" }, { "file": side, "label": "side" },
    ] });
    let mut theirs = session.call("project_save", theirs).await;
    app.saved_the_same_as(&session);

    // An outline from strokes, then colours from a place in another picture and from paints.
    let mut now = app.project(&folder).stored;
    let shown = now.project.pictures[0].clone();
    let other = now.project.pictures[1].clone();
    let at = [0.25, 0.5];
    let colours = [
        ("cloak", json!({})),
        ("trim", json!({ "colours": { "base": place("side", at) } })),
        ("strap", json!({ "paint": vallejo("72.021") })),
        ("buckle", json!({ "paint": vallejo("72.056") })),
    ];
    for (number, (name, more)) in (1..).zip(colours) {
        let mut own = Outlining::new(number, &shown.id);
        let ask = own.show(&now, &shown);
        app.sketch(&mut own, ask);
        let ask = own.mark(vec![[0.1, 0.2], [0.3, 0.7]], 0.02);
        app.sketch(&mut own, ask);
        own.name = name.into();
        match name {
            "trim" => {
                let ask = own.point(&now, &other, at);
                app.sketch(&mut own, Some(ask));
            }
            "strap" => own.take_paint(id("72.021"), true),
            "buckle" => own.take_paint(id("72.056"), false),
            _ => {}
        }
        let outlines = own.sheet().unwrap().outlines.clone();
        let loaded = app.save_area(&mut own, &now);

        let mut area = json!({ "name": name, "picture": "knight", "outlines": outlines });
        let more = more.as_object().unwrap().clone();
        area.as_object_mut().unwrap().extend(more);
        let input = json!({
            "project": "Knight", "revision": theirs.data["revision"], "areas": [area],
        });
        theirs = session.call("project_replan", input).await;
        app.saved_the_same_as(&session);
        let opened = json!({ "project": "Knight" });
        let opened = session.call("project_open", opened).await;
        same_project(&loaded.view, &opened.data);
        if let AreaColour::Point(point) = &own.colour {
            let area = &loaded.stored.project.areas[1];
            let base = area.steps.iter().find(|s| s.step == Step::Base).unwrap();
            let read = base.original_colour.as_ref().unwrap().lab();
            let shown = point.colour.unwrap();
            assert_eq!(
                screen_hex(read),
                screen_hex(shown),
                "as shown before saving"
            );
        }
        now = loaded.stored;
    }
    let steps = |area: usize| now.project.areas[area].steps.len();
    assert_eq!([steps(2), steps(3)], [3, 1]);
    app.saved_the_same_as(&session);
}

impl App {
    fn open_model(&self, folder: &Path) -> (Arc<Model>, ModelView) {
        self.work.model(ModelAsk::Open {
            number: 1,
            folder: folder.to_owned(),
            files: None,
        });
        let model = self.wait(|told| match told {
            Told::ModelOpened(1, model) => Some(model.unwrap()),
            _ => None,
        });
        let view = ModelView::new(folder.to_owned(), &model);
        (model, view)
    }

    fn take(&self, view: &ModelView, label: &str) -> DrawnInput {
        self.work.model(ModelAsk::Take(2, view.clone()));
        let drawn: Drawn = self.wait(|told| match told {
            Told::ViewTaken(2, drawn, _) => Some(*drawn),
            _ => None,
        });
        DrawnInput {
            label: label.into(),
            kind: PictureKind::Reference,
            drawn,
        }
    }

    fn add_view(&self, now: &Arc<Stored>, view: &ModelView, label: &str) -> Arc<Stored> {
        let edit = ProjectEdit {
            add_drawn: vec![self.take(view, label)],
            ..Default::default()
        };
        let change = ProjectChange {
            seen: now.clone(),
            touches: Vec::new(),
            change: Change::Edit(Box::new(edit)),
        };
        self.change(change).stored
    }
}

#[tokio::test]
async fn pictures_from_a_model_are_the_same() {
    let session = with_paints(&SHELF).await;
    let app = App::beside(&session);
    let model = shapes::folder_with(&shapes::box_with_belt());
    let folder = model.path();
    fs::write(folder.join("broken.stl"), "nothing").unwrap();

    // Looking at it: the same parts, and the same position.
    let (own, mut view) = app.open_model(folder);
    let look = json!({ "model": { "folder": folder } });
    let theirs = session.call("model_view", look).await;
    let names: Vec<_> = own.parts.iter().map(|p| p.name.as_str()).collect();
    let parts = theirs.data["parts"].as_array().unwrap();
    let named: Vec<_> = parts.iter().map(|p| p["name"].as_str().unwrap()).collect();
    assert_eq!(names, named);
    assert_eq!(own.unread[0].file, "broken.stl");
    assert_eq!(theirs.data["unread"][0]["file"], "broken.stl");
    assert_eq!(theirs.data["for_printing"], own.for_printing);

    // The first picture creates the project.
    let new = NewProject {
        name: "Vader".into(),
        drawn: vec![app.take(&view, "front")],
        ..Default::default()
    };
    let mut now = app.ask(Ask::Create(1, new), |told| match told {
        Told::Created(1, stored) => Some(stored.unwrap()),
        _ => None,
    });
    let input = json!({ "name": "Vader", "areas": [], "pictures": [
        { "label": "front", "model": { "folder": folder, "side": "front" } },
    ] });
    let mut theirs = session.call("project_save", input).await;
    app.saved_the_same_as(&session);

    // Turned, with one part hidden, only one shown, a colour for each part, enlarged, put upright.
    let hide = |view: &mut ModelView, name: &str| {
        let part = own.parts.iter().position(|p| p.name == name).unwrap();
        view.hide(&own, part, true);
    };
    let mut steps = Vec::new();
    view.turn = Side::Back.turn();
    hide(&mut view, "belt-1");
    steps.push((view.clone(), json!({ "side": "back", "hide": ["belt-1"] })));
    view.turn = [-20.0, 30.0];
    hide(&mut view, "belt-2");
    view.part_colours = true;
    steps.push((
        view.clone(),
        json!({ "turn": [-20, 30], "only": ["body"], "part_colours": true }),
    ));
    view.hidden.clear();
    view.part_colours = false;
    (view.zoom, view.centre) = (2.0, [0.4, 0.5]);
    view.up = serde_json::from_value(json!("y")).unwrap();
    view.front = 90.0;
    steps.push((
        view.clone(),
        json!({ "turn": [-20, 30], "hide": [], "zoom": 2, "centre": [0.4, 0.5], "up": "y",
            "front": 90 }),
    ));
    for (number, (view, mut input)) in steps.into_iter().enumerate() {
        let label = format!("view {number}");
        now = app.add_view(&now, &view, &label);
        input["folder"] = json!(folder);
        let input = json!({ "project": "Vader", "revision": theirs.data["revision"],
            "add_pictures": [{ "label": label, "model": input }] });
        theirs = session.call("project_update", input).await;
        app.saved_the_same_as(&session);
    }

    // What a picture shows.
    let input = json!({ "project": "Vader" });
    let opened = session.call("project_open", input).await;
    let shown = now.project.pictures[1].model.as_ref().unwrap();
    assert_eq!(shown.hidden_parts(), ["belt-1"]);
    for text in [&shown.folder, "back", "belt-1"] {
        assert!(opened.text.contains(text), "{}", opened.text);
    }
}

/// Outlines the area anew where the app shows it.
fn opened(app: &App, number: u64, now: &Arc<Stored>, name: &str) -> Outlining {
    let mut areas = now.project.areas.iter();
    let area = areas.find(|a| a.name() == name).unwrap();
    let shown = now.project.pictures[0].clone();
    let mut own = Outlining::of(number, &shown.id, now, area);
    let ask = own.show(now, &shown);
    app.sketch(&mut own, ask);
    own
}

/// Marks these steps, given as in the tools.
fn marks(seen: &Arc<Stored>, input: &Value) -> ProjectChange {
    let steps = |field: &str| match input.get(field) {
        Some(steps) => serde_json::from_value(steps.clone()).unwrap(),
        None => Vec::new(),
    };
    let edit = ProjectEdit {
        done: steps("done"),
        not_done: steps("not_done"),
        ..Default::default()
    };
    ProjectChange {
        seen: seen.clone(),
        touches: Vec::new(),
        change: Change::Edit(Box::new(edit)),
    }
}

#[tokio::test]
async fn correcting_a_project_is_the_same() {
    let session = with_paints(&SHELF).await;
    let front = knight(&session);
    let areas = [("cloak", CLOAK), ("armour", ARMOUR), ("belt", BELT)];
    let areas = areas.map(|(name, place)| area(name, place, json!({})));
    let new = json!({
        "name": "Knight", "pictures": [{ "file": front, "label": "knight" }], "areas": areas,
    });
    let first = session.call("project_save", new).await;
    let app = App::beside(&session);
    let folders = fs::read_dir(session.dir.path().join("projects")).unwrap();
    let mut folders = folders.map(|f| f.unwrap()).filter(|f| f.path().is_dir());
    let folder = folders.next().unwrap().file_name();
    let mut now = app.project(folder.to_str().unwrap()).stored;
    let mut revision = first.data["revision"].clone();

    let text = |text, value: &str, now: &Arc<Stored>| {
        let mut draft = TextDraft::new(text, now);
        draft.ready(value, now, []).unwrap()
    };
    let order = |now: &Arc<Stored>| ProjectChange {
        seen: now.clone(),
        touches: vec![Touched::Order],
        change: Change::Plan(Box::new(Replan {
            order: ["belt", "cloak", "plate"].map(String::from).into(),
            ..Default::default()
        })),
    };
    for number in 1..=10 {
        let (change, tool, input) = match number {
            2 => {
                let steps = json!([{ "area": "armour", "step": "shadow" }]);
                let input = json!({ "done": steps });
                (marks(&now, &input), "project_update", input)
            }
            1 => {
                let mut own = opened(&app, number, &now, "armour");
                own.steps = Some(Step::ALL.to_vec());
                own.take_paint(id("72.021"), true);
                let Ready::Save(change) = own.ready(&now, &Around::default()) else {
                    panic!("{own:?}");
                };
                let input = json!({ "areas": [{
                    "name": "armour", "paint": vallejo("72.021"),
                    "steps": ["edges", "dry_brush", "highlight", "base", "shadow"],
                }] });
                (*change, "project_replan", input)
            }
            3 => {
                let mut own = opened(&app, number, &now, "armour");
                own.name = "plate".into();
                let Ready::Save(change) = own.ready(&now, &Around::default()) else {
                    panic!("{own:?}");
                };
                let renamed = json!([{ "name": "armour", "new_name": "plate" }]);
                let input = json!({ "rename_areas": renamed });
                (*change, "project_replan", input)
            }
            4 => {
                let input = json!({ "order": ["belt", "cloak", "plate"] });
                (order(&now), "project_replan", input)
            }
            5 => {
                let change = text(Text::AreaNote("belt".into()), " Thin layers ", &now);
                let input = json!({ "notes": [{ "area": "belt", "text": "Thin layers" }] });
                (change, "project_update", input)
            }
            6 => {
                let change = text(Text::Note, "A gift", &now);
                (
                    change,
                    "project_update",
                    json!({ "notes": [{ "text": "A gift" }] }),
                )
            }
            7 => {
                let change = text(Text::Name, "Paladin", &now);
                (change, "project_update", json!({ "rename": "Paladin" }))
            }
            8 => {
                let input = json!({ "done": [{ "area": "cloak" }] });
                (marks(&now, &input), "project_update", input)
            }
            9 => {
                let input = json!({ "not_done": [{ "area": "cloak", "step": "base" }] });
                (marks(&now, &input), "project_update", input)
            }
            _ => {
                let change = opened(&app, number, &now, "plate").removal().unwrap();
                let input = json!({ "remove_areas": ["plate"], "lose_done": true });
                (change, "project_replan", input)
            }
        };
        let mut input = input;
        input["project"] = json!(now.project.name);
        input["revision"] = revision;
        let loaded = app.change(change);
        let theirs = session.call(tool, input).await;
        app.saved_the_same_as(&session);
        let opened = json!({ "project": loaded.stored.project.name });
        let opened = session.call("project_open", opened).await;
        same_project(&loaded.view, &opened.data);
        revision = theirs.data["revision"].clone();
        now = loaded.stored;
    }
    assert_eq!(now.project.areas.len(), 2);

    let undone = app.ask(Ask::Undo(1, now.clone()), |told| match told {
        Told::Changed(1, changed) => Some(changed.unwrap()),
        _ => None,
    });
    assert!(undone.undone);
    let input = json!({ "project": "Paladin", "revision": revision });
    session.call("project_undo", input).await;
    app.saved_the_same_as(&session);
    assert_eq!(undone.loaded.stored.project.areas.len(), 3);
}

/// A better outline, and then no area is left.
#[tokio::test]
async fn correcting_an_outline_and_removing_the_last_area_are_the_same() {
    let session = with_paints(&SHELF).await;
    let front = knight(&session);
    let new = json!({
        "name": "Knight", "pictures": [{ "file": front, "label": "knight" }],
        "areas": [area("cloak", CLOAK, json!({}))],
    });
    let first = session.call("project_save", new).await;
    let app = App::beside(&session);
    let now = app.project(&only_folder(&session)).stored;

    let mut own = opened(&app, 1, &now, "cloak");
    let before = own.sheet().unwrap().outlines.clone();
    let ask = own.mark(vec![[0.7, 0.2], [0.8, 0.4]], 0.02);
    app.sketch(&mut own, ask);
    let outlines = own.sheet().unwrap().outlines.clone();
    assert_ne!(outlines, before);
    let loaded = app.save_area(&mut own, &now);
    let input = json!({
        "project": "Knight", "revision": first.data["revision"],
        "areas": [{ "name": "cloak", "outlines": outlines }],
    });
    let theirs = session.call("project_replan", input).await;
    app.saved_the_same_as(&session);

    let now = loaded.stored;
    let change = opened(&app, 2, &now, "cloak").removal().unwrap();
    let loaded = app.change(change);
    let input = json!({
        "project": "Knight", "revision": theirs.data["revision"], "remove_areas": ["cloak"],
    });
    session.call("project_replan", input).await;
    app.saved_the_same_as(&session);
    assert!(loaded.stored.project.areas.is_empty());
}

/// Strokes in the app, and the same places from the agent.
#[tokio::test]
async fn outlining_a_detail_is_the_same() {
    let session = with_paints(&SHELF).await;
    let model = shapes::folder_with(&shapes::box_with_belt());
    let input = json!({ "name": "Vader", "areas": [], "pictures": [
        { "label": "front", "model": { "folder": model.path(), "side": "front" } },
        { "label": "knight", "file": knight(&session) },
    ] });
    let first = session.call("project_save", input).await;
    let app = App::beside(&session);
    let mut now = app.project(&only_folder(&session)).stored;
    let mut revision = first.data["revision"].clone();

    let belt = json!({ "on": [[[0.25, 0.54], [0.75, 0.54]]], "beside": [[[0.75, 0.54]]] });
    let cloak = json!({ "on": [[[0.2, 0.3], [0.3, 0.6]], [[0.7, 0.2]]], "beside": [[[0.7, 0.4]]] });
    for (index, (name, places)) in [("belt", belt), ("cloak", cloak)].into_iter().enumerate() {
        let picture = now.project.pictures[index].clone();
        let mut own = Outlining::new(index as u64 + 1, &picture.id);
        let ask = own.show(&now, &picture);
        app.sketch(&mut own, ask);
        for (tool, field) in [(Tool::Add, "on"), (Tool::TakeAway, "beside")] {
            own.tool = tool;
            let strokes: Vec<Vec<[f64; 2]>> =
                serde_json::from_value(places[field].clone()).unwrap();
            for stroke in strokes {
                let ask = own.mark(stroke, PLACES_BRUSH);
                app.sketch(&mut own, ask);
            }
        }
        own.name = name.into();
        own.take_paint(id("72.021"), true);
        now = app.save_area(&mut own, &now).stored;

        let input = json!({ "project": "Vader", "revision": revision, "areas": [{
            "name": name, "picture": picture.label, "places": places, "paint": vallejo("72.021"),
        }] });
        let theirs = session.call("project_replan", input).await;
        app.saved_the_same_as(&session);
        revision = theirs.data["revision"].clone();
    }
    assert!(
        now.project
            .areas
            .iter()
            .all(|a| a.input.outlines.iter().any(|o| o.len() > 3))
    );
}

/// Without a colour nobody plans an area in a view of a model.
#[tokio::test]
async fn a_colour_for_an_area_of_a_model_is_the_same() {
    let session = with_paints(&SHELF).await;
    let model = shapes::folder_with(&shapes::box_with_belt());
    let input = json!({ "name": "Vader", "areas": [], "pictures": [
        { "label": "front", "model": { "folder": model.path(), "side": "front" } },
        { "label": "knight", "file": knight(&session) },
    ] });
    let first = session.call("project_save", input).await;
    let app = App::beside(&session);
    let mut now = app.project(&only_folder(&session)).stored;
    let mut revision = first.data["revision"].clone();
    let [front, other] = [0, 1].map(|i| now.project.pictures[i].clone());

    for (index, name) in ["belt", "chest"].into_iter().enumerate() {
        let mut own = Outlining::new(index as u64 + 1, &front.id);
        let ask = own.show(&now, &front);
        app.sketch(&mut own, ask);
        let ask = own.mark(vec![[0.5, 0.54]], PLACES_BRUSH);
        app.sketch(&mut own, ask);
        own.name = name.into();
        assert!(own.needs_colour(&now.project.pictures));
        assert!(matches!(own.ready(&now, &Around::default()), Ready::No));
        let mut area = json!({
            "name": name, "picture": "front", "places": { "on": [[[0.5, 0.54]]] },
        });
        let replan =
            |area: &Value| json!({ "project": "Vader", "revision": revision, "areas": [area] });
        let problem = session.fails("project_replan", replan(&area)).await;
        assert!(problem.contains("which has no colours"), "{problem}");

        if index == 0 {
            own.take_paint(id("72.021"), true);
            area["paint"] = vallejo("72.021");
        } else {
            let ask = own.point(&now, &other, [0.2, 0.3]);
            app.sketch(&mut own, Some(ask));
            area["colours"] = json!({ "base": place("knight", [0.2, 0.3]) });
        }
        assert!(!own.needs_colour(&now.project.pictures));
        let theirs = session.call("project_replan", replan(&area)).await;
        let loaded = app.save_area(&mut own, &now);
        app.saved_the_same_as(&session);
        let opened = session
            .call("project_open", json!({ "project": "Vader" }))
            .await;
        same_project(&loaded.view, &opened.data);
        revision = theirs.data["revision"].clone();
        now = loaded.stored;
    }
}

async fn open(session: &Session) -> Answer {
    session
        .call("project_open", json!({ "project": "Vader" }))
        .await
}

/// Seen, chosen, changed and taken back on one side, and read on the other.
#[tokio::test]
async fn highlights_are_the_same() {
    let session = with_paints(&SHELF).await;
    let model = shapes::folder_with(&shapes::box_with_belt());
    let input = json!({ "name": "Vader",
        "areas": [
            area("box", [0.2, 0.1, 0.8, 0.9], json!({ "picture": "side", "paint": vallejo("72.021") })),
            area("cloak", CLOAK, json!({ "picture": "knight" })),
        ],
        "pictures": [
            { "label": "side", "model": { "folder": model.path(), "turn": [40, 15] } },
            { "label": "knight", "file": knight(&session) },
        ],
    });
    session.call("project_save", input).await;
    let app = App::on(&session);
    let folder = only_folder(&session);

    // The same pictures of the choices, with the same suggestions.
    let loaded = app.project(&folder);
    for (number, name) in (1..).zip(["box", "cloak"]) {
        let plan = loaded.view.plan.areas.iter().find(|a| a.name == name);
        let (plan, stored) = (plan.unwrap(), &loaded.stored);
        let area = stored.project.areas.iter().find(|a| a.name() == name);
        let input = &area.unwrap().input;
        let label = input.picture.as_deref().unwrap();
        app.work.highlights(HighlightAsk {
            number,
            stored: stored.clone(),
            area: AreaLook {
                picture: stored.project.find_picture(label).unwrap().clone(),
                outlines: input.outlines.clone(),
                others: Vec::new(),
                known: Known::Given(plan.tones().unwrap()),
                said: input.surface,
                share: input.share,
                is_special: plan.is_special(),
            },
        });
        let suggestion = app.wait(|told| match told {
            Told::Suggested(n, suggestion, _) if n == number => Some(suggestion),
            _ => None,
        });
        let (choices, pictures) = app.wait(|told| match told {
            Told::HighlightsDrawn(n, drawn) if n == number => drawn.map(|d| *d),
            _ => None,
        });
        let ask = json!({ "project": "Vader", "highlights": name });
        let theirs = session.call("project_picture", ask).await;
        assert_eq!(theirs.data["suggested"], json!(suggestion.suggested));
        assert_eq!(theirs.data["reason"], json!(suggestion.reason));
        assert_eq!(theirs.data["not_visible"], json!(choices.not_visible));
        let details = Highlighted {
            square: [0; 3],
            pictures,
        };
        let (suggested, in_use) = (suggestion.steps(), plan.chosen());
        let ours = choices_picture(name, &details, &choices, &suggested, &in_use).unwrap();
        assert!(ours == theirs.files[0], "{name} looks different");
        assert_eq!(in_use, suggested, "nobody has chosen yet");
    }

    // Combined in the app, read by the agent.
    let all = json!(["shadow", "base", "dry_brush", "edges"]);
    let mut own = opened(&app, 3, &loaded.stored, "box");
    own.steps = Some(serde_json::from_value(all.clone()).unwrap());
    let chosen = app.save_area(&mut own, &loaded.stored);
    let steps = |data: &Value| -> Value {
        let steps = data["areas"][0]["steps"].as_array().unwrap().iter();
        steps.map(|s| s["step"].clone()).collect()
    };
    let read = open(&session).await;
    same_project(&chosen.view, &read.data);
    assert_eq!(steps(&read.data), all);

    // One of them gets another colour, which changes no other step.
    let at = StepAt::area("box", Step::Edges);
    let change = colour_change(&chosen.stored, &at, json!("#FFE0A0")).unwrap();
    let changed = app.change(change);
    let after = open(&session).await;
    same_project(&changed.view, &after.data);
    for (index, is_same) in [(0, true), (1, true), (2, true), (3, false)] {
        let step = |data: &Value| data["areas"][0]["steps"][index]["original_colour"].clone();
        assert_eq!(step(&read.data) == step(&after.data), is_same, "{index}");
    }

    // Taken away by the agent, and brought back in the app.
    let one = json!({ "project": "Vader", "revision": after.data["revision"],
        "areas": [{ "name": "box", "steps": ["base"] }] });
    let now = app.follow(&session.call("project_replan", one).await);
    let read = open(&session).await;
    same_project(&now.view, &read.data);
    assert_eq!(steps(&read.data), json!(["base"]));
    let undone = app.ask(Ask::Undo(1, now.stored.clone()), |told| match told {
        Told::Changed(1, changed) => Some(changed.unwrap()),
        _ => None,
    });
    let back = open(&session).await;
    same_project(&undone.loaded.view, &back.data);
    assert_eq!(back.data["areas"], after.data["areas"]);
}

/// The knight with materials, in one picture.
async fn armoured(session: &Session, cloak: Value) {
    let areas = json!([
        area("cloak", CLOAK, cloak),
        area("armour", ARMOUR, json!({ "material": "metal" })),
        area(
            "belt",
            BELT,
            json!({ "share": 0.03, "material": "leather" })
        ),
    ]);
    let pictures = json!([{ "file": knight(session), "label": "front" }]);
    let input = json!({ "name": "Knight", "pictures": pictures, "areas": areas });
    session.call("project_save", input).await;
}

fn jpeg(picture: &image::RgbImage) -> Vec<u8> {
    let mut jpeg = Vec::new();
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 88);
    picture.write_with_encoder(encoder).unwrap();
    jpeg
}

impl App {
    /// The first picture as the app shows it in the planned colours.
    fn painted(&self, now: &Loaded, with_effects: bool) -> Vec<u8> {
        let project = &now.stored.project;
        let own = project.pictures[0].clone();
        let (coats, _) = project.coats(&now.view.plan.areas, &own.label);
        let mut layers = project.layers(&now.view.plan, &own.label);
        layers.retain(|_| with_effects);
        let key = DrawnKey {
            picture: own.id.clone(),
            is_grey: false,
            coats: coats.into_iter().map(|(_, coat)| coat).collect(),
            layers,
            above: own.above(),
        };
        let asked = vec![(own, key.clone())];
        self.work.ask_drawn(&now.stored, asked);
        self.wait(|told| match told {
            Told::Drawn(drawn, picture) if drawn == key => Some(jpeg(&picture.unwrap())),
            _ => None,
        })
    }

    fn small(
        &self,
        number: u64,
        now: &Loaded,
        wanted: SmallPictures,
    ) -> Vec<Option<image::RgbImage>> {
        let project = &now.stored.project;
        let picture = project.pictures[0].clone();
        let (coats, _) = project.coats(&now.view.plan.areas, &picture.label);
        let coats = coats.into_iter().map(|(_, coat)| coat).collect();
        self.work.effects(EffectAsk {
            number,
            stored: now.stored.clone(),
            look: EffectLook {
                picture,
                coats,
                wanted,
            },
        });
        self.wait(|told| match told {
            Told::EffectsDrawn(n, drawn) if n == number => Some(drawn),
            _ => None,
        })
    }

    fn save_effect(&self, own: &mut Brushing, now: &Loaded) -> Loaded {
        let Ready::Save(change) = own.ready(&now.stored) else {
            panic!("{own:?}");
        };
        self.change(*change)
    }

    fn undo(&self, now: &Loaded) -> Loaded {
        self.ask(Ask::Undo(1, now.stored.clone()), |told| match told {
            Told::Changed(1, changed) => Some(changed.unwrap().loaded),
            _ => None,
        })
    }
}

fn brushing(effect: Effect, now: &Loaded) -> Brushing {
    Brushing::new(effect, &now.stored.project.pictures[0].id, &now.stored)
}

/// Areas, and the effects with their recipes, the places where they show and why they do not.
#[track_caller]
fn same_effects(app: &Loaded, tool: &Value) {
    same_project(&app.view, tool);
    let project = &app.stored.project;
    let theirs = tool["effects"].as_array().unwrap();
    assert_eq!(app.view.plan.effects.len(), theirs.len());
    for (plan, theirs) in app.view.plan.effects.iter().zip(theirs) {
        assert_eq!(json!(plan.effect), theirs["effect"]);
        assert_eq!(json!(plan.how_much), theirs["how_much"]);
        let steps = theirs["steps"].as_array().unwrap();
        assert_eq!(plan.steps.len(), steps.len());
        for (own, theirs) in plan.steps.iter().zip(steps) {
            same_step(own, theirs);
        }
        let own = &project.effects[project.effect(plan.effect).unwrap()];
        let lies = project.lies(&app.view.plan, own, |p| app.stored.picture_size(p));
        assert_eq!(json!(lies.on), theirs["shows_on"]);
        let skipped = theirs["skipped"].as_array().unwrap().iter();
        let skipped = skipped.map(|s| json!([s["area"], s["reason"]]));
        assert_eq!(json!(lies.skipped), skipped.collect::<Value>());
    }
}

async fn read_knight(session: &Session) -> Answer {
    let input = json!({ "project": "Knight" });
    session.call("project_open", input).await
}

async fn look(session: &Session, more: Value) -> Answer {
    let mut input = json!({ "project": "Knight", "picture": "front" });
    let more = more.as_object().unwrap().clone();
    input.as_object_mut().unwrap().extend(more);
    session.call("project_picture", input).await
}

async fn replan(session: &Session, app: &App, more: Value) -> Loaded {
    let revision = read_knight(session).await.data["revision"].clone();
    let mut input = json!({ "project": "Knight", "revision": revision });
    let more = more.as_object().unwrap().clone();
    input.as_object_mut().unwrap().extend(more);
    app.follow(&session.call("project_replan", input).await)
}

/// Seen, brushed on, erased, changed and removed on one side, and read on the other.
#[tokio::test]
async fn effects_are_the_same() {
    let session = with_paints(&SHELF).await;
    armoured(&session, json!({ "material": "cloth" })).await;
    let app = App::on(&session);
    let loaded = app.project(&only_folder(&session));

    // The same small pictures of all effects.
    let (project, plan) = (&loaded.stored.project, &loaded.view.plan);
    let everywhere = |effect| project.layer_everywhere(plan, "front", effect);
    let layers: Vec<Layer> = Effect::ALL.into_iter().filter_map(everywhere).collect();
    let drawn = app.small(1, &loaded, SmallPictures::Each(layers.clone()));
    let pictures = Effect::ALL.map(|effect| {
        let at = layers.iter().position(|l| l.effect == effect);
        (effect, at.and_then(|at| drawn[at].clone()))
    });
    let ours = effects_picture("Effects, front", &pictures, &[]).unwrap();
    let theirs = look(&session, json!({ "effects": "choices" })).await;
    assert!(ours == theirs.files[0], "the choices look different");

    // Brushed on in the app.
    let clean = app.painted(&loaded, true);
    let mut own = brushing(Effect::Mud, &loaded);
    own.how_much = HowMuch::Lot;
    own.stroke(&[[0.2, 0.5], [0.8, 0.5]], 0.15);
    let added = app.save_effect(&mut own, &loaded);
    let read = read_knight(&session).await;
    same_effects(&added, &read.data);
    assert_eq!(read.data["effects"][0]["how_much"], "lot");
    assert_eq!(
        read.data["effects"][0]["shows_on"],
        json!(["cloak", "armour"])
    );
    let with = app.painted(&added, true);
    assert!(with != clean);
    assert!(with == look(&session, json!({ "painted": true })).await.files[0]);
    assert!(app.painted(&added, false) == clean);
    assert!(clean == look(&session, json!({ "clean": true })).await.files[0]);

    // The same three amounts.
    let layer = added
        .stored
        .project
        .layers(&added.view.plan, "front")
        .remove(0);
    let drawn = app.small(2, &added, SmallPictures::Amounts(layer));
    let drawn: Vec<_> = drawn.into_iter().flatten().collect();
    let drawn = drawn.try_into().unwrap();
    let ours = amounts_picture("Mud, front", &drawn, Some(HowMuch::Lot)).unwrap();
    let theirs = look(&session, json!({ "effects": "mud" })).await;
    assert!(ours == theirs.files[0], "the amounts look different");

    // Erased in the app, and after taking that back, at the same place by the agent.
    let mut own = brushing(Effect::Mud, &added);
    own.erases = true;
    own.stroke(&[[0.7, 0.3], [0.7, 0.7]], 0.1);
    let erased = app.save_effect(&mut own, &added);
    let less = app.painted(&erased, true);
    assert!(less != with);
    assert!(less == look(&session, json!({ "painted": true })).await.files[0]);
    let undone = app.undo(&erased);
    same_effects(&undone, &read_knight(&session).await.data);
    assert!(app.painted(&undone, true) == with);
    let strokes = json!([{ "points": [[0.7, 0.3], [0.7, 0.7]], "radius": 0.1 }]);
    let less_of_it =
        json!({ "effects": [{ "effect": "mud", "not_on": [{ "strokes": strokes }] }] });
    let now = replan(&session, &app, less_of_it).await;
    assert!(app.painted(&now, true) == less);

    // Added by the agent. Why it does not show on the cloak is the same, until the app says that
    // the cloak is made of metal.
    let on = json!([{ "areas": ["cloak", "armour"] }]);
    let rust = json!({ "effects": [{ "effect": "rust", "on": on }] });
    let now = replan(&session, &app, rust).await;
    let read = read_knight(&session).await;
    same_effects(&now, &read.data);
    let rust = &read.data["effects"][0];
    assert_eq!(rust["effect"], "rust");
    assert_eq!(rust["skipped"][0]["reason"], json!({ "material": "cloth" }));
    let mut own = brushing(Effect::Rust, &now);
    own.materials.insert("cloak".into(), Some(Material::Metal));
    let now = app.save_effect(&mut own, &now);
    let read = read_knight(&session).await;
    same_effects(&now, &read.data);
    assert_eq!(read.data["areas"][0]["material"], "metal");
    assert_eq!(read.data["effects"][0]["skipped"], json!([]));

    // A paint in the app and a colour by the agent change only their own step.
    let before = read.data["effects"][0]["steps"].clone();
    let mut own = brushing(Effect::Rust, &now);
    own.step = Some(Step::Dark);
    own.take_colour(EffectColour::Paint(id("72.008")));
    let now = app.save_effect(&mut own, &now);
    let read = read_knight(&session).await;
    same_effects(&now, &read.data);
    let steps = &read.data["effects"][0]["steps"];
    let dark = &steps[0]["recommended"]["ingredients"];
    assert_eq!(dark[0]["paint"]["code"], "72.008");
    assert_eq!(steps[1], before[1]);
    let colour = json!({ "effect": "rust", "colours": { "light": "#C07030" } });
    let now = replan(&session, &app, json!({ "effects": [colour] })).await;
    let read = read_knight(&session).await;
    same_effects(&now, &read.data);
    assert_eq!(read.data["effects"][0]["steps"][0], steps[0]);
    assert_eq!(
        read.data["effects"][0]["steps"][1]["original_colour"],
        "#C07030"
    );

    // Paints that it needs are on the same list.
    let paints = json!({ "metal": { "code": "72.054" } });
    let chips = json!({ "effect": "chips", "on": [{ "areas": ["armour"] }], "paints": paints });
    let now = replan(&session, &app, json!({ "effects": [chips] })).await;
    let list = app.ask(Ask::Shopping(Some(ListFor::All)), |told| match told {
        Told::Shopping(ListFor::All, list) => Some(list.unwrap()),
        _ => None,
    });
    let theirs = session.call("project_shopping", json!({})).await.data;
    same_wants(&list.needed, &theirs["needed"]);
    same_wants(&list.optional, &theirs["optional"]);
    let is_for_chips = |w: &ProjectWant| w.needed_for.iter().any(|(_, at)| at.of.area().is_none());
    assert!(list.needed.iter().any(is_for_chips));

    // Removed on each side, and taken back by the agent.
    let change = brushing(Effect::Chips, &now).removal(&now.stored).unwrap();
    let removed = app.change(change);
    let read = read_knight(&session).await;
    same_effects(&removed, &read.data);
    assert_eq!(read.data["effects"].as_array().unwrap().len(), 2);
    let now = replan(&session, &app, json!({ "remove_effects": ["rust", "mud"] })).await;
    assert!(now.stored.project.effects.is_empty());
    let revision = read_knight(&session).await.data["revision"].clone();
    let back = json!({ "project": "Knight", "revision": revision });
    let back = app.follow(&session.call("project_undo", back).await);
    let read_again = read_knight(&session).await;
    same_effects(&back, &read_again.data);
    assert_eq!(read_again.data["effects"], read.data["effects"]);
}

/// A highlight is taken away in places, and the shadow comes and goes alone.
#[tokio::test]
async fn highlights_in_places_and_the_shadow_are_the_same() {
    let session = with_paints(&SHELF).await;
    let all = json!({ "steps": ["shadow", "base", "dry_brush"] });
    armoured(&session, all).await;
    let app = App::on(&session);
    let loaded = app.project(&only_folder(&session));
    let before = read_knight(&session).await;
    let everywhere = app.painted(&loaded, true);
    let colours = |data: &Value| -> Value {
        let steps = data["areas"][0]["steps"].as_array().unwrap().iter();
        steps
            .map(|s| json!([s["step"], s["recommended"]]))
            .collect()
    };

    let line = [[0.25, 0.2], [0.25, 0.8]];
    let mut own = opened(&app, 1, &loaded.stored, "cloak");
    own.brush_highlight(Some(Step::DryBrush));
    own.brush_over(&line, 0.1);
    let now = app.save_area(&mut own, &loaded.stored);
    let read = read_knight(&session).await;
    same_project(&now.view, &read.data);
    assert_eq!(read.data["areas"][0]["steps"][2]["painted"], "in_places");
    assert_eq!(colours(&read.data), colours(&before.data));
    let less = app.painted(&now, true);
    assert!(less != everywhere);
    assert!(less == look(&session, json!({ "painted": true })).await.files[0]);

    // The agent does the same after it was taken back.
    let undone = app.undo(&now);
    assert!(app.painted(&undone, true) == everywhere);
    let spots = json!({ "strokes": [{ "points": line, "radius": 0.1 }] });
    let leave_out = json!({ "name": "cloak", "leave_out": { "dry_brush": spots } });
    let now = replan(&session, &app, json!({ "areas": [leave_out] })).await;
    assert!(app.painted(&now, true) == less);
    let back = json!({ "name": "cloak", "leave_out": null });
    let now = replan(&session, &app, json!({ "areas": [back] })).await;
    assert!(app.painted(&now, true) == everywhere);

    // Without the shadow in the app, and only the shadow by the agent.
    let chosen = now.view.plan.areas[0].chosen();
    let mut own = opened(&app, 2, &now.stored, "cloak");
    own.switch(Step::Shadow, &chosen);
    let now = app.save_area(&mut own, &now.stored);
    let names = |data: &Value| {
        colours(data)
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s[0].clone())
            .collect::<Value>()
    };
    let read = read_knight(&session).await;
    same_project(&now.view, &read.data);
    assert_eq!(names(&read.data), json!(["base", "dry_brush"]));
    let only = json!({ "name": "cloak", "steps": ["shadow", "base"] });
    let now = replan(&session, &app, json!({ "areas": [only] })).await;
    same_project(&now.view, &read_knight(&session).await.data);
    assert_eq!(now.view.plan.areas[0].chosen(), [Step::Shadow]);
}

/// Name, end, pictures and deleting.
#[tokio::test]
async fn looking_after_a_project_is_the_same() {
    let session = with_paints(&SHELF).await;
    let front = knight(&session);
    let side = session.dir.path().join("side.png");
    image::RgbImage::from_pixel(64, 64, image::Rgb([200, 120, 90]))
        .save(&side)
        .unwrap();
    // The planned bases have the same lightness.
    let new = json!({
        "name": "Knight", "pictures": [{ "file": front, "label": "knight" }],
        "areas": [area("cloak", CLOAK, json!({})),
            { "name": "axe", "colours": { "base": "#777777" } },
            { "name": "belt", "colours": { "base": "#777777" } }],
    });
    let first = session.call("project_save", new).await;
    let app = App::beside(&session);
    let folder = only_folder(&session);
    let mut now = app.project(&folder).stored;
    let mut revision = first.data["revision"].clone();
    let picture = |label: &str, new: Option<&str>, kind| PictureChange {
        label: label.into(),
        new_label: new.map(str::to_owned),
        kind,
    };
    let side = PictureInput {
        file: Some(side),
        model: None,
        label: "side".into(),
        kind: PictureKind::Reference,
    };
    let edits = [
        ProjectEdit {
            add_pictures: vec![side.clone()],
            ..Default::default()
        },
        ProjectEdit {
            change_pictures: vec![picture("side", Some("left"), None)],
            ..Default::default()
        },
        ProjectEdit {
            change_pictures: vec![picture("left", None, Some(PictureKind::Progress))],
            ..Default::default()
        },
        ProjectEdit {
            remove_pictures: vec!["left".into()],
            ..Default::default()
        },
        ProjectEdit {
            finished: Some(true),
            ..Default::default()
        },
        ProjectEdit {
            finished: Some(false),
            ..Default::default()
        },
        ProjectEdit {
            rename: Some("Paladin".into()),
            ..Default::default()
        },
    ];
    let inputs = [
        json!({ "add_pictures": [{ "file": side.file, "label": "side" }] }),
        json!({ "change_pictures": [{ "label": "side", "new_label": "left" }] }),
        json!({ "change_pictures": [{ "label": "left", "kind": "progress" }] }),
        json!({ "remove_pictures": ["left"] }),
        json!({ "finished": true }),
        json!({ "finished": false }),
        json!({ "rename": "Paladin" }),
    ];
    for (edit, mut input) in edits.into_iter().zip(inputs) {
        input["project"] = json!(now.project.name);
        input["revision"] = revision;
        let loaded = app.change(ProjectChange {
            seen: now,
            touches: Vec::new(),
            change: Change::Edit(Box::new(edit)),
        });
        let theirs = session.call("project_update", input).await;
        app.saved_the_same_as(&session);
        let opened = json!({ "project": loaded.stored.project.name });
        let opened = session.call("project_open", opened).await;
        same_project(&loaded.view, &opened.data);
        let alike = &loaded.view.plan.alike;
        assert!(!alike.is_empty());
        assert_eq!(json!(alike), opened.data["alike"]);
        revision = theirs.data["revision"].clone();
        now = loaded.stored;
    }

    let deleted = app.ask(Ask::Delete(1, now), |told| match told {
        Told::Deleted(1, deleted) => Some(deleted.unwrap()),
        _ => None,
    });
    let input = json!({ "project": "Paladin", "revision": revision });
    let theirs = session.call("project_delete", input).await;
    assert_eq!(json!(deleted.name), theirs.data["name"]);
    assert_eq!(json!(deleted.pictures), theirs.data["deleted_pictures"]);
    assert_eq!(json!(deleted.left), theirs.data["left"]);
    app.saved_the_same_as(&session);
}

fn only_folder(session: &Session) -> String {
    let folders = fs::read_dir(session.dir.path().join("projects")).unwrap();
    let mut folders = folders.map(|f| f.unwrap()).filter(|f| f.path().is_dir());
    folders.next().unwrap().file_name().into_string().unwrap()
}

/// Changes of one step, and the colours of a mix before it is used.
#[tokio::test]
async fn recipes_and_mixes_are_the_same() {
    let session =
        with_paints(&[&SHELF[..], &["72.019", "72.118", "72.050", "72.022"]].concat()).await;
    let front = knight(&session);
    let new = json!({
        "name": "Knight", "pictures": [{ "file": front, "label": "knight" }],
        "areas": [area("cloak", CLOAK, json!({})), area("armour", ARMOUR, json!({}))],
    });
    let mut theirs = session.call("project_save", new).await;
    let app = App::beside(&session);
    let folders = fs::read_dir(session.dir.path().join("projects")).unwrap();
    let mut folders = folders.map(|f| f.unwrap()).filter(|f| f.path().is_dir());
    let folder = folders.next().unwrap().file_name();
    let mut now = app.project(folder.to_str().unwrap());
    let paints = app.paints();
    let at = StepAt::area("cloak", Step::Base);
    let part = |code: &str, drops| MixPart {
        paint: id(code),
        drops,
    };
    let list = |parts: &[MixPart]| -> Value {
        let one = |p: &MixPart| json!({ "paint": vallejo(&p.paint.code), "drops": p.drops });
        parts.iter().map(one).collect()
    };
    let own = [part("72.021", 2), part("72.001", 2), part("72.051", 1)];

    // Before anything is saved.
    let step = now.view.plan.areas[0].steps.iter();
    let step = step.clone().find(|s| s.step == Step::Base).unwrap();
    let mix = Mixing::new(own.to_vec());
    let mix = mix.result(&paints, step.result.target.lab()).unwrap();
    let wanted = json!({ "project": "Knight", "area": "cloak", "step": "base" });
    let input = json!({ "ingredients": list(&own), "wanted": wanted });
    let tried = session.call("mix_try", input).await.data;
    let same = |predicted, compared: &Option<Compared>, tool: &Value| {
        let compared = compared.as_ref().unwrap();
        assert_eq!(json!(screen_hex(predicted)), tool["predicted_hex"]);
        assert_eq!(json!(compared.verdict), tool["verdict"]);
        let words = compared.difference.as_ref().map(ToString::to_string);
        assert_eq!(json!(words), tool["difference"]);
    };
    same(mix.predicted, &mix.compared, &tried);
    assert_eq!(
        json!(screen_hex(mix.wanted.unwrap())),
        tried["wanted"]["hex"]
    );
    let more = tried["one_more_drop"].as_array().unwrap();
    assert_eq!((mix.one_more.len(), more.len()), (3, 3));
    for (app, tool) in mix.one_more.iter().zip(more) {
        assert_eq!(json!(app.paint.label()), tool["paint"]);
        same(app.predicted, &app.compared, tool);
    }

    let ready = parts_of(&step.result.alternatives[0]);
    let recipe = |parts: &[MixPart]| json!({ "recipes": [{ "area": "cloak", "step": "base", "ingredients": list(parts) }] });
    let point = [0.75, 0.5];
    for number in 1..=4 {
        let stored = &now.stored;
        let (change, tool, mut input) = match number {
            1 => (
                recipe_change(stored, &at, &ready),
                "project_update",
                recipe(&ready),
            ),
            2 => (
                recipe_change(stored, &at, &own),
                "project_update",
                recipe(&own),
            ),
            _ => {
                let colour = if number == 3 {
                    colour_at(&stored.project.pictures[0], point)
                } else {
                    colour_of(id("72.008").find(&paints).unwrap()).unwrap()
                };
                let mut colours = json!({});
                for step in &stored.project.areas[0].steps {
                    let name = json!(step.step);
                    colours[name.as_str().unwrap()] = json!(step.original_colour);
                }
                colours["base"] = colour.clone();
                let areas = json!([{ "name": "cloak", "colours": colours }]);
                (
                    colour_change(stored, &at, colour).unwrap(),
                    "project_replan",
                    json!({ "areas": areas }),
                )
            }
        };
        input["project"] = json!("Knight");
        input["revision"] = theirs.data["revision"].clone();
        now = app.change(change);
        theirs = session.call(tool, input).await;
        app.saved_the_same_as(&session);
        let opened = session.call("project_open", json!({ "project": "Knight" }));
        same_project(&now.view, &opened.await.data);
    }
}

/// What the shelf would change, and what the app is told about it.
fn compared(app: &App) -> Vec<StepChange> {
    app.wait(|told| match told {
        Told::Compared(_, changes) => Some(changes),
        _ => None,
    })
}

#[track_caller]
fn same_offers(app: &[StepChange], tool: &Value) {
    let tool = tool["changes"].as_array().unwrap();
    assert_eq!(app.len(), tool.len());
    for (own, theirs) in app.iter().zip(tool) {
        assert_eq!(json!(own.at.of.area()), theirs["area"]);
        assert_eq!(json!(own.at.step), theirs["step"]);
        assert_eq!(json!(own.kind), theirs["change"]);
        assert_eq!(json!(own.declined), theirs["declined"]);
        for (own, theirs) in
            [(&own.before, "before"), (&own.after, "after")].map(|(own, name)| (own, &theirs[name]))
        {
            match own {
                Some(own) => {
                    let result = &own.result;
                    assert_eq!(json!(result.advice), theirs["advice"]);
                    let recommended = result.recommended.as_ref().map(recipe);
                    assert_eq!(json!(recommended), theirs["recommended"]);
                    let suggested = result.suggested.as_ref().map(|s| &s.paint);
                    assert_eq!(json!(suggested), theirs["suggested"]);
                }
                None => assert!(theirs.is_null()),
            }
        }
    }
}

#[track_caller]
fn same_wants(own: &[ProjectWant], theirs: &Value) {
    let own = own.iter().map(|w| {
        let reasons = w.needed_for.iter().map(|(project, at)| {
            let mut reason = json!(at);
            reason["project"] = json!(project);
            reason
        });
        json!({ "paint": w.paint, "for": reasons.collect::<Vec<_>>() })
    });
    assert_eq!(json!(own.collect::<Vec<_>>()), *theirs);
}

#[tokio::test]
async fn offers_and_the_shopping_list_are_the_same() {
    let session = with_paints(&SHELF).await;
    let front = knight(&session);
    let new = json!({
        "name": "Knight", "pictures": [{ "file": front, "label": "knight" }],
        "areas": [area("cloak", CLOAK, json!({})), area("armour", ARMOUR, json!({})),
            { "name": "axe", "paint": vallejo("72.056") }],
    });
    session.call("project_save", new).await;
    for code in ["72.001", "72.021"] {
        let gone = json!({ "paint": vallejo(code), "owned": false });
        session.call("shelf_update", gone).await;
    }
    let today = |revision: &Value, more: Value| {
        let mut input = json!({ "project": "Knight", "revision": revision, "use_shelf": true });
        let more = more.as_object().unwrap().clone();
        input.as_object_mut().unwrap().extend(more);
        input
    };

    for keep in [true, false] {
        let app = App::beside(&session);
        let folders = fs::read_dir(session.dir.path().join("projects")).unwrap();
        let mut folders = folders.map(|f| f.unwrap()).filter(|f| f.path().is_dir());
        let folder = folders.next().unwrap().file_name().into_string().unwrap();
        let loaded = app.project(&folder);
        let changes = compared(&app);
        let opened = session.call("project_open", json!({ "project": "Knight" }));
        let revision = opened.await.data["revision"].clone();
        let preview = today(&revision, json!({ "preview": true }));
        let preview = session.call("project_replan", preview).await.data;
        same_offers(&changes, &preview);
        // The second time, all of them are declined.
        let known: Vec<_> = changes
            .iter()
            .map(|c| (c.at.to_string(), c.kind, c.declined))
            .collect();
        assert!(
            known.len() > 1 && known.iter().all(|c| c.2 != keep),
            "{known:?}"
        );

        let offers: Vec<_> = changes.iter().collect();
        let now = app.change(offer_change(&loaded.stored, &offers, keep));
        let input = today(&revision, json!({ "keep": keep }));
        session.call("project_replan", input).await;
        app.saved_the_same_as(&session);
        let opened = session.call("project_open", json!({ "project": "Knight" }));
        same_project(&now.view, &opened.await.data);

        for (of, names) in [
            (ListFor::All, json!([])),
            (ListFor::Project(folder), json!(["Knight"])),
        ] {
            let list = app.ask(Ask::Shopping(Some(of.clone())), |told| match told {
                Told::Shopping(own, list) if own == of => Some(list.unwrap()),
                _ => None,
            });
            let theirs = session.call("project_shopping", json!({ "projects": names }));
            let theirs = theirs.await.data;
            assert!(!list.needed.is_empty());
            same_wants(&list.needed, &theirs["needed"]);
            same_wants(&list.optional, &theirs["optional"]);
        }
    }
}

/// Both sides work on the same files.
#[tokio::test]
async fn a_project_goes_on_from_one_side_to_the_other() {
    let session = with_paints(&SHELF).await;
    let front = PathBuf::from(knight(&session));
    let app = App::on(&session);
    let picture = PictureInput {
        file: Some(front),
        model: None,
        label: "knight".into(),
        kind: PictureKind::Reference,
    };
    let new = NewProject {
        name: "Knight".into(),
        pictures: vec![picture],
        ..Default::default()
    };
    let folder = app.ask(Ask::Create(1, new), |told| match told {
        Told::Created(1, stored) => Some(stored.unwrap().folder()),
        _ => None,
    });
    let now = app.project(&folder).stored;
    let shown = now.project.pictures[0].clone();
    let mut own = Outlining::new(1, &shown.id);
    let ask = own.show(&now, &shown);
    app.sketch(&mut own, ask);
    let ask = own.mark(vec![[0.1, 0.2], [0.3, 0.7]], 0.02);
    app.sketch(&mut own, ask);
    own.name = "cloak".into();
    let loaded = app.save_area(&mut own, &now);

    // The agent sees it, and adds another area to it.
    let opened = json!({ "project": "Knight" });
    let opened = session.call("project_open", opened).await;
    same_project(&loaded.view, &opened.data);
    let input = json!({
        "project": "Knight", "revision": opened.data["revision"],
        "areas": [area("armour", ARMOUR, json!({ "surface": "flat" }))],
    });
    let changed = session.call("project_replan", input).await;
    let loaded = app.follow(&changed);

    // And the app goes on from there.
    let mut own = Outlining::new(2, &shown.id);
    own.show(&loaded.stored, &shown);
    own.name = "belt".into();
    own.take_paint(id("72.021"), true);
    let loaded = app.save_area(&mut own, &loaded.stored);
    let names: Vec<_> = loaded
        .stored
        .project
        .areas
        .iter()
        .map(|a| a.name())
        .collect();
    assert_eq!(names, ["cloak", "armour", "belt"]);

    // Each side marks steps, and no step is lost or done twice.
    let all = |project: &Project| -> Vec<_> {
        let steps = project.areas.iter().flat_map(|a| {
            let own = a.steps.iter();
            own.map(|s| (a.name().to_owned(), s.step, s.done, s.recipe.clone()))
        });
        steps.collect()
    };
    let before = all(&loaded.stored.project);
    let input = json!({ "done": [{ "area": "cloak" }] });
    let loaded = app.change(marks(&loaded.stored, &input));
    let input = json!({
        "project": "Knight", "revision": loaded.stored.revision.to_string(),
        "done": [{ "area": "armour" }],
    });
    session.call("project_update", input).await;
    let now = app.project(&folder).stored;
    let input = json!({ "done": [{ "area": "belt" }] });
    let mut change = marks(&now, &input);
    let Change::Edit(edit) = &mut change.change else {
        panic!("{change:?}");
    };
    edit.finished = Some(true);
    let loaded = app.change(change);
    let after = all(&loaded.stored.project);
    assert_eq!(before.len(), after.len());
    for (old, new) in before.iter().zip(&after) {
        assert!(!old.2 && new.2, "{new:?}");
        assert_eq!((&old.0, old.1, &old.3), (&new.0, new.1, &new.3));
    }
    let opened = json!({ "project": "Knight" });
    let opened = session.call("project_open", opened).await;
    same_project(&loaded.view, &opened.data);
    assert_eq!(opened.data["finished"], true);
    let progress = &opened.data["progress"];
    assert_eq!(progress["done"], progress["total"]);
}

#[tokio::test]
async fn the_shelf_is_the_same() {
    let session = with_paints(&SHELF).await;
    let app = App::beside(&session);

    let mut state = State::default();
    state.shelf.paints = Some(Ok(app.paints()));
    let words = |_: ProductType| String::new();
    let found = state.found(words).unwrap();
    let mut own: Vec<_> = found.groups.iter().flat_map(|g| g.1.clone()).collect();
    own.sort_by_key(|p| &p.code);
    let list = session.call("shelf_list", json!({})).await;
    let mut theirs = list.data["paints"].as_array().unwrap().clone();
    theirs.sort_by_key(|p| p["code"].as_str().unwrap().to_owned());
    assert_eq!(json!(own), json!(theirs));

    for query in [
        "72.02",
        "magic blue",
        "wash black",
        "metal",
        "game color green",
    ] {
        state.shelf.query = query.into();
        let found = state.found(words).unwrap();
        let own = found.groups.iter().flat_map(|g| g.1.clone());
        let mut own: Vec<_> = own.chain(found.not_owned).map(|p| &p.code).collect();
        own.sort();
        let input = json!({ "query": query, "limit": 2000 });
        let theirs = session.call("paint_search", input).await;
        let theirs = theirs.data["paints"].as_array().unwrap().iter();
        let mut theirs: Vec<_> = theirs.map(|p| p["code"].as_str().unwrap()).collect();
        theirs.sort_unstable();
        assert!(!own.is_empty(), "{query}");
        assert_eq!(own, theirs, "{query}");
    }

    let known = NewPaint {
        paint: id("72.010").to_ref(),
        ..Default::default()
    };
    let own = NewPaint {
        paint: PaintRef {
            vendor: Some("Other".into()),
            code: Some("M-1".into()),
            name: Some("Moss Dream".into()),
        },
        details: Details {
            product_type: Some(ProductType::Matte),
            chart_colour: Some(Colour::parse(&json!("#2F6F73")).unwrap()),
            ..Default::default()
        },
    };
    let warpaint = NewPaint {
        paint: PaintRef {
            vendor: Some("The Army Painter".into()),
            code: Some("WP3003".into()),
            name: None,
        },
        ..Default::default()
    };
    let theirs = json!([
        vallejo("72.010"),
        {
            "vendor": "Other", "code": "M-1", "name": "Moss Dream",
            "details": { "product_type": "matte", "chart_colour": "#2F6F73" },
        },
        { "vendor": "The Army Painter", "code": "WP3003" },
    ]);
    for (new, theirs) in [known, own, warpaint]
        .into_iter()
        .zip(theirs.as_array().unwrap())
    {
        let outcome = app.ask(Ask::Add(Box::new(new)), |told| match told {
            Told::Added(added) => Some(added.unwrap()),
            _ => None,
        });
        let answer = session
            .call("shelf_add", json!({ "paints": [theirs] }))
            .await;
        assert_eq!(json!(outcome), answer.data["paints"][0]);
        app.saved_the_same_as(&session);
    }

    for owned in [false, true] {
        let updated = app.ask(Ask::Own(id("72.021"), owned), |told| match told {
            Told::Owned(updated) => Some(updated.unwrap()),
            _ => None,
        });
        let input = json!({ "paint": vallejo("72.021"), "owned": owned });
        let answer = session.call("shelf_update", input).await;
        assert_eq!(json!(updated), answer.data);
        app.saved_the_same_as(&session);
    }
}

fn ways(app: &App, code: &str) -> Box<Ways> {
    let paint = id(code);
    app.catch_up();
    app.ask(
        Ask::Ways(Some((paint.clone(), ListFor::All))),
        |told| match told {
            Told::Ways(of, _, ways) if of == paint => Some(ways.unwrap()),
            _ => None,
        },
    )
}

#[track_caller]
fn same_ways(own: &Ways, theirs: &Value) {
    let steps = own.needing.steps.iter().map(|s| {
        let mut step = json!(s.at);
        step["project"] = json!(s.project);
        step["wanted"] = json!(screen_hex(s.wanted.colour));
        step
    });
    assert_eq!(json!(steps.collect::<Vec<_>>()), theirs["steps"]);
    let projects = own.needing.projects.iter();
    let projects = projects.map(|p| json!({ "project": p.name, "revision": p.revision }));
    assert_eq!(json!(projects.collect::<Vec<_>>()), theirs["revisions"]);
    let ways = theirs["ways"].as_array().unwrap();
    assert_eq!(own.found.ways.len(), ways.len());
    for (own, theirs) in own.found.ways.iter().zip(ways) {
        assert_eq!(json!(own.kind), theirs["way"]);
        match &own.instead {
            Instead::Paint(paint) => assert_eq!(json!(paint), theirs["paint"]),
            Instead::Mix(_) => assert_eq!(theirs["paint"], json!(null)),
        }
        let recipes: Vec<_> = match &own.instead {
            Instead::Paint(_) => own.mixed.iter().map(|(_, recipe)| recipe).collect(),
            Instead::Mix(recipes) => recipes.iter().collect(),
        };
        let theirs_mixed = theirs["recipes"].as_array();
        assert_eq!(recipes.len(), theirs_mixed.map_or(0, Vec::len));
        for (own, theirs) in recipes.into_iter().zip(theirs_mixed.into_iter().flatten()) {
            for (field, value) in recipe(own).as_object().unwrap() {
                assert_eq!(*value, theirs[field], "{field}");
            }
        }
        let difference = own.furthest.as_ref().and_then(|f| f.difference());
        assert_eq!(json!(difference), theirs["difference"]);
    }
}

/// Two projects that need a paint that is mixed, and one that is not.
async fn two_projects(session: &Session) {
    let own = |owned: bool| json!({ "paint": vallejo("72.024"), "owned": owned });
    session.call("shelf_update", own(true)).await;
    for name in ["Knight", "Paladin"] {
        let input = json!({ "name": name, "picture": knight(session), "areas": [
            area("cloak", CLOAK, json!({ "paint": vallejo("72.024") })),
            { "name": "axe", "paint": vallejo("72.056") },
        ] });
        session.call("project_save", input).await;
    }
    // Nobody would need it if there had been only the mix from the start.
    session.call("shelf_update", own(false)).await;
}

fn mark(app: &App, code: &str, unavailable: bool) {
    app.ask(Ask::CannotGet(id(code), unavailable), |told| match told {
        Told::ShelfSaved(saved) => Some(saved),
        _ => None,
    })
    .unwrap();
}

fn replaced(app: &App, number: u64, ask: Ask) -> Vec<Seen> {
    let done = app.ask(ask, |told| match told {
        Told::Replaced(n, done) if n == number => Some(done.unwrap()),
        _ => None,
    });
    assert!(done.left_out.is_empty(), "{done:?}");
    done.projects
}

#[tokio::test]
async fn doing_without_a_paint_is_the_same() {
    let session = with_paints(&SHELF).await;
    two_projects(&session).await;
    let app = App::beside(&session);
    let mut taken = Vec::new();
    let mut number = 0;
    for code in ["72.024", "72.056"] {
        for unavailable in [true, false, true] {
            mark(&app, code, unavailable);
            let input = json!({ "paint": vallejo(code), "unavailable": unavailable });
            session.call("shelf_update", input).await;
            app.saved_the_same_as(&session);
        }
        let input = json!({ "paint": vallejo(code) });
        let found = session.call("paint_replacements", input).await.data;
        let own = ways(&app, code);
        same_ways(&own, &found);
        assert_eq!(own.needing.projects.len(), 2, "{code}");
        for way in &own.found.ways {
            // Each way starts from the projects as they were before it.
            let now = ways(&app, code);
            number += 1;
            let what = Box::new((own.found.paint.clone(), way.taken()));
            let ask = Ask::Replace(number, what, now.needing.projects.clone());
            let changed = replaced(&app, number, ask);
            assert_eq!(changed.len(), 2);
            for project in ["Knight", "Paladin"] {
                let input = json!({ "paint": vallejo(code), "projects": [project] });
                let now = session.call("paint_replacements", input).await.data;
                let input = json!({
                    "project": project, "revision": now["revisions"][0]["revision"],
                    "replace": { "paint": vallejo(code), "with": way.kind },
                });
                session.call("project_update", input).await;
            }
            app.saved_the_same_as(&session);

            number += 1;
            let back = replaced(&app, number, Ask::TakeBack(number, changed));
            assert_eq!(back.len(), 2);
            for project in ["Knight", "Paladin"] {
                let opened = json!({ "project": project });
                let opened = session.call("project_open", opened).await.data;
                let input = json!({ "project": project, "revision": opened["revision"] });
                session.call("project_undo", input).await;
            }
            app.saved_the_same_as(&session);
            taken.push(way.kind);
        }
    }
    for kind in [WayKind::Mix, WayKind::SameSeries, WayKind::OtherSeries] {
        assert!(taken.contains(&kind), "{kind:?} of {taken:?}");
    }
}

/// The shadow is mixed from owned paints, and the base waits for the pure paint.
#[tokio::test]
async fn a_pure_paint_with_a_mix_for_the_shadow_is_the_same() {
    let session = with_paints(&[&SHELF[..], &["72.035", "72.039"]].concat()).await;
    let moon = vallejo("72.005");
    let input = json!({ "name": "Lion", "picture": knight(&session), "areas": [
        { "name": "mane", "surface": "textured", "paint": moon,
            "colours": { "shadow": { "lab": [62.6, 5.1, 60.4] } } },
    ] });
    session.call("project_save", input).await;
    let input = json!({ "paint": moon, "owned": false });
    session.call("shelf_update", input).await;
    let app = App::beside(&session);

    let found = session.call("paint_replacements", json!({ "paint": moon }));
    let found = found.await;
    let mixed = "\n  - Lion mane shadow is mixed from owned paints: ";
    assert!(found.text.contains(mixed), "{}", found.text);
    let found = found.data;
    let own = ways(&app, "72.005");
    same_ways(&own, &found);
    let pure = own.found.way(WayKind::OtherSeries).unwrap();
    assert_eq!(pure.mixed.len(), 1);

    let what = Box::new((own.found.paint.clone(), pure.taken()));
    replaced(&app, 1, Ask::Replace(1, what, own.needing.projects.clone()));
    let input = json!({
        "project": "Lion", "revision": found["revisions"][0]["revision"],
        "replace": { "paint": moon, "with": "other_series" },
    });
    session.call("project_update", input).await;
    app.saved_the_same_as(&session);
}

/// Both sides work on the same files.
#[tokio::test]
async fn a_paint_is_marked_on_one_side_and_replaced_on_the_other() {
    let session = with_paints(&SHELF).await;
    two_projects(&session).await;
    let app = App::on(&session);
    let gold = id("72.056");
    let is_marked = |paints: &[ResolvedPaint]| gold.find(paints).unwrap().unavailable;
    assert!(!is_marked(&app.paints()));

    // Nobody asks the app to look.
    let agent_marks = async |unavailable: bool| {
        let input = json!({ "paint": vallejo("72.056"), "unavailable": unavailable });
        session.call("shelf_update", input).await;
        let start = Instant::now();
        app.wait(|told| match told {
            Told::Shelf(paints) => (is_marked(&paints.unwrap()) == unavailable).then_some(()),
            _ => None,
        });
        assert!(start.elapsed() < Duration::from_secs(2));
    };
    agent_marks(true).await;
    agent_marks(false).await;
    mark(&app, "72.056", true);
    let shelf = session.call("shelf_list", json!({})).await;
    assert_eq!(shelf.data["unavailable"][0]["code"], "72.056");

    // Taken in the app, and taken back by the agent.
    let before = ways(&app, "72.056");
    let pure = before.found.way(WayKind::OtherSeries).unwrap();
    let what = Box::new((before.found.paint.clone(), pure.taken()));
    let projects = before.needing.projects.clone();
    let changed = replaced(&app, 1, Ask::Replace(1, what, projects));
    let Instead::Paint(new) = &pure.instead else {
        panic!("{pure:?}");
    };
    for project in &changed {
        let opened = json!({ "project": project.name });
        let opened = session.call("project_open", opened).await.data;
        assert_eq!(opened["revision"], project.revision);
        let axe = opened["areas"][1]["steps"][0].to_string();
        assert!(axe.contains(&*new.code), "{axe}");
        let input = json!({ "project": project.name, "revision": project.revision });
        session.call("project_undo", input).await;
    }
    let now = ways(&app, "72.056");
    assert_eq!(now.needing.steps.len(), before.needing.steps.len());

    // Taken by the agent, and taken back in the app.
    let mut changed = Vec::new();
    for project in &now.needing.projects {
        let input = json!({
            "project": project.name, "revision": project.revision,
            "replace": { "paint": vallejo("72.056"), "with": "same_series" },
        });
        let answer = session.call("project_update", input).await;
        changed.push(Seen {
            name: project.name.clone(),
            revision: answer.data["revision"].as_str().unwrap().into(),
        });
    }
    assert!(ways(&app, "72.056").needing.steps.is_empty());
    replaced(&app, 2, Ask::TakeBack(2, changed));
    let input = json!({ "paint": vallejo("72.056") });
    let found = session.call("paint_replacements", input).await.data;
    same_ways(&ways(&app, "72.056"), &found);
    assert_eq!(
        found["steps"].as_array().unwrap().len(),
        before.needing.steps.len()
    );
}

#[tokio::test]
async fn kinds_of_paint_are_the_same() {
    let session = with_paints(&SHELF).await;
    let app = App::on(&session);
    let mut state = State::default();
    let words = |_: ProductType| String::new();
    for (kind, used) in [
        (ProductType::Ink, false),
        (ProductType::Airbrush, true),
        (ProductType::Ink, true),
        (ProductType::Airbrush, false),
    ] {
        // One is set in the app, the next one by the agent.
        if used {
            session.call("shelf_kinds", json!({ "on": [kind] })).await;
        } else {
            app.ask(Ask::UseKind(kind, false), |told| match told {
                Told::ShelfSaved(saved) => Some(saved),
                _ => None,
            })
            .unwrap();
        }
        app.catch_up();
        state.shelf.paints = Some(Ok(app.paints()));
        let theirs = session.call("shelf_kinds", json!({})).await.data;
        let theirs = theirs["kinds"].as_array().unwrap();
        for (kind, used) in state.kinds() {
            let kind = theirs.iter().find(|k| k["type"] == json!(kind));
            assert_eq!(kind.unwrap()["used"], used);
        }
        assert!(state.kinds().contains(&(kind, used)));
        for (query, all_kinds) in [("ink", false), ("ink", true), ("air", false), ("air", true)] {
            state.shelf.query = query.into();
            state.all_kinds = all_kinds;
            let found = state.found(words).unwrap();
            let own = found.groups.iter().flat_map(|g| g.1.clone());
            let own = own.chain(found.not_owned.iter().copied());
            let mut own: Vec<_> = own.map(|p| (&*p.vendor, &*p.code)).collect();
            own.sort_unstable();
            let input = json!({ "query": query, "limit": 3000, "all_kinds": all_kinds });
            let theirs = session.call("paint_search", input).await.data;
            assert_eq!(found.left_out, theirs["left_out"]);
            let theirs = theirs["paints"].as_array().unwrap().iter();
            let text = |p: &'_ Value, field| p[field].as_str().unwrap().to_owned();
            let theirs = theirs.map(|p| (text(p, "vendor"), text(p, "code")));
            let mut theirs: Vec<_> = theirs.collect();
            theirs.sort_unstable();
            let theirs: Vec<_> = theirs.iter().map(|(v, c)| (&**v, &**c)).collect();
            assert_eq!(own, theirs, "{query}");
        }
    }
}

/// By a code, by a paint, and by a place in a picture, without any project.
#[tokio::test]
async fn recipes_of_any_colour_are_the_same() {
    let session = with_paints(&SHELF).await;
    let front = knight(&session);
    let app = App::beside(&session);
    let opened = app.ask(Ask::OpenColour(front.clone().into()), |told| match told {
        Told::ColourOpened(opened) => Some(opened.unwrap()),
        _ => None,
    });
    let code = |text: &str| Want::Colour(Colour::parse(&json!(text)).unwrap().lab());
    let point = |at| Want::Point(opened.picture.clone(), at);
    let at = |at: [f64; 2]| json!({ "point": { "picture": front, "at": at } });
    let wants = [
        (code("#1c3557"), json!({ "colour": "#1c3557" })),
        (code("#ff00ff"), json!({ "colour": "#ff00ff" })),
        (
            Want::Paint(id("72.022")),
            json!({ "paint": vallejo("72.022") }),
        ),
        (
            Want::Paint(id("72.021")),
            json!({ "paint": vallejo("72.021") }),
        ),
        (
            Want::Paint(id("73.201")),
            json!({ "paint": vallejo("73.201") }),
        ),
        (point([0.25, 0.5]), at([0.25, 0.5])),
        (point([0.8, 0.31]), at([0.8, 0.31])),
    ];
    for (number, (want, target)) in (1..).zip(wants) {
        let own = app.ask(Ask::Recipes(Some((number, want))), |told| match told {
            Told::Recipes(of, result) if of == number => Some(result.unwrap()),
            _ => None,
        });
        let answer = session.find(json!([target])).await;
        same_result(&own, &answer.data["results"][0]);
    }
}

#[tokio::test]
async fn waiting_for_a_paint_to_buy_is_the_same() {
    let session = with_paints(&core::PAINTER).await;
    let far = |name: &str, at: [f64; 4], colour: &str| {
        let more = json!({ "steps": ["base"], "colours": { "base": colour } });
        area(name, at, more)
    };
    let areas = [
        far("night", CLOAK, "#130747"),
        far("gem", ARMOUR, "#00FF40"),
    ];
    let plan = json!({ "name": "Vader", "picture": knight(&session), "areas": areas });
    session.call("project_save", plan).await;
    let app = App::beside(&session);
    let mut theirs = open(&session).await;
    let mut now = app.project(&only_folder(&session));
    same_project(&now.view, &theirs.data);

    // Pure, and in a mix.
    for (index, name, parts) in [(1, "night", 1), (0, "gem", 2)] {
        let at = StepAt::area(name, Step::Base);
        let areas = &now.view.plan.areas;
        let step = &areas.iter().find(|a| a.name == name).unwrap().steps[0];
        let closer = &step.result.closer[index];
        assert_eq!(closer.ingredients.len(), parts);
        let reference = |p: &ResolvedPaint| json!({ "vendor": p.vendor, "code": p.code });
        let mut buy = json!({ "area": name, "step": "base" });
        for part in &closer.ingredients {
            if part.paint.owned {
                buy["with"]["paint"] = reference(&part.paint);
                buy["with"]["paint_drops"] = json!(part.drops);
            } else {
                buy["paint"] = reference(&part.paint);
                if parts > 1 {
                    buy["with"]["drops"] = json!(part.drops);
                }
            }
        }
        let change = buy_change(&now.stored, &at, closer).unwrap();
        now = app.change(change);
        let input = json!({
            "project": "Vader", "revision": theirs.data["revision"], "buy": [buy],
        });
        session.call("project_update", input).await;
        theirs = open(&session).await;
        same_project(&now.view, &theirs.data);
        let areas = &now.view.plan.areas;
        let step = &areas.iter().find(|a| a.name == name).unwrap().steps[0];
        assert!(paint_desktop::state::waits_for_paint(step));
    }
    now = app.undo(&now);
    let undo = json!({ "project": "Vader", "revision": theirs.data["revision"] });
    session.call("project_undo", undo).await;
    same_project(&now.view, &open(&session).await.data);
}

#[tokio::test]
async fn a_paint_that_the_agent_took_shows_in_the_open_app() {
    let session = with_paints(&core::PAINTER).await;
    let more = json!({ "steps": ["base"], "colours": { "base": "#130747" } });
    let plan = json!({ "name": "Vader", "picture": knight(&session),
        "areas": [area("night", CLOAK, more)] });
    session.call("project_save", plan).await;
    let app = App::on(&session);
    app.project(&only_folder(&session));
    let theirs = open(&session).await;
    let offered = &theirs.data["areas"][0]["steps"][0]["closer"][0]["paint"];
    let buy = json!([{ "area": "night", "step": "base",
        "paint": { "vendor": offered["vendor"], "code": offered["code"] } }]);
    let input = json!({ "project": "Vader", "revision": theirs.data["revision"], "buy": buy });
    session.call("project_update", input).await;
    let start = Instant::now();
    let name = app.wait(|told| match told {
        Told::Project(_, loaded) => {
            let step = loaded.unwrap()?.view.plan.areas[0].steps[0].clone();
            step.result.suggested.map(|s| s.paint.code)
        }
        _ => None,
    });
    assert_eq!(json!(name), offered["code"]);
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[tokio::test]
async fn the_paints_worth_a_swatch_are_the_same() {
    let session = with_paints(&SHELF).await;
    let areas = [
        area("cloak", CLOAK, json!({})),
        area("armour", ARMOUR, json!({})),
    ];
    let plan = json!({ "name": "Knight", "picture": knight(&session), "areas": areas });
    session.call("project_save", plan).await;
    let app = App::beside(&session);
    let own = app.ask(Ask::Shelf, |told| match told {
        Told::ForSheet(can) => Some(can.worth),
        _ => None,
    });
    let theirs = session.call("swatch_list", json!({})).await;
    let theirs = theirs.data["worth_a_swatch"].as_array().unwrap();
    let codes: Vec<_> = theirs.iter().map(|w| &w["paint"]["code"]).collect();
    let own: Vec<_> = own.into_iter().map(|p| p.code).collect();
    assert!(!own.is_empty());
    assert_eq!(json!(own), json!(codes));
}

/// The same ways, names and paints to buy for colours that nothing owned is close to. 100 of them, in
/// parts that run side by side.
async fn far_colours_are_the_same(part: usize) {
    let session = with_paints(&core::PAINTER).await;
    for (code, colour) in core::MEASURED {
        let measured = json!({ "paint": vallejo(code), "measured_colour": { "lab": colour } });
        session.call("shelf_update", measured).await;
    }
    let app = App::beside(&session);
    let colours = core::FAR.as_chunks::<20>().0[part];
    let targets = colours.map(|c| json!({ "colour": c }));
    let answer = session.find(json!(targets)).await;
    let theirs = answer.data["results"].as_array().unwrap();
    assert_eq!(theirs.len(), colours.len());
    for (number, (colour, theirs)) in (1..).zip(colours.iter().zip(theirs)) {
        let want = Want::Colour(Colour::parse(&json!(colour)).unwrap().lab());
        let own = app.ask(Ask::Recipes(Some((number, want))), |told| match told {
            Told::Recipes(of, result) if of == number => Some(result.unwrap()),
            _ => None,
        });
        assert!(own.is_far(), "{colour}");
        same_result(&own, theirs);
    }
}

#[tokio::test]
async fn far_colours_1_to_20_are_the_same() {
    far_colours_are_the_same(0).await;
}

#[tokio::test]
async fn far_colours_21_to_40_are_the_same() {
    far_colours_are_the_same(1).await;
}

#[tokio::test]
async fn far_colours_41_to_60_are_the_same() {
    far_colours_are_the_same(2).await;
}

#[tokio::test]
async fn far_colours_61_to_80_are_the_same() {
    far_colours_are_the_same(3).await;
}

#[tokio::test]
async fn far_colours_81_to_100_are_the_same() {
    far_colours_are_the_same(4).await;
}

#[tokio::test]
async fn correcting_a_paint_is_the_same() {
    let session = with_paints(&SHELF).await;
    let app = App::beside(&session);
    let seen = || id("72.021").find(&app.paints()).unwrap().clone();
    let blue = |change: Value| {
        let mut input = json!({ "paint": vallejo("72.021") });
        let fields = change.as_object().unwrap().clone();
        input.as_object_mut().unwrap().extend(fields);
        input
    };
    type Edit = fn(&mut PaintForm);
    let steps: [(Edit, Value); 4] = [
        (
            |form| {
                form.name = "Magic Blue New".into();
                form.range = "Game Color New".into();
                form.kind = ProductType::Satin;
            },
            json!({ "details": {
                "name": "Magic Blue New", "range": "Game Color New", "product_type": "satin",
            } }),
        ),
        (
            |form| form.colour = "#2a5fb0".into(),
            json!({ "measured_colour": "#2a5fb0" }),
        ),
        (
            |form| form.colour.clear(),
            json!({ "measured_colour": null }),
        ),
        (
            |form| form.range.clear(),
            json!({ "details": { "range": "" } }),
        ),
    ];
    for (edit, change) in steps {
        let seen = seen();
        let mut form = PaintForm::of(&seen);
        edit(&mut form);
        let correction = form.correction(&seen).unwrap().unwrap();
        let updated = app.ask(Ask::Correct(Box::new(correction)), |told| match told {
            Told::PaintCorrected(updated) => Some(updated.unwrap().unwrap()),
            _ => None,
        });
        let answer = session.call("shelf_update", blue(change)).await;
        assert_eq!(json!(updated), answer.data);
        app.saved_the_same_as(&session);
    }
}

const CELL: f64 = 0.2;

fn cell(column: u32, row: u32) -> [f64; 4] {
    let (x, y) = (f64::from(column) * CELL, f64::from(row) * CELL);
    [x + 0.02, y + 0.02, x + 0.18, y + 0.18]
}

const GREY: [f64; 4] = [0.02, 0.02, 0.18, 0.18];
const TILES: [(&str, u32, u32, [u8; 3]); 6] = [
    ("72.021", 1, 1, [40, 90, 190]),
    ("72.010", 2, 1, [170, 50, 90]),
    ("72.029", 3, 1, [40, 110, 100]),
    ("72.006", 1, 3, [190, 100, 80]),
    ("72.040", 2, 3, [130, 90, 80]),
    ("72.045", 3, 3, [90, 60, 80]),
];

fn card(dir: &Path) {
    card_of(dir, &TILES);
}

fn card_of(dir: &Path, tiles: &[(&str, u32, u32, [u8; 3])]) {
    let picture = image::RgbImage::from_fn(400, 400, |x, y| {
        let at = (x / 80, y / 80);
        let tile = tiles.iter().find(|(_, c, r, _)| (*c, *r) == at);
        let grey = if at == (0, 0) { 128 } else { 235 };
        image::Rgb(tile.map_or([grey; 3], |t| t.3))
    });
    picture.save(dir.join("card.png")).unwrap();
}

fn draft(opened: &Opened, tiles: &[(&str, u32, u32, [u8; 3])]) -> Box<Draft> {
    let reference = ReferenceInput {
        colour: Some(Colour::parse(&json!("#808080")).unwrap()),
        label: Some("looks grey".into()),
        estimated: Some(true),
        area: Area(GREY),
        ..Default::default()
    };
    let tile = |(code, column, row, _): &(&str, u32, u32, [u8; 3])| TileInput {
        paint: Some(id(code).to_ref()),
        area: Area(cell(*column, *row)),
        ..Default::default()
    };
    Box::new(Draft {
        number: 1,
        picture: opened.picture.clone(),
        view: opened.view.clone(),
        references: vec![reference],
        tiles: tiles.iter().map(tile).collect(),
        redraw: true,
    })
}

fn input(session: &Session, tiles: &[(&str, u32, u32, [u8; 3])]) -> Value {
    let tile = |(code, column, row, _): &(&str, u32, u32, [u8; 3])| json!({ "paint": vallejo(code), "area": cell(*column, *row) });
    json!({
        "photo": session.dir.path().join("card.png"),
        "references": [
            { "colour": "#808080", "label": "looks grey", "estimated": true, "area": GREY },
        ],
        "tiles": tiles.iter().map(tile).collect::<Vec<_>>(),
    })
}

#[tokio::test]
async fn measuring_is_the_same() {
    let session = with_paints(&SHELF).await;
    card(session.dir.path());
    let app = App::beside(&session);
    let opened = app.open_photo();
    assert!(opened.saved.is_none());

    app.work.ask(Ask::Measure(draft(&opened, &TILES)));
    let corrected = app.wait(|told| match told {
        Told::Corrected(picture) => Some(picture),
        _ => None,
    });
    let measured: Box<Measurement> = app.wait(|told| match told {
        Told::Measured(_, measured) => Some(measured.unwrap()),
        _ => None,
    });
    let theirs = session
        .call("swatch_measure", input(&session, &TILES))
        .await;
    let tiles = theirs.data["tiles"].as_array().unwrap();
    assert_eq!(measured.tiles.len(), tiles.len());
    for (own, theirs) in measured.tiles.iter().zip(tiles) {
        assert_eq!(json!(own.outcome), theirs["outcome"]);
        assert_eq!(json!(own.warnings), theirs["warnings"]);
        assert_eq!(json!(own.colour.map(screen_hex)), theirs["colour"]);
    }
    let warnings: Vec<_> = measured.warnings.iter().map(ToString::to_string).collect();
    assert_eq!(json!(warnings), theirs.data["warnings"]);
    // The agent sees the measured part, so only a colour can be compared.
    let agent = image::load_from_memory(&theirs.files[1]).unwrap().to_rgb8();
    let blue = corrected.get_pixel(120, 120);
    let is_close = |p: &image::Rgb<u8>| p.0.iter().zip(blue.0).all(|(a, b)| a.abs_diff(b) <= 4);
    assert!(agent.pixels().any(is_close), "{blue:?}");

    // Two times, because the second one needs the revision of the first one.
    let mut revision: Option<String> = None;
    for count in [4, 6] {
        let ask = Ask::SavePhoto(draft(&opened, &TILES[..count]), revision.clone());
        let own = app.ask(ask, |told| match told {
            Told::PhotoSaved(saved) => Some(saved.unwrap()),
            _ => None,
        });
        let mut request = input(&session, &TILES[..count]);
        request["revision"] = json!(revision);
        let theirs = session.call("swatch_save", request).await;
        assert_eq!(own.revision, theirs.data["revision"]);
        assert_eq!(json!(own.saved), theirs.data["saved"]);
        app.saved_the_same_as(&session);
        revision = Some(own.revision);
    }

    // Both are refused with an old revision.
    let old = Some("0123456789ab".to_owned());
    let refused = app.ask(
        Ask::SavePhoto(draft(&opened, &TILES[..1]), old.clone()),
        |told| match told {
            Told::PhotoSaved(saved) => Some(saved.is_err()),
            _ => None,
        },
    );
    assert!(refused);
    let mut request = input(&session, &TILES[..1]);
    request["revision"] = json!(old);
    session.fails("swatch_save", request).await;
    app.saved_the_same_as(&session);
}

#[tokio::test]
async fn measurements_are_listed_removed_and_restored_the_same() {
    let session = with_paints(&SHELF).await;
    card(session.dir.path());
    session.call("swatch_save", input(&session, &TILES)).await;
    let app = App::beside(&session);
    app.paints();

    let readings = |code: &'static str| {
        app.ask(Ask::Paint(Some(id(code))), |told| match told {
            Told::Readings(paint, readings) if paint == id(code) => Some(readings),
            _ => None,
        })
    };
    let own = readings("72.021").readings.unwrap();
    let list = session
        .call("swatch_list", json!({ "paint": vallejo("72.021") }))
        .await;
    let theirs = &list.data["paints"][0];
    assert_eq!(json!(own.paint), theirs["paint"]);
    let [reading] = &own.readings[..] else {
        panic!("{own:?}")
    };
    let tool = &theirs["readings"][0];
    assert_eq!(json!(reading.colour.map(screen_hex)), tool["colour"]);
    assert_eq!(json!(reading.rough), tool["rough"]);
    assert_eq!(json!(reading.used), tool["used"]);
    assert_eq!(json!(reading.odd), tool["odd"]);

    let photo = app.open_photo().saved.unwrap();
    let list = session
        .call("swatch_list", json!({ "photo": photo.id }))
        .await;
    assert_eq!(photo.revision(), list.data["revision"]);
    assert_eq!(
        photo.readings.len(),
        list.data["input"]["tiles"].as_array().unwrap().len()
    );

    let one = (
        Part::Paint(id("72.021")),
        json!({ "photo": photo.id, "paint": vallejo("72.021") }),
    );
    let all = (
        Part::All {
            revision: Some(photo.revision()),
        },
        json!({ "photo": photo.id }),
    );
    for (part, input) in [one, all] {
        let before = saved(session.dir.path());
        let ask = Ask::RemoveReadings(photo.id.clone(), part);
        let own = app.ask(ask, |told| match told {
            Told::ReadingsRemoved(removed) => Some(removed.unwrap()),
            _ => None,
        });
        let theirs = session.call("swatch_remove", input).await;
        assert_eq!(json!(own), theirs.data["removed"]);
        app.saved_the_same_as(&session);
        assert!(saved(session.dir.path()) != before);

        let restored = app.ask(Ask::Restore(own), |told| match told {
            Told::Restored(restored) => Some(restored.unwrap()),
            _ => None,
        });
        let input = json!({ "removed": theirs.data["removed"] });
        let theirs = session.call("swatch_restore", input).await;
        assert_eq!(json!(restored.changed), theirs.data["changed"]);
        app.saved_the_same_as(&session);
        assert!(saved(session.dir.path()) == before);
    }
}

/// Two patches as mixes with the blue.
fn mixes_in_card() -> [(Vec<OwnIngredient>, [f64; 4]); 2] {
    let part = |code: &str, drops: u8| OwnIngredient {
        paint: id(code).to_ref(),
        drops: drops.into(),
    };
    [
        (vec![part("72.021", 1), part("72.010", 2)], cell(3, 3)),
        (vec![part("72.021", 1), part("72.001", 4)], cell(2, 3)),
    ]
}

fn mix_data(mix: &[OwnIngredient]) -> Value {
    let part = |i: &OwnIngredient| json!({ "paint": vallejo(i.paint.code.as_ref().unwrap()), "drops": i.drops });
    mix.iter().map(part).collect()
}

#[tokio::test]
async fn a_measured_mix_teaches_both_the_same() {
    let session = with_paints(&["72.001", "72.010", "72.021", "72.023", "72.051", "72.101"]).await;
    let patches = [
        TILES[0],
        ("", 3, 3, [100, 42, 50]),
        ("", 2, 3, [120, 150, 205]),
    ];
    card_of(session.dir.path(), &patches);
    let app = App::beside(&session);
    let opened = app.open_photo();
    let wanted = |count: usize| {
        let mut own = draft(&opened, &TILES[..1]);
        let mut theirs = input(&session, &TILES[..1]);
        for (mix, area) in mixes_in_card().into_iter().take(count) {
            let tile = json!({ "mix": mix_data(&mix), "area": area });
            theirs["tiles"].as_array_mut().unwrap().push(tile);
            own.tiles.push(TileInput {
                mix,
                area: Area(area),
                ..Default::default()
            });
        }
        (own, theirs)
    };

    let (own, theirs) = wanted(2);
    app.work.ask(Ask::Measure(own));
    let measured: Box<Measurement> = app.wait(|told| match told {
        Told::Measured(_, measured) => Some(measured.unwrap()),
        _ => None,
    });
    let theirs = session.call("swatch_measure", theirs).await;
    for (own, theirs) in measured.tiles[1..]
        .iter()
        .zip(&theirs.data["tiles"].as_array().unwrap()[1..])
    {
        let mix = own.mix.as_ref().unwrap();
        assert_eq!(json!(own.colour.map(screen_hex)), theirs["colour"]);
        assert_eq!(json!(mix.expected.map(screen_hex)), theirs["expected"]);
        assert_eq!(json!(mix.fit), theirs["fit"]);
        let words = own.difference().map(|d| d.to_string());
        assert_eq!(json!(words), theirs["difference"]);
        let count = theirs["not_measured"].as_array().unwrap().len();
        assert_eq!(mix.not_measured.len(), count);
    }

    // Saved, saved again with another mix, and the second time taken back.
    let save = async |count: usize, revision: Option<String>| {
        let (own, mut theirs) = wanted(count);
        let saved = app.ask(Ask::SavePhoto(own, revision.clone()), |told| match told {
            Told::PhotoSaved(saved) => Some(saved.unwrap()),
            _ => None,
        });
        theirs["revision"] = json!(revision);
        let theirs = session.call("swatch_save", theirs).await;
        assert_eq!(
            saved.mixes.len(),
            theirs.data["mixes"].as_array().unwrap().len()
        );
        let learned: Vec<_> = saved.learned.iter().map(|c| &c.after.code).collect();
        let told = theirs.data["learned"].as_array().unwrap();
        let told: Vec<_> = told.iter().map(|p| p["code"].as_str().unwrap()).collect();
        assert_eq!(learned, told);
        assert!(!learned.is_empty(), "{}", theirs.text);
        app.saved_the_same_as(&session);
        (saved, theirs)
    };
    let undo = |saved: &SavedPhoto| {
        app.ask(
            Ask::UndoSaving(Box::new(saved.saving())),
            |told| match told {
                Told::SavingUndone(undone) => undone.ok(),
                _ => None,
            },
        );
    };
    let (first, _) = save(1, None).await;
    let one = saved(session.dir.path());
    let (second, theirs) = save(2, Some(first.revision.clone())).await;
    undo(&second);
    let mut before = theirs.data["before"].clone();
    before["photo"] = json!(session.dir.path().join("card.png"));
    session.call("swatch_save", before).await;
    app.saved_the_same_as(&session);
    assert!(saved(session.dir.path()) == one);

    // What was learned.
    let about = |code: &'static str| {
        app.ask(Ask::Paint(Some(id(code))), |told| match told {
            Told::Readings(paint, told) if paint == id(code) => Some(told),
            _ => None,
        })
    };
    for code in ["72.021", "72.010", "72.001"] {
        let own = about(code).mixes;
        let theirs = session
            .call("swatch_list", json!({ "paint": vallejo(code) }))
            .await;
        let mixes = theirs.data["mixes"].as_array().unwrap();
        assert_eq!(own.len(), mixes.len());
        for (own, theirs) in own.iter().zip(mixes) {
            assert_eq!(json!(own.colour.map(screen_hex)), theirs["colour"]);
            assert_eq!(json!(own.expected.map(screen_hex)), theirs["expected"]);
            assert_eq!(json!(own.fit), theirs["fit"]);
            let drops = own.ingredients.iter().map(|i| json!(i.drops));
            let told = theirs["mix"].as_array().unwrap();
            assert!(drops.eq(told.iter().map(|p| p["drops"].clone())));
        }
        let paints = app.paints();
        let learned = id(code).find(&paints).unwrap().learned.clone();
        let word = learned.and_then(|l| l.in_words());
        assert_eq!(json!(word), theirs.data["strength"]["is"]);
    }

    // Every recipe is the same.
    let mut random = core::Random::new(17);
    for number in 1..=20 {
        let colour = Lab::new(
            10.0 + 80.0 * random.unit(),
            80.0 * random.unit() - 40.0,
            80.0 * random.unit() - 40.0,
        );
        let ask = Ask::Recipes(Some((number, Want::Colour(colour))));
        let own = app.ask(ask, |told| match told {
            Told::Recipes(at, result) if at == number => Some(result.unwrap()),
            _ => None,
        });
        let target = json!({ "colour": { "lab": [colour.l, colour.a, colour.b] } });
        let theirs = session.find(json!([target])).await;
        same_result(&own, &theirs.data["results"][0]);
    }

    // One mix is removed, and put back.
    let photo = app.open_photo().saved.unwrap();
    let [(mix, _), _] = mixes_in_card();
    let ask = Ask::RemoveReadings(photo.id.clone(), Part::Mix(mix.clone()));
    let own = app.ask(ask, |told| match told {
        Told::ReadingsRemoved(removed) => Some(removed.unwrap()),
        _ => None,
    });
    let request = json!({ "photo": photo.id, "mix": mix_data(&mix) });
    let theirs = session.call("swatch_remove", request).await;
    assert_eq!(json!(own), theirs.data["removed"]);
    app.saved_the_same_as(&session);
    assert!(saved(session.dir.path()) != one);
    app.ask(Ask::Restore(own), |told| match told {
        Told::Restored(restored) => Some(restored.unwrap()),
        _ => None,
    });
    let removed = json!({ "removed": theirs.data["removed"] });
    session.call("swatch_restore", removed).await;
    app.saved_the_same_as(&session);
    assert!(saved(session.dir.path()) == one);

    // Without a photo before, removing it takes saving back.
    let (again, _) = {
        let request = json!({ "photo": photo.id });
        session.call("swatch_remove", request).await;
        let ask = Ask::RemoveReadings(
            photo.id.clone(),
            Part::All {
                revision: Some(photo.revision()),
            },
        );
        app.ask(ask, |told| match told {
            Told::ReadingsRemoved(removed) => Some(removed.unwrap()),
            _ => None,
        });
        save(2, None).await
    };
    undo(&again);
    let request = json!({ "photo": photo.id });
    session.call("swatch_remove", request).await;
    app.saved_the_same_as(&session);
}

#[tokio::test]
async fn a_photo_of_a_sheet_with_mixes_is_the_same() {
    let session = with_paints(&["72.021", "72.010", "72.051", "72.001", "74.601"]).await;
    let shot = Shot::new(4);
    let photo = photo_of::photo_with_mixes(
        &[("72.021", Some([40, 60, 150]))],
        &[
            (&[("72.021", 2), ("72.001", 1)], Some([90, 120, 180])),
            (&[("72.021", 1), ("72.010", 2)], Some([110, 45, 80])),
            (&[("72.021", 1), ("72.051", 2)], None),
            (&[("72.001", 5), ("72.021", 1)], None),
        ],
        &shot,
    );
    let photo = photo_of::save(&photo, session.dir.path(), "card.png");
    let app = App::beside(&session);
    let mut refine = Refine::new(None, Place::Shelf);
    let _ = refine.opened(Ok(app.open_photo()));
    let own = refine.photo.as_mut().unwrap();
    let theirs = session
        .call("swatch_measure", json!({ "photo": photo }))
        .await;
    let drops = |mix: &Value| -> Vec<(String, u64)> {
        let part = |p: &Value| {
            let code = p["paint"]["code"].as_str().unwrap().to_owned();
            (code, p["drops"].as_u64().unwrap())
        };
        mix.as_array().unwrap().iter().map(part).collect()
    };
    let told = |boxes: &Value| -> Vec<_> {
        let boxes = boxes.as_array().unwrap().iter();
        boxes.map(|b| drops(&b["mix"])).collect()
    };
    let of_swatch = |swatch: &Swatch| -> Vec<(String, u64)> {
        let Swatch::Mix(parts) = swatch else {
            panic!("{swatch:?}")
        };
        let part = |p: &MixPart| (p.paint.code.clone(), p.drops.into());
        parts.iter().map(part).collect()
    };
    let unsure: Vec<_> = own.unsure().map(|p| of_swatch(&p.swatch)).collect();
    assert_eq!(unsure, told(&theirs.data["sheet"]["is_painted"]));
    let empty: Vec<_> = own.not_painted().map(of_swatch).collect();
    assert_eq!(empty, told(&theirs.data["sheet"]["empty"]));
    let ask = Ask::SavePhoto(Box::new(own.draft(false).unwrap()), None);
    app.ask(ask, |told| match told {
        Told::PhotoSaved(saved) => Some(saved.unwrap()),
        _ => None,
    });
    session.call("swatch_save", json!({ "photo": photo })).await;
    app.saved_the_same_as(&session);
    let mixes = fs::read_to_string(session.dir.path().join("swatches.json")).unwrap();
    assert_eq!(mixes.matches("\"drops\"").count(), 4);
}

#[tokio::test]
async fn a_russian_app_changes_nothing_for_the_agent() {
    let session = with_paints(&SHELF).await;
    let request = |s: &Session| json!({ "name": "Knight", "picture": knight(s), "areas": [area("cloak", CLOAK, json!({}))] });
    session.call("project_save", request(&session)).await;
    let ask = async || {
        let mut texts = Vec::new();
        for (tool, input) in [
            ("shelf_list", json!({})),
            ("project_open", json!({ "project": "Knight" })),
            (
                "recipe_find",
                json!({ "targets": [{ "paint": vallejo("72.010") }] }),
            ),
        ] {
            texts.push(session.call(tool, input).await.text);
        }
        texts
    };
    let before = ask().await;
    let mut work = Work::start(session.dir.path(), Arc::new(|| ()));
    work.ask(Ask::Remember(Remember::Language("ru".into())));
    work.finish();
    let memory = fs::read_to_string(session.dir.path().join("desktop.json")).unwrap();
    assert!(memory.contains("\"ru\""));
    assert_eq!(ask().await, before);
}

// A printed page

const NOTE: &str = "Закрасьте каждую клетку.";

/// Draws and saves the page in the app, which has to be the one that the agent made.
fn same_sheet(app: &App, session: &Session, wish: Wish, tool: &Answer) {
    let pages = app.ask(Ask::DrawSheet(1, wish.clone()), |told| match told {
        Told::SheetDrawn(1, pages) => Some(pages.unwrap()),
        _ => None,
    });
    assert_eq!(pages.len(), tool.files.len());
    for (own, theirs) in pages.iter().zip(&tool.files) {
        assert!(*own == image::load_from_memory(theirs).unwrap().to_rgb8());
    }
    app.ask(Ask::SaveSheet(wish), |told| match told {
        Told::SheetSaved(saved) => Some(saved.unwrap()),
        _ => None,
    });
    app.saved_the_same_as(session);
}

#[tokio::test]
async fn a_sheet_to_print_is_the_same() {
    let session = with_paints(&SHELF).await;
    let more = json!({ "paints": [vallejo("74.601"), vallejo("74.602"), vallejo("74.600")] });
    session.call("shelf_add", more).await;
    two_projects(&session).await;
    let app = App::beside(&session);
    app.work.ask(Ask::Shelf);
    let can = app.wait(|told| match told {
        Told::ForSheet(can) => Some(can),
        _ => None,
    });
    assert!(!can.worth.is_empty());
    let worth = session.call("swatch_sheet", json!({ "note": NOTE })).await;
    let proposed = can.mixes[can.proposed_mix.unwrap()].parts.clone();
    let wish = Wish {
        primer: can.proposed.unwrap(),
        paints: can.worth,
        mixes: vec![proposed],
        note: NOTE.into(),
    };
    same_sheet(&app, &session, wish, &worth);

    // The mixes of the projects are the same, and so is the proposed one.
    let list = session.call("swatch_list", json!({})).await;
    let theirs = list.data["project_mixes"].as_array().unwrap();
    assert_eq!(theirs.len(), can.mixes.len());
    let parts = |mix: &Value| -> Vec<(String, u64)> {
        let parts = mix.as_array().unwrap().iter();
        let part = |p: &Value| {
            let code = p["paint"]["code"].as_str().unwrap();
            (code.to_owned(), p["drops"].as_u64().unwrap())
        };
        parts.map(part).collect()
    };
    for (at, (own, theirs)) in can.mixes.iter().zip(theirs).enumerate() {
        let own_parts = own.parts.iter();
        let own_parts = own_parts.map(|p| (p.paint.code.clone(), u64::from(p.drops)));
        assert_eq!(own_parts.collect::<Vec<_>>(), parts(&theirs["mix"]));
        assert_eq!(theirs["measured"], own.is_measured);
        assert_eq!(theirs["proposed"], can.proposed_mix == Some(at));
        assert_eq!(theirs["colour"], screen_hex(own.colour));
    }
    let own_mix: Vec<_> = (can.mixes[0].parts.iter())
        .map(|p| json!({ "paint": vallejo(&p.paint.code), "drops": p.drops }))
        .collect();

    let chosen = json!({
        "paints": [vallejo("72.021"), vallejo("72.005")],
        "mixes": [own_mix],
        "primer": vallejo("74.601"),
        "note": NOTE,
    });
    let chosen = session.call("swatch_sheet", chosen).await;
    let mix = can.mixes[0].parts.clone();
    let wish = Wish {
        primer: id("74.601"),
        paints: vec![id("72.021"), id("72.005")],
        mixes: vec![mix],
        note: NOTE.into(),
    };
    same_sheet(&app, &session, wish, &chosen);
}

#[tokio::test]
async fn measuring_a_printed_sheet_is_the_same() {
    let session = with_paints(&["72.021", "72.010", "72.051", "72.001", "74.601"]).await;
    let boxes = [
        ("72.021", Some([40, 60, 150])),
        ("72.010", Some([170, 40, 45])),
        ("72.051", None),
        ("72.001", None),
    ];
    let shot = Shot::new(4);
    let photo = photo_of_sheet(&boxes, &shot);
    let photo = photo_of::save(&photo, session.dir.path(), "card.png");
    let app = App::beside(&session);
    let save = |refine: &Refine| {
        let photo = refine.photo.as_ref().unwrap();
        let draft = photo.draft(false).unwrap();
        let ask = Ask::SavePhoto(Box::new(draft), photo.revision.clone());
        app.ask(ask, |told| match told {
            Told::PhotoSaved(saved) => Some(saved.unwrap()),
            _ => None,
        })
    };
    let start = || {
        let mut refine = Refine::new(None, Place::Shelf);
        let _ = refine.opened(Ok(app.open_photo()));
        refine
    };

    let mut refine = start();
    let own = refine.photo.as_mut().unwrap();
    let theirs = session
        .call("swatch_measure", json!({ "photo": photo }))
        .await;
    let codes = |paints: &Value| -> Vec<String> {
        let paints = paints.as_array().unwrap().iter();
        paints.map(|p| p["code"].as_str().unwrap().into()).collect()
    };
    let unsure: Vec<_> = own
        .unsure()
        .map(|p| p.swatch.paint().unwrap().code.clone())
        .collect();
    assert_eq!(unsure, codes(&theirs.data["sheet"]["is_painted"]));
    let empty: Vec<_> = own
        .not_painted()
        .map(|p| p.paint().unwrap().code.clone())
        .collect();
    assert_eq!(empty, codes(&theirs.data["sheet"]["empty"]));
    let draft = own.ask(false).unwrap();
    app.work.ask(Ask::Measure(Box::new(draft)));
    let measured: Box<Measurement> = app.wait(|told| match told {
        Told::Measured(_, measured) => Some(measured.unwrap()),
        _ => None,
    });
    let tiles = theirs.data["tiles"].as_array().unwrap();
    assert_eq!(measured.tiles.len(), tiles.len());
    for (own, theirs) in measured.tiles.iter().zip(tiles) {
        assert_eq!(json!(own.outcome), theirs["outcome"]);
        assert_eq!(json!(own.colour.map(screen_hex)), theirs["colour"]);
    }
    let warnings: Vec<_> = measured.warnings.iter().map(ToString::to_string).collect();
    assert_eq!(json!(warnings), theirs.data["warnings"]);

    // One is left out, one that looks like paper is painted.
    let own = refine.photo.as_ref().unwrap();
    let white = own.unsure().next().unwrap().clone();
    let _ = refine.take_box(&white);
    let _ = refine.press(shot.place_of(cell_of(1)), None);
    let _ = refine.drop_place();
    save(&refine);
    let answers = json!({
        "photo": photo,
        "leave_out": [vallejo("72.010")],
        "painted": [vallejo("72.001")],
    });
    session.call("swatch_save", answers).await;
    app.saved_the_same_as(&session);

    // Both go on from what is saved, and another paint was used in a box.
    let mut refine = start();
    let _ = refine.press(shot.place_of(cell_of(0)), None);
    let _ = refine.is_swatch(Swatch::Paint(id("72.010")));
    save(&refine);
    let saved = session
        .call("swatch_list", json!({ "photo": "card.png" }))
        .await;
    let mut input = saved.data["input"].clone();
    let tiles = input["tiles"].as_array_mut().unwrap();
    let blue = tiles.iter_mut().find(|t| t["paint"]["code"] == "72.021");
    blue.unwrap()["paint"] = vallejo("72.010");
    input["photo"] = json!(photo);
    input["revision"] = saved.data["revision"].clone();
    session.call("swatch_save", input).await;
    app.saved_the_same_as(&session);
}

/// The nine Game Color metallics: the same colour, origin and look, and a swatch replaces them.
#[tokio::test(flavor = "multi_thread")]
async fn colours_and_looks_of_metallics_are_the_same() {
    let session = with_paints(&["72.021", "72.056"]).await;
    card(session.dir.path());
    let app = App::beside(&session);
    for number in 52..=60 {
        let code = format!("72.0{number}");
        let paints = app.paints();
        let own = id(&code).find(&paints).unwrap();
        let found = session.call("paint_search", json!({ "query": code })).await;
        let theirs = &found.data["paints"][0];
        assert_eq!(&serde_json::to_value(own).unwrap(), theirs);
        assert_eq!(theirs["look"], "metal");
        assert_eq!(theirs["colour_used"], "estimated");
        assert!(theirs["chart_colour"].is_string());
    }

    let tiles = [("72.056", 1, 1, TILES[0].3)];
    let ask = Ask::SavePhoto(draft(&app.open_photo(), &tiles), None);
    app.ask(ask, |told| match told {
        Told::PhotoSaved(saved) => Some(saved.unwrap()),
        _ => None,
    });
    session.call("swatch_save", input(&session, &tiles)).await;
    app.saved_the_same_as(&session);
    let paints = app.paints();
    let own = serde_json::to_value(id("72.056").find(&paints).unwrap()).unwrap();
    let found = session.call("paint_search", json!({ "query": "72.056" }));
    assert_eq!(own, found.await.data["paints"][0]);
    assert_eq!(own["colour_used"], "photo");
    assert_eq!(own["estimated_colour"], "#C4905E");
}
