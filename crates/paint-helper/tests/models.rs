//! Looking at 3D models through the MCP server, and pictures of them in projects.

mod common;
#[path = "../../core/tests/models/mod.rs"]
mod shapes;

use std::fs;

use common::{SHELF, Session, area, connect, knight, with_paints};
use serde_json::{Value, json};
use shapes::{Shape, binary, box_with_belt, cube_on_plate, folder_with, for_printing, open_box};
use tempfile::TempDir;

fn has(text: &str, parts: &[&str]) {
    for part in parts {
        assert!(text.contains(part), "\"{part}\" missing in:\n{text}");
    }
}

fn with(mut value: Value, more: Value) -> Value {
    let more = more.as_object().unwrap().clone();
    value.as_object_mut().unwrap().extend(more);
    value
}

fn look(folder: &TempDir, more: Value) -> Value {
    json!({ "model": with(json!({ "folder": folder.path() }), more) })
}

fn size(image: &[u8]) -> (u32, u32) {
    let image = image::load_from_memory(image).unwrap();
    (image.width(), image.height())
}

// model_view

#[tokio::test]
async fn shows_a_model_from_four_sides() {
    let session = connect().await;
    let folder = folder_with(&cube_on_plate());
    let answer = session.call("model_view", look(&folder, json!({}))).await;
    has(
        &answer.text,
        &[
            "From the front, left, back and right",
            "Up is z",
            "8 parts",
            "- cube",
            "- plate",
        ],
    );
    assert_eq!(answer.formats, ["image/jpeg"]);
    let (width, height) = size(&answer.files[0]);
    assert!(
        width <= 1600 && height <= 1600 && width >= 1500,
        "{width} × {height}"
    );
    let view = &answer.data["view"];
    assert_eq!(view["sides"], json!(["front", "left", "back", "right"]));
    assert_eq!((&view["up"], &view["turn"]), (&json!("z"), &Value::Null));
    assert_eq!(answer.data["for_printing"], false);
    // Nothing is saved.
    assert_eq!(fs::read_dir(session.dir.path()).unwrap().count(), 0);
}

#[tokio::test]
async fn shows_one_side_with_all_inputs() {
    let session = connect().await;
    let mut shapes = cube_on_plate();
    shapes.push(("twin", shapes[1].1.clone()));
    let folder = folder_with(&shapes);
    let input = json!({ "files": ["cube", "top", "plate", "twin"], "hide": ["Plate"], "up": "z",
        "front": 30, "side": "back_left", "zoom": 2, "centre": [0.4, 0.5], "part_colours": true });
    let answer = session.call("model_view", look(&folder, input)).await;
    has(
        &answer.text,
        &[
            "From the back left (turn [135, 0])",
            "front is turned by 30 degrees",
            "enlarged 2 times around [0.4, 0.5]",
            "3 parts",
            "- cube (the same is in twin.stl), ",
            "- plate, hidden",
        ],
    );
    let parts = answer.data["parts"].as_array().unwrap();
    assert_eq!(parts[0]["files"], json!(["cube.stl", "twin.stl"]));
    assert_eq!(parts[1]["hidden"], true);
    assert!(parts[0]["colour"].is_string() && parts[0]["colour"] != parts[2]["colour"]);
    assert_eq!(answer.data["view"]["sides"], json!(["back_left"]));
    let (width, height) = size(&answer.files[0]);
    assert_eq!(width.max(height), 1600);

    let turned = look(&folder, json!({ "only": ["cube"], "turn": [20, 70] }));
    let answer = session.call("model_view", turned).await;
    has(&answer.text, &["From the top (turn [20, 70])"]);
}

#[tokio::test]
async fn names_what_is_wrong_with_files() {
    let session = connect().await;
    let folder = folder_with(&for_printing());
    fs::write(folder.path().join("leg.stl"), "").unwrap();
    let answer = session.call("model_view", look(&folder, json!({}))).await;
    has(
        &answer.text,
        &["files for printing", "Not read:\n- leg.stl: "],
    );
    assert_eq!(answer.data["for_printing"], true);
    assert_eq!(answer.data["unread"][0]["file"], "leg.stl");
}

#[tokio::test]
async fn explains_models_it_cannot_show() {
    let session = connect().await;
    let folder = folder_with(&cube_on_plate());
    let empty = TempDir::new().unwrap();
    fs::write(empty.path().join("a.3mf"), "x").unwrap();
    fs::create_dir(empty.path().join("STL")).unwrap();
    fs::write(empty.path().join("STL/a.stl"), binary(&open_box())).unwrap();
    let all: Vec<_> = cube_on_plate().iter().map(|(n, _)| *n).collect();
    for (input, expected) in [
        (json!({ "model": {} }), "folder is missing"),
        (
            json!({ "model": { "folder": "models" } }),
            "models is not a full path",
        ),
        (
            json!({ "model": { "folder": folder.path().join("no") } }),
            "cannot open the folder",
        ),
        (
            look(&empty, json!({})),
            "It has .3mf files, but only STL can be read. These folders in it have STL files: STL (1)",
        ),
        (
            look(&folder, json!({ "files": ["leg"] })),
            "there is no STL file \"leg\"",
        ),
        (
            look(&folder, json!({ "hide": ["leg"] })),
            "The parts are: back, bottom, cube",
        ),
        (look(&folder, json!({ "hide": all })), "Show at least one"),
        (
            look(&folder, json!({ "zoom": 90 })),
            "zoom must be from 1 to 20",
        ),
        (
            json!({ "model": { "project": "Orc" } }),
            "there is no project \"Orc\"",
        ),
    ] {
        let problem = session.fails("model_view", input).await;
        has(&problem, &[expected]);
    }
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn names_the_path_in_wsl_for_a_windows_path() {
    let session = connect().await;
    let input = json!({ "model": { "folder": "C:\\models\\vader" } });
    let problem = session.fails("model_view", input).await;
    has(&problem, &["On this system it may be /mnt/c/models/vader"]);
}

// Pictures of models

impl Session {
    async fn with_model(&self, folder: &TempDir) -> Value {
        let front = json!({ "folder": folder.path(), "hide": ["belt-1"], "side": "front" });
        let input = json!({ "name": "Knight", "pictures": [
            { "label": "render", "file": knight(self) },
            { "label": "front", "model": front },
        ] });
        self.call("project_save", input).await.data["revision"].clone()
    }
}

#[tokio::test]
async fn a_view_shows_which_highlights_suit_an_area() {
    let session = with_paints(&SHELF).await;
    let folder = folder_with(&box_with_belt());
    let front = json!({ "folder": folder.path(), "side": "front" });
    let areas = json!([
        { "name": "box", "outlines": [[[0.1, 0.1], [0.9, 0.1], [0.9, 0.9], [0.1, 0.9]]],
          "colours": { "base": "#806040" } },
        { "name": "belt", "colours": { "base": "#806040" } },
    ]);
    let pictures = json!([{ "label": "front", "model": front }]);
    let input = json!({ "pictures": pictures, "areas": areas });
    let answer = session.call("reference_plan", input).await;
    let reason = |area: usize| &answer.data["areas"][area]["highlights"]["reason"];
    assert_ne!(reason(0), "not_known");
    assert_eq!(reason(1), "not_known", "it is not outlined");
}

#[tokio::test]
async fn a_project_starts_with_views_and_takes_more_from_the_same_model() {
    let session = with_paints(&SHELF).await;
    let folder = folder_with(&box_with_belt());
    let revision = session.with_model(&folder).await;
    let opened = session
        .call("project_open", json!({ "project": "Knight" }))
        .await;
    let place = folder.path().display();
    has(
        &opened.text,
        &[&format!(
            "- front is the front of the 3D model in {place}, without belt-1"
        )],
    );
    let expected = json!({ "side": "front", "folder": folder.path(), "hidden": ["belt-1"] });
    assert_eq!(opened.data["pictures"][1]["model"], expected);
    assert!(opened.data["pictures"][0].get("model").is_none());
    assert_eq!(opened.images, 2);

    // The project knows the model.
    let look = json!({ "model": { "project": "Knight", "side": "back" } });
    let answer = session.call("model_view", look).await;
    has(&answer.text, &["- belt-1, hidden", "From the back"]);
    let look = json!({ "model": { "project": "Knight", "side": "back", "hide": [] } });
    let answer = session.call("model_view", look).await;
    assert!(!answer.text.contains("hidden"));
    let back = json!({ "label": "back", "model": { "side": "back" } });
    let input = json!({ "project": "Knight", "revision": revision, "add_pictures": [back] });
    let updated = session.call("project_update", input).await;
    has(&updated.text, &["Picture back (reference picture) added"]);

    let picture = json!({ "project": "Knight", "picture": "back" });
    let picture = session.call("project_picture", picture).await;
    let (width, height) = size(&picture.files[0]);
    assert_eq!(width.max(height), 1600);
}

#[tokio::test]
async fn a_project_without_a_model_cannot_name_one() {
    let session = with_paints(&SHELF).await;
    let input = json!({ "name": "Knight", "picture": knight(&session) });
    let saved = session.call("project_save", input).await;
    let look = json!({ "model": { "project": "Knight" } });
    let problem = session.fails("model_view", look).await;
    has(&problem, &["\"Knight\" has no picture of a model"]);
    let back = json!({ "label": "back", "model": { "side": "back" } });
    let input = json!({ "project": "Knight", "revision": saved.data["revision"],
        "add_pictures": [back] });
    let problem = session.fails("project_update", input).await;
    has(
        &problem,
        &["picture \"back\": folder is missing, and there is no picture of a model"],
    );
}

const BELT: [f64; 4] = [0.15, 0.45, 0.85, 0.62];

#[tokio::test]
async fn an_area_in_a_view_gets_its_colour_from_the_user() {
    let session = with_paints(&SHELF).await;
    let folder = folder_with(&box_with_belt());
    let revision = session.with_model(&folder).await;
    let replan =
        |area: Value| json!({ "project": "Knight", "revision": revision, "areas": [area] });
    let bare = area("belt", BELT, json!({ "picture": "front" }));
    let problem = session.fails("project_replan", replan(bare.clone())).await;
    has(
        &problem,
        &[
            "belt: it is outlined in a view of a 3D model, which has no colours. Give paint, or colours.base",
        ],
    );

    let point =
        |picture: &str| json!({ "colours": { "base": { "picture": picture, "at": [0.7, 0.95] } } });
    let from_view = with(bare.clone(), point("front"));
    let problem = session.fails("project_replan", replan(from_view)).await;
    has(
        &problem,
        &["\"front\" is a view of a 3D model and has no colours"],
    );

    let given = with(bare, point("render"));
    let answer = session.call("project_replan", replan(given)).await;
    let steps = answer.data["areas"][0]["steps"].as_array().unwrap();
    assert!(
        steps
            .iter()
            .all(|s| s["source"] != "measured" && s["recommended"].is_object())
    );
}

#[tokio::test]
async fn a_plan_can_use_a_view_without_a_project() {
    let session = with_paints(&SHELF).await;
    let shapes: Vec<(&str, Shape)> = box_with_belt();
    let folder = folder_with(&shapes);
    let view = json!({ "label": "front", "model": { "folder": folder.path(), "side": "front" } });
    let belt = area("belt", BELT, json!({ "paint": { "code": "72.051" } }));
    let input = json!({ "pictures": [view], "areas": [belt.clone()] });
    let plan = session.call("reference_plan", input).await;
    assert_eq!(plan.data["areas"][0]["name"], "belt");
    assert_eq!(plan.images, 2);

    let both = json!({ "label": "front", "file": knight(&session),
        "model": { "folder": folder.path(), "side": "front" } });
    let input = json!({ "pictures": [both], "areas": [belt] });
    let problem = session.fails("reference_plan", input).await;
    has(
        &problem,
        &["picture \"front\": give file or model, not both"],
    );
}

// Areas by places

fn belt_by(places: Value) -> Value {
    json!({ "name": "belt", "picture": "front", "paint": { "code": "72.051" }, "places": places })
}

const ON_BELT: [[f64; 2]; 2] = [[0.35, 0.53], [0.65, 0.53]];

/// Left, top, right and bottom of all outlines.
fn bounds(outlines: &Value) -> [f64; 4] {
    let mut all = [1.0_f64, 1.0, 0.0, 0.0];
    for outline in outlines.as_array().unwrap() {
        for point in outline.as_array().unwrap() {
            let [x, y] = [0, 1].map(|i| point[i].as_f64().unwrap());
            all = [all[0].min(x), all[1].min(y), all[2].max(x), all[3].max(y)];
        }
    }
    all
}

fn saved_area(session: &Session, name: &str) -> Value {
    let projects = fs::read_dir(session.dir.path().join("projects")).unwrap();
    let folder = projects.map(|f| f.unwrap().path()).find(|p| p.is_dir());
    let text = fs::read_to_string(folder.unwrap().join("project.json")).unwrap();
    let project: Value = serde_json::from_str(&text).unwrap();
    let areas = project["areas"].as_array().unwrap();
    let own = areas
        .iter()
        .map(|a| &a["input"])
        .find(|a| a["name"] == name);
    own.unwrap_or_else(|| panic!("no {name} in {text}")).clone()
}

#[tokio::test]
async fn places_outline_a_detail_of_a_model() {
    let session = with_paints(&SHELF).await;
    let folder = folder_with(&box_with_belt());
    let view = json!({ "label": "front", "model": { "folder": folder.path(), "side": "front" } });
    let areas = json!([belt_by(json!({ "on": [ON_BELT] }))]);

    let input = json!({ "pictures": [view], "areas": areas });
    let plan = session.call("reference_plan", input.clone()).await;
    has(
        &plan.text,
        &["Outlined from places", "- belt in front: 1 outline with "],
    );
    let told = &plan.data["from_places"][0];
    assert_eq!(
        (&told["name"], &told["picture"]),
        (&json!("belt"), &json!("front"))
    );
    assert!(told["corners"].as_u64().unwrap() >= 4);
    assert_eq!(plan.images, 2);

    let input = with(input, json!({ "name": "Knight" }));
    let saved = session.call("project_save", input).await;
    has(&saved.text, &["- belt in front: 1 outline with "]);
    assert_eq!(saved.data["from_places"], plan.data["from_places"]);
    let area = saved_area(&session, "belt");
    assert!(area.to_string().contains("outlines") && !area.to_string().contains("places"));

    // Another stroke in place of the outline, also when the model is gone.
    drop(folder);
    let body = json!({ "on": [[[0.5, 0.8]]], "beside": [ON_BELT] });
    let input = json!({ "project": "Knight", "revision": saved.data["revision"],
        "areas": [belt_by(body)] });
    let changed = session.call("project_replan", input).await;
    has(&changed.text, &["- belt in front: "]);
    let body = bounds(&saved_area(&session, "belt")["outlines"]);
    let belt = bounds(&area["outlines"]);
    assert!(belt[1] > 0.4 && belt[3] < 0.66, "{belt:?}");
    assert!(body[0] < 0.2 && body[3] > belt[3] + 0.1, "{body:?}");
}

#[tokio::test]
async fn places_outline_a_colour_in_other_pictures() {
    let session = with_paints(&SHELF).await;
    let places = json!({ "on": [[[0.5, 0.3]]] });
    let input = json!({ "picture": knight(&session), "areas": [
        { "name": "cloak", "places": places },
    ] });
    let plan = session.call("reference_plan", input).await;
    has(&plan.text, &["- cloak in "]);
    let steps = plan.data["areas"][0]["steps"].as_array().unwrap();
    assert!(steps.iter().any(|s| s["source"] == "measured"));
}

#[tokio::test]
async fn explains_places_it_cannot_use() {
    let session = with_paints(&SHELF).await;
    let folder = folder_with(&box_with_belt());
    let revision = session.with_model(&folder).await;
    let replan =
        |area: Value| json!({ "project": "Knight", "revision": revision, "areas": [area] });
    let both = area("belt", BELT, belt_by(json!({ "on": [ON_BELT] })));
    let unnamed = json!({ "name": "belt", "paint": { "code": "72.051" },
        "places": { "on": [ON_BELT] } });
    for (area, expected) in [
        (both, "belt: give places or outlines, not both"),
        (
            belt_by(json!({ "on": [] })),
            "places need at least one stroke in on",
        ),
        (
            belt_by(json!({ "on": [[]] })),
            "stroke 1 of places.on has no points",
        ),
        (
            belt_by(json!({ "on": [ON_BELT], "beside": [[[0.5, 53]]] })),
            "stroke 1 of places.beside has the value 53",
        ),
        (
            belt_by(json!({ "on": [ON_BELT, [[0.001, 0.001]]] })),
            "stroke 2 of places.on lies beside the model",
        ),
        (
            belt_by(json!({ "on": [ON_BELT], "beside": [ON_BELT] })),
            "nothing is left of its places",
        ),
        (unnamed, "it does not say which picture its places are in"),
        (
            with(
                belt_by(json!({ "on": [ON_BELT] })),
                json!({ "picture": "left" }),
            ),
            "left",
        ),
    ] {
        has(
            &session.fails("project_replan", replan(area)).await,
            &[expected],
        );
    }
    let missing = session
        .request(
            "project_replan",
            replan(belt_by(json!({ "beside": [ON_BELT] }))),
        )
        .await;
    has(&format!("{missing:?}"), &["missing field `on`"]);

    // Strokes on empty ground take nothing away.
    let ground = belt_by(json!({ "on": [ON_BELT], "beside": [[[0.001, 0.001]]] }));
    let preview = with(replan(ground), json!({ "preview": true }));
    session.call("project_replan", preview).await;

    let projects = session.dir.path().join("projects");
    for entry in walk(&projects) {
        if entry.to_string_lossy().ends_with("-shape.png") {
            fs::remove_file(entry).unwrap();
        }
    }
    let places = replan(belt_by(json!({ "on": [ON_BELT] })));
    let problem = session.fails("project_replan", places).await;
    has(&problem, &["outlines still work, but places do not"]);
    let outlined = area(
        "belt",
        BELT,
        json!({ "picture": "front", "paint": { "code": "72.051" } }),
    );
    session.call("project_replan", replan(outlined)).await;
}

fn walk(folder: &std::path::Path) -> Vec<std::path::PathBuf> {
    let entries = fs::read_dir(folder).unwrap().map(|e| e.unwrap().path());
    let deeper = |p: std::path::PathBuf| if p.is_dir() { walk(&p) } else { vec![p] };
    entries.flat_map(deeper).collect()
}
