//! A desk on a prepared data folder, for the tests of the screens.
#![allow(dead_code)]

#[path = "../../../core/tests/common/mod.rs"]
pub mod core;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use core::{SHELF, knight::Knight};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, TestAppContext, Window,
    component::Root,
    px, size,
    test::{ElementSnapshot, TestQueryExt as _, TestWindowExt as _},
};
use paint_core::{
    catalogue::PaintRef,
    plan::Pictures,
    project::{Project, Shelf, StepRef},
    projects::Stored,
    shelf::NewPaint,
};
use paint_desktop::{Desk, Start, prepare, words::ARTIFICIAL};
use serde_json::{Value, json};

/// Leads to the search of the shelf.
pub const FIND: &str = if cfg!(target_os = "macos") {
    "cmd-f"
} else {
    "ctrl-f"
};
const SELECT_ALL: &str = if cfg!(target_os = "macos") {
    "cmd-a"
} else {
    "ctrl-a"
};
const PATIENCE: Duration = Duration::from_secs(8);

/// A knight whose shelf is in the data folder too.
pub fn knight() -> Knight {
    let knight = Knight::new();
    own(&knight, &SHELF);
    own(&knight, &["72.040", "72.045"]);
    knight
}

pub fn data(knight: &Knight) -> PathBuf {
    knight.dir.path().join("data")
}

pub fn own(knight: &Knight, codes: &[&str]) {
    let new = |code: &&str| NewPaint {
        paint: PaintRef {
            code: Some((*code).into()),
            ..Default::default()
        },
        ..Default::default()
    };
    let new = codes.iter().map(new).collect();
    core::store_in(&data(knight)).add(new).unwrap();
}

/// Changes a saved project as the agent would.
pub fn change(knight: &Knight, stored: &Stored, change: impl FnOnce(&mut Project)) -> Stored {
    let mut project = stored.project.clone();
    change(&mut project);
    let store = &knight.store;
    let saved = store.save_change(stored, project, &Pictures::default());
    saved.unwrap()
}

pub fn mark(knight: &Knight, stored: &Stored, area: &str) -> Stored {
    let at = StepRef {
        area: area.into(),
        step: None,
    };
    let shelf = Shelf::new(&knight.paints);
    change(knight, stored, |p| {
        p.mark(&at, true, &shelf).unwrap();
    })
}

/// Areas without a picture, in one project.
pub fn save_areas(knight: &Knight, name: &str, areas: Value) -> Stored {
    let request = knight.request(
        json!([{ "label": "front", "file": knight.file("front.png") }]),
        areas,
    );
    knight.save_as(name, &request).unwrap()
}

pub struct Screen {
    pub window: AnyWindowHandle,
    pub desk: Entity<Desk>,
}

/// A window whose desk is asked for news by the test, because the scheduler of the tests does not
/// allow other threads to wake it.
pub fn new_desk(
    data: &Path,
    language: &str,
    window: &mut Window,
    cx: &mut Context<Root>,
) -> (Entity<Desk>, Root) {
    let mut start = Start::read(data);
    start.system_language = Some(language.into());
    if language == ARTIFICIAL.code {
        start.memory.language = Some(language.into());
    }
    let desk = cx.new(|cx| Desk::new(data, start, Arc::new(|| ()), window, cx));
    let root = Root::new(desk.clone(), window, cx);
    (desk, root)
}

/// Starts with this project, and waits for its recipes.
pub fn open(cx: &mut TestAppContext, knight: &Knight, stored: &Stored) -> Screen {
    let text = json!({ "version": 1, "project": stored.folder() });
    fs::write(data(knight).join("desktop.json"), text.to_string()).unwrap();
    let screen = start(cx, &data(knight));
    let area = stored.project.areas[0].name();
    screen.wait_until(cx, "the project", |s, cx| {
        let labels = s.labels(cx);
        // The title of the recipes, and at least one more text for the button in the list.
        labels.iter().filter(|l| l.starts_with(area)).count() >= 2
    });
    screen
}

/// Opens the shelf and waits for its paints.
pub fn shelf(cx: &mut TestAppContext, data: &Path) -> Screen {
    let screen = start(cx, data);
    screen.refresh(cx);
    screen.press(cx, FIND);
    screen.wait_until(cx, "the shelf", |s, cx| {
        s.desk.read_with(cx, |desk, _| !desk.is_waiting())
    });
    screen
}

pub fn start(cx: &mut TestAppContext, data: &Path) -> Screen {
    start_in(cx, data, "en", (1440.0, 900.0))
}

pub fn start_in(
    cx: &mut TestAppContext,
    data: &Path,
    language: &str,
    (width, height): (f32, f32),
) -> Screen {
    cx.update(prepare);
    let mut desk = None;
    let window = cx.open_window(size(px(width), px(height)), |window, cx| {
        let (own, root) = new_desk(data, language, window, cx);
        desk = Some(own);
        window.activate_window();
        root
    });
    Screen {
        window: window.into(),
        desk: desk.unwrap(),
    }
}

impl Screen {
    pub fn update<T>(
        &self,
        cx: &mut TestAppContext,
        change: impl FnOnce(&mut Window, &mut App) -> T,
    ) -> T {
        let done = cx.update_window(self.window, |_, window, cx| change(window, cx));
        done.unwrap()
    }

    /// Takes over what the background threads have finished, and draws.
    pub fn refresh(&self, cx: &mut TestAppContext) {
        cx.run_until_parked();
        self.update(cx, |window, cx| {
            self.desk
                .update(cx, |desk, cx| desk.receive_all(window, cx));
            window.render_frame(cx);
        });
    }

    pub fn wait_until(
        &self,
        cx: &mut TestAppContext,
        what: &str,
        is_so: impl Fn(&Self, &mut TestAppContext) -> bool,
    ) {
        let start = Instant::now();
        loop {
            self.refresh(cx);
            if is_so(self, cx) {
                return;
            }
            assert!(
                start.elapsed() < PATIENCE,
                "{what} did not happen. Shown: {:#?}",
                self.labels(cx)
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// Waits until this text is shown.
    pub fn wait_for(&self, cx: &mut TestAppContext, text: &str) {
        self.wait_until(cx, text, |screen, cx| screen.shows(cx, text));
    }

    pub fn elements(&self, cx: &mut TestAppContext) -> Vec<ElementSnapshot> {
        self.update(cx, |window, _| window.elements())
    }

    /// All texts and names of controls, from top to bottom.
    pub fn labels(&self, cx: &mut TestAppContext) -> Vec<String> {
        let elements = self.elements(cx).into_iter();
        elements
            .filter_map(|e| Some(e.label()?.to_owned()))
            .collect()
    }

    pub fn shows(&self, cx: &mut TestAppContext, text: &str) -> bool {
        self.labels(cx).iter().any(|l| l == text)
    }

    #[track_caller]
    pub fn sees(&self, cx: &mut TestAppContext, texts: &[&str]) {
        let labels = self.labels(cx);
        for text in texts {
            assert!(
                labels.iter().any(|l| l == text),
                "{text} not in {labels:#?}"
            );
        }
    }

    #[track_caller]
    pub fn sees_not(&self, cx: &mut TestAppContext, texts: &[&str]) {
        let labels = self.labels(cx);
        for text in texts {
            assert!(
                !labels.iter().any(|l| l.contains(text)),
                "{text} is in {labels:#?}"
            );
        }
    }

    pub fn click(&self, cx: &mut TestAppContext, id: &str) {
        let id = id.to_owned();
        self.update(cx, |window, cx| window.click(id, cx));
        self.refresh(cx);
    }

    pub fn press(&self, cx: &mut TestAppContext, key: &str) {
        self.update(cx, |window, cx| window.press(key, cx));
        self.refresh(cx);
    }

    /// Types into what has the focus.
    pub fn input(&self, cx: &mut TestAppContext, text: &str) {
        self.update(cx, |window, cx| window.input(text, cx));
        self.refresh(cx);
    }

    /// Fills a field of the form for a new paint.
    pub fn desk_input(&self, cx: &mut TestAppContext, field: &str, text: &str) {
        self.click(cx, &format!("field-{field}"));
        self.press(cx, SELECT_ALL);
        self.input(cx, text);
    }

    /// Whether a text contains this one.
    pub fn mentions(&self, cx: &mut TestAppContext, text: &str) -> bool {
        self.labels(cx).iter().any(|l| l.contains(text))
    }

    pub fn find(&self, cx: &mut TestAppContext, id: &str) -> ElementSnapshot {
        let id = id.to_owned();
        self.update(cx, |window, _| window.find(id))
    }

    /// Whether this control is the current one of its group.
    pub fn is_current(&self, cx: &mut TestAppContext, id: &str) -> bool {
        self.find(cx, id).selected() == Some(true)
    }
}
