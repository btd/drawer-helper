//! A knight seen from two sides, and a store for its projects.

use std::path::{Path, PathBuf};

use paint_core::{
    catalogue::ResolvedPaint,
    colour::Lab,
    mixer::KubelkaMunk,
    plan::{PlanRequest, Step, plan_in},
    project::{Project, ProjectArea, ProjectStep},
    projects::{DataError, ProjectStore, Stored},
    replan::{Replan, Replanned, replan},
};
use serde_json::{Value, json};
use tempfile::TempDir;

use super::{Fill, SHELF, outline, paints_with, picture, tones};

pub const CLOAK: [f64; 4] = [0.0, 0.0, 0.5, 1.0];
pub const ARMOUR: [f64; 4] = [0.5, 0.0, 1.0, 0.9];
pub const BELT: [f64; 4] = [0.5, 0.9, 0.9, 1.0];
pub const PACK: [f64; 4] = [0.2, 0.2, 0.6, 0.7];

/// Dark, middle and light tones of a colour in equal shares.
pub fn shaded(l: f64, a: f64, b: f64) -> Fill {
    let tone = |by: f64| (Lab::new(l + by, a, b), 1.0 / 3.0);
    tones(vec![tone(-15.0), tone(0.0), tone(15.0)], 0.5)
}

pub fn on(picture: &str, name: &str, place: [f64; 4]) -> Value {
    json!({ "name": name, "picture": picture, "outlines": [outline(place)] })
}

pub struct Knight {
    pub dir: TempDir,
    pub paints: Vec<ResolvedPaint>,
    pub store: ProjectStore,
}

impl Knight {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let front = [
            (CLOAK, shaded(45.0, -2.0, -20.0)),
            (ARMOUR, shaded(55.0, 0.0, 0.0)),
            (BELT, shaded(40.0, 12.0, 18.0)),
        ];
        let back = [
            (CLOAK, shaded(38.0, -2.0, -22.0)),
            (PACK, shaded(45.0, 14.0, 22.0)),
        ];
        picture(dir.path(), "front.png", (100, 100), &front);
        picture(dir.path(), "back.png", (100, 100), &back);
        Self {
            paints: paints_with(&[&SHELF[..], &["72.040", "72.045"]].concat()),
            store: ProjectStore::new(dir.path().join("data")),
            dir,
        }
    }

    pub fn file(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    pub fn projects(&self) -> PathBuf {
        self.dir.path().join("data/projects")
    }

    pub fn front_and_back(&self) -> Value {
        json!([
            { "label": "front", "file": self.file("front.png") },
            { "label": "back", "file": self.file("back.png") },
        ])
    }

    pub fn request(&self, pictures: Value, areas: Value) -> PlanRequest {
        serde_json::from_value(json!({ "pictures": pictures, "areas": areas })).unwrap()
    }

    pub fn project(&self, name: &str, request: &PlanRequest) -> Project {
        let pictures = request.open().unwrap();
        let plan = plan_in(&KubelkaMunk, &self.paints, &request.areas, &pictures).unwrap();
        assert!(plan.not_planned.is_empty(), "{:?}", plan.not_planned);
        Project::new(name, None, &request.areas, &pictures, &plan).unwrap()
    }

    pub fn save_as(&self, name: &str, request: &PlanRequest) -> Result<Stored, DataError> {
        let project = self.project(name, request);
        self.store.save_new(project, &request.open().unwrap(), None)
    }

    /// Cloak, armour and belt from the front, and a pack from the back.
    pub fn save(&self) -> Stored {
        let request = self.request(
            self.front_and_back(),
            json!([
                on("front", "cloak", CLOAK),
                on("front", "armour", ARMOUR),
                on("front", "belt", BELT),
                on("back", "pack", PACK),
            ]),
        );
        self.save_as("Knight", &request).unwrap()
    }

    /// One area without a picture.
    pub fn save_simple(&self, name: &str) -> Stored {
        self.save_as(name, &self.simple()).unwrap()
    }

    pub fn simple(&self) -> PlanRequest {
        let areas = json!([{ "name": "cloak", "colours": { "base": { "lab": [45, -2, -20] } } }]);
        serde_json::from_value(json!({ "areas": areas, "pictures": [
            { "label": "front", "file": self.file("front.png") }
        ] }))
        .unwrap()
    }

    pub fn try_replan(&self, stored: &Stored, change: Value) -> Result<Replanned, String> {
        replan(&KubelkaMunk, &self.paints, stored, &replan_from(change))
    }

    pub fn replan(&self, stored: &Stored, change: Value) -> Replanned {
        self.try_replan(stored, change).unwrap()
    }
}

pub fn replan_from(change: Value) -> Replan {
    let list = |name: &str| change.get(name).cloned().unwrap_or_else(|| json!([]));
    let is = |name: &str| change.get(name) == Some(&json!(true));
    Replan {
        areas: serde_json::from_value(list("areas")).unwrap(),
        rename_areas: serde_json::from_value(list("rename_areas")).unwrap(),
        pictures: serde_json::from_value(list("pictures")).unwrap(),
        leave_out: serde_json::from_value(list("leave_out")).unwrap(),
        remove_areas: serde_json::from_value(list("remove_areas")).unwrap(),
        order: serde_json::from_value(list("order")).unwrap(),
        effects: serde_json::from_value(list("effects")).unwrap(),
        remove_effects: serde_json::from_value(list("remove_effects")).unwrap(),
        lose_done: is("lose_done"),
        use_shelf: is("use_shelf"),
        keep: is("keep"),
    }
}

pub fn area<'a>(project: &'a Project, name: &str) -> &'a ProjectArea {
    &project.areas[project.area(name).unwrap()]
}

pub fn step<'a>(project: &'a Project, name: &str, step: Step) -> &'a ProjectStep {
    let area = area(project, name);
    area.steps.iter().find(|s| s.step == step).unwrap()
}

pub fn files_in(folder: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(folder).into_iter().flatten();
    let mut names: Vec<_> = entries
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}
