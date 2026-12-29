//! Saves pictures of the screens to `target/screens/`. Has its own `main`, because drawing needs
//! the main thread on macOS. With a data folder as argument, it shows the projects in there.

mod common;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use gpui_kit::{
    Entity, HeadlessAppContext, WindowHandle, assets::Assets, component::Root, platform, px, size,
};
use paint_desktop::{Desk, prepare, state::Place, work::PaintId};

struct Camera {
    cx: HeadlessAppContext,
    folder: PathBuf,
}

struct Shot {
    window: WindowHandle<Root>,
    desk: Entity<Desk>,
}

impl Camera {
    fn new() -> Self {
        let text = platform::current_platform(true).text_system();
        let mut cx = HeadlessAppContext::with_platform(
            text,
            Arc::new(Assets),
            platform::current_headless_renderer,
        );
        cx.update(prepare);
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/screens");
        fs::create_dir_all(&folder).unwrap();
        Self { cx, folder }
    }

    fn open(&mut self, data: &Path, language: &str, width: f32) -> Shot {
        let mut desk = None;
        let height = if width < 1000.0 { 1000.0 } else { 900.0 };
        let window = self
            .cx
            .open_window(size(px(width), px(height)), |window, cx| {
                let (own, root) = {
                    use gpui_kit::AppContext as _;
                    let mut own = None;
                    let root = cx.new(|cx| {
                        let (desk, root) = common::new_desk(data, language, window, cx);
                        own = Some(desk);
                        root
                    });
                    (own, root)
                };
                desk = own;
                root
            });
        Shot {
            window: window.unwrap(),
            desk: desk.unwrap(),
        }
    }

    fn update(
        &mut self,
        shot: &Shot,
        change: impl FnOnce(&mut Desk, &mut gpui_kit::Window, &mut gpui_kit::Context<Desk>),
    ) {
        let desk = shot.desk.clone();
        let done = self.cx.update_window(shot.window.into(), |_, window, cx| {
            desk.update(cx, |desk, cx| change(desk, window, cx));
        });
        done.unwrap();
        self.cx.run_until_parked();
    }

    /// Takes over what the background threads finish, until they are done.
    fn settle(&mut self, shot: &Shot) {
        let start = Instant::now();
        loop {
            self.update(shot, Desk::receive_all);
            let desk = shot.desk.clone();
            let is_busy = self.cx.update(|cx| desk.read(cx).is_waiting());
            if !is_busy {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(20), "still waiting");
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn save(&mut self, shot: &Shot, name: &str) {
        self.settle(shot);
        let picture = self.cx.capture_screenshot(shot.window.into()).unwrap();
        picture
            .save(self.folder.join(format!("{name}.png")))
            .unwrap();
    }
}

fn main() {
    let mut camera = Camera::new();
    let given = std::env::args()
        .skip(1)
        .map(PathBuf::from)
        .find(|p| p.is_dir());
    let knight = common::knight();
    let data = given.unwrap_or_else(|| {
        let stored = knight.save();
        common::mark(&knight, &stored, "cloak");
        knight.save_simple("Dragon");
        common::data(&knight)
    });
    for language in ["en", "ru", "en-XA"] {
        for width in [480.0, 700.0, 1100.0, 1440.0] {
            let shot = camera.open(&data, language, width);
            let name = |what: &str| format!("{what}-{language}-{width}");
            camera.update(&shot, |desk, _, _| desk.state.go(Place::Projects));
            camera.save(&shot, &name("projects"));
            let folder = first_project(&mut camera, &shot);
            camera.update(&shot, |desk, window, cx| {
                desk.open_project(&folder, window, cx)
            });
            camera.save(&shot, &name("project"));
            camera.update(&shot, |desk, window, cx| desk.choose_area(1, window, cx));
            camera.save(&shot, &name("project-other-area"));
            camera.update(&shot, |desk, window, cx| desk.open_shelf(window, cx));
            camera.save(&shot, &name("shelf"));
            camera.update(&shot, |desk, _, cx| {
                let code = "72.021".into();
                let vendor = "Vallejo".into();
                desk.open_paint(PaintId { vendor, code }, cx);
            });
            camera.save(&shot, &name("shelf-paint"));
            camera.update(&shot, |desk, window, cx| {
                desk.search_for("72.031", window, cx);
                let code = "72.031".into();
                let vendor = "Vallejo".into();
                desk.open_paint(PaintId { vendor, code }, cx);
            });
            camera.save(&shot, &name("shelf-mix"));
            camera.update(&shot, |desk, window, cx| {
                desk.search_for("Moss Dream", window, cx);
                desk.describe_new(window, cx);
            });
            camera.save(&shot, &name("shelf-new"));
        }
    }
}

fn first_project(camera: &mut Camera, shot: &Shot) -> String {
    let desk = shot.desk.clone();
    camera.cx.update(|cx| {
        let list = desk.read(cx).state.list.as_ref().unwrap();
        list.as_ref().unwrap().projects[0].folder()
    })
}
