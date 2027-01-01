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
    AnyWindowHandle, App, AppContext as _, Bounds, Context, Entity, ExternalPaths, FileDropEvent,
    InputEvent as _, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, PlatformInput, Point,
    TestAppContext, VisualTestContext, Window,
    component::Root,
    point, px, size,
    test::{ElementSnapshot, TestQueryExt as _, TestWindowExt as _},
};
use paint_core::{
    catalogue::{PaintRef, ResolvedPaint},
    mixer::KubelkaMunk,
    plan::Pictures,
    project::{Project, Shelf, StepRef},
    projects::Stored,
    replacements::replace,
    shelf::{NewPaint, PaintChange},
};
use paint_desktop::{Desk, Start, chrome::Chrome, prepare, words::ARTIFICIAL, work::PaintId};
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

/// Takes a paint off the shelf.
pub fn take_off(knight: &Knight, code: &str) {
    let paint = PaintRef {
        code: Some(code.into()),
        ..Default::default()
    };
    let change = PaintChange {
        owned: Some(false),
        ..Default::default()
    };
    core::store_in(&data(knight))
        .update(&paint, change)
        .unwrap();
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
    let at = StepRef::area(area, None);
    let shelf = Shelf::new(&knight.paints);
    change(knight, stored, |p| {
        p.mark(&at, true, &shelf).unwrap();
    })
}

/// Where a project keeps one of its pictures.
pub fn picture_file(knight: &Knight, stored: &Stored, at: usize) -> PathBuf {
    let folder = knight.projects().join(stored.folder());
    let name = &stored.project.pictures[at].file;
    let places = [folder.join("pictures").join(name), folder.join(name)];
    places.into_iter().find(|p| p.exists()).unwrap()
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
    changed_desk(data, language, |_| (), window, cx)
}

fn changed_desk(
    data: &Path,
    language: &str,
    change: impl FnOnce(&mut Start),
    window: &mut Window,
    cx: &mut Context<Root>,
) -> (Entity<Desk>, Root) {
    let mut start = Start::read(data);
    change(&mut start);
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

pub fn start_in(cx: &mut TestAppContext, data: &Path, language: &str, size: (f32, f32)) -> Screen {
    start_changed(cx, data, language, size, |_| ())
}

/// Starts with something else than the program would.
pub fn start_with(cx: &mut TestAppContext, data: &Path, change: impl FnOnce(&mut Start)) -> Screen {
    start_changed(cx, data, "en", (1440.0, 900.0), change)
}

/// Pressing and letting go of a mouse button.
pub fn press_of(button: MouseButton, position: Point<Pixels>) -> [PlatformInput; 2] {
    let down = MouseDownEvent {
        button,
        position,
        click_count: 1,
        ..Default::default()
    };
    let up = MouseUpEvent {
        button,
        position,
        click_count: 1,
        ..Default::default()
    };
    [down.to_platform_input(), up.to_platform_input()]
}

fn start_changed(
    cx: &mut TestAppContext,
    data: &Path,
    language: &str,
    (width, height): (f32, f32),
    change: impl FnOnce(&mut Start),
) -> Screen {
    cx.update(prepare);
    let mut desk = None;
    let window = cx.open_window(size(px(width), px(height)), |window, cx| {
        let (own, root) = changed_desk(data, language, change, window, cx);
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

    /// Waits until this many pictures are ready.
    pub fn wait_for_pictures(&self, cx: &mut TestAppContext, count: usize) {
        self.wait_until(cx, "the pictures", |s, cx| {
            s.desk
                .read_with(cx, |desk, _| desk.ready_pictures() >= count)
        });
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

    /// Where a square picture is drawn, which is above its bar if it has one.
    pub fn square_in(&self, cx: &mut TestAppContext, id: &str) -> Bounds<Pixels> {
        let mut space = self.find(cx, id).bounds();
        if !id.starts_with("overview-") {
            let room = |desk: &Desk, _: &App| desk.view.room.get();
            space.size.height -= self.desk.read_with(cx, room);
        }
        let side = space.size.width.min(space.size.height);
        Bounds::centered_at(space.center(), size(side, side))
    }

    /// Clicks a place of a square picture, as fractions of its sides.
    pub fn click_in(&self, cx: &mut TestAppContext, id: &str, x: f64, y: f64) {
        let start = self.find(cx, id).bounds().origin;
        let square = self.square_in(cx, id);
        let side = square.size.width;
        let offset = square.origin - start + point(side * x as f32, side * y as f32);
        let id = id.to_owned();
        self.update(cx, |window, cx| window.click_at(id, offset, cx));
        self.refresh(cx);
    }

    /// Clicks the middle of a patch in the photo that is refined, and waits for the result.
    pub fn click_photo(&self, cx: &mut TestAppContext, [x0, y0, x1, y1]: [f64; 4]) {
        self.click_in(cx, "photo", (x0 + x1) / 2.0, (y0 + y1) / 2.0);
        self.settle(cx);
    }

    /// Waits until everything that is shown is there.
    pub fn settle(&self, cx: &mut TestAppContext) {
        self.wait_until(cx, "the answer", |s, cx| {
            s.desk.read_with(cx, |desk, _| !desk.is_waiting())
        });
    }

    /// Chooses a file as the dialog of the system would.
    pub fn choose_photo(&self, cx: &mut TestAppContext, file: &Path) {
        self.click(cx, "choose-photo");
        assert!(cx.did_prompt_for_paths());
        let file = file.to_owned();
        cx.simulate_path_prompt_response(|_| Some(vec![file]));
        self.refresh(cx);
        self.settle(cx);
    }

    /// Moves the focus with Tab, which also scrolls to it.
    pub fn reach(&self, cx: &mut TestAppContext, id: &str) {
        for _ in 0..80 {
            if self.find(cx, id).try_focused() == Ok(Some(true)) {
                return;
            }
            self.press(cx, "tab");
        }
        panic!("{id} is not reached");
    }

    /// Presses a button that may be scrolled away.
    pub fn reach_and_press(&self, cx: &mut TestAppContext, id: &str) {
        self.reach(cx, id);
        self.press(cx, "enter");
    }

    /// Presses a button that asks for files, and answers with these.
    pub fn choose_files(&self, cx: &mut TestAppContext, button: &str, files: &[PathBuf]) {
        self.click(cx, button);
        assert!(cx.did_prompt_for_paths());
        let files = files.to_vec();
        cx.simulate_path_prompt_response(|_| Some(files));
        self.refresh(cx);
        self.settle(cx);
    }

    /// Makes a stroke with the brush in a square picture, between places as fractions.
    pub fn brush(&self, cx: &mut TestAppContext, from: [f64; 2], to: [f64; 2]) {
        let square = self.square_in(cx, "canvas");
        let (start, side) = (square.origin, square.size.width);
        let at = |[x, y]: [f64; 2]| start + point(side * x as f32, side * y as f32);
        self.update(cx, |window, cx| window.drag(at(from), at(to), cx));
        self.refresh(cx);
        self.settle(cx);
    }

    /// Clicks a patch and says which paint it is.
    pub fn measure(&self, cx: &mut TestAppContext, patch: [f64; 4], paint: &str) {
        self.click_photo(cx, patch);
        self.input(cx, paint);
        self.press(cx, "enter");
        self.settle(cx);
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

    /// Replaces the text of the field that has the focus.
    pub fn replace(&self, cx: &mut TestAppContext, text: &str) {
        self.press(cx, SELECT_ALL);
        self.input(cx, text);
    }

    /// Whether the window may be closed.
    pub fn close(&self, cx: &mut TestAppContext) -> bool {
        VisualTestContext::from_window(self.window, cx).simulate_close()
    }

    /// Fills a field of the form for a new paint.
    pub fn desk_input(&self, cx: &mut TestAppContext, field: &str, text: &str) {
        self.click(cx, &format!("field-{field}"));
        self.replace(cx, text);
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

/// Files that the system drags over the window.
impl Screen {
    pub fn with_chrome(self, cx: &mut TestAppContext, chrome: Chrome) -> Self {
        self.desk.update(cx, |desk, cx| {
            desk.chrome = chrome;
            cx.notify();
        });
        self.refresh(cx);
        self
    }

    fn drag_event(&self, cx: &mut TestAppContext, event: FileDropEvent) {
        self.update(cx, |window, cx| {
            window.dispatch_event(event.to_platform_input(), cx);
        });
        self.refresh(cx);
    }

    /// Holds the files over the middle of the window.
    pub fn drag_over(&self, cx: &mut TestAppContext, files: &[PathBuf]) {
        let position = self.update(cx, |window, _| window.viewport_size().center());
        let paths = ExternalPaths(files.iter().cloned().collect());
        self.drag_event(cx, FileDropEvent::Entered { position, paths });
        self.drag_event(cx, FileDropEvent::Pending { position });
    }

    pub fn drag_away(&self, cx: &mut TestAppContext) {
        self.drag_event(cx, FileDropEvent::Exited);
        self.drag_event(cx, FileDropEvent::Ended);
    }

    /// Lets go of the files that are over the window, and waits for the result.
    pub fn let_go(&self, cx: &mut TestAppContext) {
        let position = self.update(cx, |window, _| window.viewport_size().center());
        self.drag_event(cx, FileDropEvent::Submit { position });
        self.drag_event(cx, FileDropEvent::Ended);
        self.settle(cx);
    }
}

/// A project "Orc" whose ring needs a paint that is used up, with all three ways to do without it.
pub fn sold_out(knight: &mut Knight) -> (PaintId, Stored) {
    let store = core::store_in(&data(knight));
    let paints = store.paints().unwrap();
    let mut all = paints.iter().filter(|p| !p.owned && p.in_use && p.mixable);
    let has_all = |p: &&ResolvedPaint| replace(&KubelkaMunk, &paints, p, &[]).ways.len() == 3;
    let paint = all.find(has_all).unwrap();
    own(knight, &[&paint.code]);
    knight.paints = store.paints().unwrap();
    let ring = json!([{ "name": "ring", "paint": { "code": paint.code } }]);
    let stored = save_areas(knight, "Orc", ring);
    take_off(knight, &paint.code);
    (PaintId::of(paint), stored)
}
