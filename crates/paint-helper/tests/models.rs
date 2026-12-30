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
