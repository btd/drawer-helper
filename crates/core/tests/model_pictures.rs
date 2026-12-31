//! Pictures of models in projects, and areas in them.

mod common;
mod models;

use std::{fs, path::PathBuf};

use common::{
    knight::{ARMOUR, CLOAK, Knight, files_in, on},
    outline,
};
use models::{box_with_belt, folder_with};
use paint_core::{
    edit::ProjectEdit,
    message::PictureProblem,
    mixer::KubelkaMunk,
    model::Side,
    plan::{PaintPlan, PictureInput, Pictures, PlanRequest, PlanWarning, Source, Step, plan},
    project::{Project, Shelf},
    projects::Stored,
    replan::{Replan, Replanned, replan},
};
use serde_json::{Value, json};
use tempfile::TempDir;

struct Bench {
    knight: Knight,
    model: TempDir,
}

fn pictures(inputs: Value) -> Result<Pictures, String> {
    let inputs: Vec<PictureInput> = serde_json::from_value(inputs).unwrap();
    let mut pictures = Pictures::default();
    pictures.add_all(&inputs).map(|()| pictures)
}

impl Bench {
    fn new() -> Self {
        Self {
            knight: Knight::new(),
            model: folder_with(&box_with_belt()),
        }
    }

    fn view(&self, label: &str, side: &str) -> Value {
        json!({ "label": label, "model": { "folder": self.model.path(), "side": side } })
    }

    fn save(&self, inputs: Value) -> Stored {
        let pictures = pictures(inputs).unwrap();
        let project = Project::without_areas("Knight", None, &pictures).unwrap();
        self.knight
            .store
            .save_new(project, &pictures, None)
            .unwrap()
    }

    fn update(&self, stored: &Stored, edit: Value) -> Result<Stored, String> {
        let own = |field: &str| edit.get(field).cloned().unwrap_or_else(|| json!([]));
        let edit = ProjectEdit {
            add_pictures: serde_json::from_value(own("add_pictures")).unwrap(),
            remove_pictures: serde_json::from_value(own("remove_pictures")).unwrap(),
            notes: serde_json::from_value(own("notes")).unwrap(),
            done: serde_json::from_value(own("done")).unwrap(),
            ..Default::default()
        };
        let shelf = Shelf::new(&self.knight.paints);
        let edited = edit.apply(&KubelkaMunk, &shelf, stored)?;
        let store = &self.knight.store;
        let saved = store.save_change(stored, edited.project, &edited.pictures);
        saved.map_err(|e| e.to_string())
    }

    fn replan(&self, stored: &Stored, change: Replan) -> Result<Replanned, String> {
        replan(&KubelkaMunk, &self.knight.paints, stored, &change)
    }

    fn plan(&self, pictures: Value, areas: Value) -> Result<PaintPlan, String> {
        let request = json!({ "pictures": pictures, "areas": areas });
        let request: PlanRequest = serde_json::from_value(request).unwrap();
        plan(&KubelkaMunk, &self.knight.paints, &request)
    }

    fn copies(&self) -> Vec<String> {
        files_in(&self.folder().join("pictures"))
    }

    fn folder(&self) -> PathBuf {
        let projects = self.knight.projects();
        projects.join(&files_in(&projects)[0])
    }
}

fn change(areas: Value) -> Replan {
    Replan {
        areas: serde_json::from_value(areas).unwrap(),
        ..Default::default()
    }
}

fn with(mut value: Value, more: Value) -> Value {
    let more = more.as_object().unwrap().clone();
    value.as_object_mut().unwrap().extend(more);
    value
}

fn parsed(folder: &std::path::Path) -> Value {
    serde_json::from_slice(&fs::read(folder.join("project.json")).unwrap()).unwrap()
}

// Files

#[test]
fn a_picture_of_a_model_is_saved_with_its_view_and_shape() {
    let bench = Bench::new();
    let folder = bench.model.path();
    let back = json!({ "label": "back", "kind": "progress",
        "model": { "folder": folder, "hide": ["belt-1"], "side": "back_left" } });
    let stored = bench.save(json!([bench.view("front", "front"), back]));
    let [front, back] = stored.project.pictures.as_slice() else {
        panic!();
    };
    assert_eq!(front.model.as_ref().unwrap().side(), Side::Front);
    let saved = parsed(&bench.folder())["pictures"][1]["model"].clone();
    let shape = back.model.as_ref().unwrap().shape.clone();
    let expected = json!({ "folder": folder, "hidden": ["belt-1.stl"], "up": "z", "front": 0.0,
        "turn": [135.0, 0.0], "shape": shape });
    assert_eq!(saved, expected);

    assert_eq!(bench.copies().len(), 4);
    for own in [front, back] {
        assert_eq!(stored.open_picture(own).unwrap().id, own.id);
        let shape = stored.open_shape(own).unwrap().unwrap();
        assert_eq!(shape.width.max(shape.height), 1400);
    }
    let again = bench.knight.store.find("Knight").unwrap();
    assert_eq!(again.project, stored.project);
}

#[test]
fn the_same_view_twice_is_kept_once() {
    let bench = Bench::new();
    let stored = bench.save(json!([
        bench.view("front", "front"),
        bench.view("again", "front")
    ]));
    assert_eq!(stored.project.pictures.len(), 1);
    let add = json!({ "add_pictures": [bench.view("third", "front")] });
    let stored = bench.update(&stored, add).unwrap();
    assert_eq!(stored.project.pictures.len(), 1);
    assert_eq!(bench.copies().len(), 2);
}

#[test]
fn both_files_stay_while_the_change_can_be_taken_back() {
    let bench = Bench::new();
    let stored = bench.save(json!([
        bench.view("front", "front"),
        bench.view("back", "back")
    ]));
    let stored = bench
        .update(&stored, json!({ "remove_pictures": ["back"] }))
        .unwrap();
    assert_eq!(bench.copies().len(), 4);
    let undone = bench.knight.store.undo("Knight", &stored.revision).unwrap();
    let back = undone.after.project.find_picture("back").unwrap();
    assert!(undone.after.open_shape(back).unwrap().is_some());

    let stored = bench
        .update(&undone.after, json!({ "remove_pictures": ["back"] }))
        .unwrap();
    let note = json!({ "notes": [{ "text": "two" }] });
    let stored = bench.update(&stored, note).unwrap();
    assert_eq!(bench.copies().len(), 2);
    let deleted = bench
        .knight
        .store
        .delete("Knight", &stored.revision)
        .unwrap();
    assert!(deleted.left.is_empty());
    assert!(files_in(&bench.knight.projects()).is_empty());
}

#[test]
fn a_project_does_not_need_the_model_files() {
    let bench = Bench::new();
    let area = with(
        on("front", "belt", [0.2, 0.4, 0.8, 0.6]),
        json!({ "paint": { "code": "72.051" } }),
    );
    let stored = bench.save(json!([bench.view("front", "front")]));
    let planned = bench.replan(&stored, change(json!([area]))).unwrap();
    let store = &bench.knight.store;
    let stored = store
        .save_change(&stored, planned.project, &planned.pictures)
        .unwrap();
    fs::remove_dir_all(bench.model.path()).unwrap();

    let stored = bench
        .update(&stored, json!({ "done": [{ "area": "belt" }] }))
        .unwrap();
    assert!(
        stored
            .open_pictures()
            .iter()
            .all(|(_, p)| matches!(p, Ok(Some(_))))
    );
    let more = json!([{ "name": "belt", "outlines": [outline([0.3, 0.4, 0.8, 0.6])] }]);
    bench.replan(&stored, change(more)).unwrap();

    let add = json!({ "add_pictures": [{ "label": "left", "model": { "side": "left" } }] });
    let problem = bench.update(&stored, add).unwrap_err();
    assert!(
        problem.contains("picture \"left\": cannot open the folder"),
        "{problem}"
    );
}

#[test]
fn a_lost_shape_does_not_make_the_project_damaged() {
    let bench = Bench::new();
    let stored = bench.save(json!([bench.view("front", "front")]));
    let shape = bench
        .copies()
        .into_iter()
        .find(|n| n.contains("-shape"))
        .unwrap();
    let shape = bench.folder().join("pictures").join(shape);
    let front = &stored.project.pictures[0];

    fs::write(&shape, "x").unwrap();
    let changed = stored.open_shape(front).unwrap_err();
    assert!(matches!(
        changed,
        PictureProblem::ShapeMissing { detail: None, .. }
    ));
    fs::remove_file(&shape).unwrap();
    let missing = stored.open_shape(front).unwrap_err();
    assert!(matches!(
        missing,
        PictureProblem::ShapeMissing {
            detail: Some(_),
            ..
        }
    ));
    assert!(
        missing.to_string().contains("outlines still work"),
        "{missing}"
    );
    assert!(bench.knight.store.list().unwrap().damaged.is_empty());
    assert!(stored.open_picture(front).is_ok());

    // The same view from another place repairs it.
    let moved = folder_with(&box_with_belt());
    let same = json!({ "label": "again", "model": { "folder": moved.path(), "side": "front" } });
    let stored = bench
        .update(&stored, json!({ "add_pictures": [same] }))
        .unwrap();
    let front = &stored.project.pictures[0];
    assert!(stored.open_shape(front).unwrap().is_some());
    assert_eq!(front.label, "front");
    assert_eq!(
        front.model.as_ref().unwrap().folder,
        moved.path().display().to_string()
    );
}

#[test]
fn a_view_with_wrong_fields_is_damaged() {
    let bench = Bench::new();
    bench.save(json!([bench.view("front", "front")]));
    let good = parsed(&bench.folder());
    for (field, value, expected) in [
        ("turn", json!([200.0, 0.0]), "turn must be"),
        ("front", json!(360.0), "front must be from 0 to below 360"),
        ("up", json!("w"), "up must be one of"),
        ("zoom", json!(30.0), "zoom must be from 1 to 20"),
        ("centre", json!([0.5, 2.0]), "centre must be"),
        ("folder", json!(" "), "folder is empty"),
        ("files", json!([]), "files is empty"),
        ("shape", json!("abc"), "shape must be"),
        ("side", json!("front"), "unknown field"),
    ] {
        let mut bad = good.clone();
        bad["pictures"][0]["model"][field] = value;
        let problem = Project::parse(bad.to_string().as_bytes()).unwrap_err();
        assert!(problem.contains(expected), "{field}: {problem}");
        assert!(problem.contains("picture 1 (front)"), "{field}: {problem}");
    }
}

// Requests

#[test]
fn a_view_is_taken_over_from_the_newest_picture_of_a_model() {
    let bench = Bench::new();
    let first = json!({ "label": "front", "model": { "folder": bench.model.path(), "hide": ["body"],
        "front": 90, "side": "front" } });
    let photo = json!({ "label": "photo", "file": bench.knight.file("front.png") });
    let stored = bench.save(json!([first, photo]));
    let left = json!({ "label": "left", "model": { "side": "left" } });
    let stored = bench
        .update(&stored, json!({ "add_pictures": [left] }))
        .unwrap();
    let view = stored.project.pictures[2].model.clone().unwrap();
    assert_eq!((view.hidden_parts(), view.front), (vec!["body"], 90.0));

    // A folder that is given starts anew.
    let stored = bench
        .update(
            &stored,
            json!({ "add_pictures": [bench.view("all", "left")] }),
        )
        .unwrap();
    let view = stored.project.pictures[3].model.clone().unwrap();
    assert!(view.hidden.is_empty() && view.front == 0.0);
}

#[test]
fn explains_pictures_it_cannot_take() {
    let bench = Bench::new();
    let file = bench.knight.file("front.png");
    let folder = bench.model.path();
    for (input, expected) in [
        (json!({}), "give the path of a file, or a view of a model"),
        (
            json!({ "file": file, "model": { "folder": folder, "side": "front" } }),
            "give file or model, not both",
        ),
        (
            json!({ "model": { "folder": folder } }),
            "needs side or turn",
        ),
        (json!({ "model": { "side": "front" } }), "folder is missing"),
        (
            json!({ "model": { "folder": folder, "side": "front", "hide": ["leg"] } }),
            "there is no part \"leg\"",
        ),
    ] {
        let problem = pictures(json!([with(input, json!({ "label": "back" }))])).unwrap_err();
        assert!(problem.starts_with("picture \"back\": "), "{problem}");
        assert!(problem.contains(expected), "{problem}");
    }
}

// No colour from a model

const BELT: [f64; 4] = [0.1, 0.45, 0.9, 0.65];
const BODY: [f64; 4] = [0.1, 0.0, 0.9, 0.4];

#[test]
fn an_area_in_a_view_needs_a_colour() {
    let bench = Bench::new();
    let views = json!([bench.view("front", "front")]);
    for more in [
        json!({}),
        json!({ "colours": { "shadow": "#203040" } }),
        json!({ "colours": { "base": null } }),
        json!({ "steps": ["base"] }),
    ] {
        let area = with(on("front", "belt", BELT), more);
        let problem = bench.plan(views.clone(), json!([area])).unwrap_err();
        assert!(
            problem.contains("belt: it is outlined in a view of a 3D model"),
            "{problem}"
        );
        assert!(problem.contains("Give paint, or colours.base"), "{problem}");
    }
}

#[test]
fn a_given_colour_has_the_recipes_it_has_without_an_outline() {
    let bench = Bench::new();
    let views = json!([bench.view("front", "front")]);
    for more in [
        json!({ "colours": { "base": "#6A4A30" }, "steps": ["shadow", "base", "highlight"] }),
        json!({ "paint": { "code": "72.021" }, "surface": "textured" }),
        json!({ "paint": { "code": "72.054" } }),
    ] {
        let more = with(more, json!({ "share": 0.3 }));
        let outlined = with(on("front", "belt", BELT), more.clone());
        let plain = with(json!({ "name": "belt" }), more);
        let outlined = bench.plan(views.clone(), json!([outlined])).unwrap();
        let plain = bench.plan(views.clone(), json!([plain])).unwrap();
        let steps = |plan: &PaintPlan| {
            let steps = plan.areas[0].steps.iter();
            let step = |s: &paint_core::plan::PlanStep| {
                assert_ne!(s.source, Source::Measured);
                format!(
                    "{:?} {:?} {:?} {:?}",
                    s.step, s.original_colour, s.planned_colour, s.result.recommended
                )
            };
            steps.map(step).collect::<Vec<_>>()
        };
        assert_eq!(steps(&outlined), steps(&plain));
        assert_eq!(outlined.areas[0].warnings, plain.areas[0].warnings);
    }
}

#[test]
fn the_share_comes_from_the_outline() {
    let bench = Bench::new();
    let paint = json!({ "paint": { "code": "72.051" } });
    let belt = with(on("front", "belt", [0.1, 0.45, 0.9, 0.55]), paint.clone());
    let body = with(on("front", "body", BODY), paint);
    let plan = bench
        .plan(json!([bench.view("front", "front")]), json!([belt, body]))
        .unwrap();
    let [belt, body] = [&plan.areas[0], &plan.areas[1]];
    assert!((belt.share - 0.2).abs() < 0.01 && (body.share - 0.8).abs() < 0.01);
    for area in [belt, body] {
        assert!(!area.warnings.contains(&PlanWarning::ShareEstimated));
        assert!(!area.warnings.contains(&PlanWarning::SeveralColours));
    }
}

#[test]
fn a_point_in_a_view_is_not_a_colour() {
    let bench = Bench::new();
    let photo = json!({ "label": "photo", "file": bench.knight.file("front.png") });
    let views = json!([bench.view("front", "front"), photo]);
    let point =
        |picture: &str| json!({ "colours": { "base": { "picture": picture, "at": [0.3, 0.3] } } });
    let area = with(on("front", "belt", BELT), point("front"));
    let problem = bench.plan(views.clone(), json!([area])).unwrap_err();
    assert!(
        problem.contains("belt base: \"front\" is a view of a 3D model"),
        "{problem}"
    );
    let area = with(on("front", "belt", BELT), point("photo"));
    let plan = bench.plan(views, json!([area])).unwrap();
    let mut steps = plan.areas[0].steps.iter();
    let base = steps.find(|s| s.step == Step::Base).unwrap();
    assert_eq!(base.source, Source::Given);
}

#[test]
fn an_area_that_moves_to_a_view_needs_a_colour() {
    let bench = Bench::new();
    let stored = bench.knight.save();
    let add = json!({ "add_pictures": [bench.view("model", "front")] });
    let stored = bench.update(&stored, add).unwrap();
    let moved = on("model", "cloak", BODY);
    let problem = bench.replan(&stored, change(json!([moved]))).unwrap_err();
    assert!(
        problem.contains("cloak: it is outlined in a view"),
        "{problem}"
    );
    let given = with(moved, json!({ "paint": { "code": "72.021" } }));
    bench.replan(&stored, change(json!([given]))).unwrap();
}

#[test]
fn areas_in_a_render_and_in_a_view_share_one_project() {
    let bench = Bench::new();
    let render = json!({ "label": "render", "file": bench.knight.file("front.png") });
    let pictures = json!([render, bench.view("back", "back")]);
    let belt = with(
        on("back", "belt", BELT),
        json!({ "paint": { "code": "72.051" } }),
    );
    let areas = json!([
        on("render", "cloak", CLOAK),
        on("render", "armour", ARMOUR),
        belt
    ]);
    let plan = bench.plan(pictures, areas).unwrap();
    assert_eq!(plan.areas.len(), 3);
    assert_eq!(plan.areas[0].steps[1].source, Source::Measured);
    assert_eq!(plan.areas[2].steps[0].source, Source::Given);
    assert_eq!(plan.pictures.len(), 2);
}
