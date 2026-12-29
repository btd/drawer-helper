//! The app and the agent reach the same outcomes from the same data.
#![cfg(feature = "desktop")]

mod common;

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use common::{ARMOUR, BELT, CLOAK, SHELF, Session, area, knight, with_paints};
use paint_core::{
    advice::{Recipe, TargetResult},
    catalogue::{PaintRef, ProductType, ResolvedPaint},
    colour::{Colour, screen_hex},
    measure::{Measurement, ReferenceInput, TileInput},
    photo::Area,
    plan::PlanStep,
    project::View,
    shelf::{Details, NewPaint},
};
use paint_desktop::{
    memory::Remember,
    state::State,
    work::{Ask, Draft, Loaded, Opened, PaintId, Part, PictureSize, Told, Work},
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

impl App {
    fn beside(session: &Session) -> Self {
        let dir = tempfile::tempdir().unwrap();
        copy(session.dir.path(), dir.path());
        let work = Work::start(dir.path(), Arc::new(|| ()));
        work.ask(Ask::Remember(Remember::Language("ru".into())));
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

    fn open_photo(&self) -> Opened {
        let photo = self.dir.path().join("card.png");
        self.ask(Ask::OpenPhoto(photo), |told| match told {
            Told::PhotoOpened(opened) => Some(opened.unwrap()),
            _ => None,
        })
    }

    #[track_caller]
    fn saved_the_same_as(&self, session: &Session) {
        assert!(saved(self.dir.path()) == saved(session.dir.path()));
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
    json!({
        "ingredients": parts.collect::<Vec<_>>(),
        "predicted_hex": screen_hex(recipe.predicted),
        "delta_e": (recipe.delta_e * 100.0).round() / 100.0,
    })
}

#[track_caller]
fn same_result(app: &TargetResult, tool: &Value) {
    assert_eq!(json!(app.advice), tool["advice"]);
    assert_eq!(json!(app.verdict), tool["verdict"]);
    assert_eq!(json!(app.confidence), tool["confidence"]);
    assert_eq!(
        json!(app.recommended.as_ref().map(recipe)),
        tool["recommended"]
    );
    let others: Vec<_> = app.alternatives.iter().map(recipe).collect();
    assert_eq!(json!(others), tool["alternatives"]);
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
    let theirs = json!([
        vallejo("72.010"),
        {
            "vendor": "Other", "code": "M-1", "name": "Moss Dream",
            "details": { "product_type": "matte", "chart_colour": "#2F6F73" },
        },
    ]);
    for (new, theirs) in [known, own].into_iter().zip(theirs.as_array().unwrap()) {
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

#[tokio::test]
async fn mixing_and_buying_are_the_same() {
    let session = with_paints(&SHELF).await;
    let app = App::beside(&session);
    app.paints();
    for code in ["72.022", "72.031", "72.010", "72.006"] {
        let own = app.ask(Ask::Paint(Some(id(code))), |told| match told {
            Told::Mix(paint, result) if paint == id(code) => Some(result),
            _ => None,
        });
        let answer = session.find(json!([{ "paint": vallejo(code) }])).await;
        same_result(&own, &answer.data["results"][0]);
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
    let picture = image::RgbImage::from_fn(400, 400, |x, y| {
        let at = (x / 80, y / 80);
        let tile = TILES.iter().find(|(_, c, r, _)| (*c, *r) == at);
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
    let own = readings("72.021").unwrap();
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
