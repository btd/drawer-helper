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

use common::core::cell;
use gpui_kit::{
    Entity, HeadlessAppContext, WindowHandle, assets::Assets, component::Root, platform, px, size,
};
use paint_desktop::{
    Desk, prepare,
    state::{Choice, Neutral, Place},
    work::PaintId,
};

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
    let photo = data.join("photo.jpeg");
    if !photo.exists() {
        common::core::Card::new()
            .patch(cell(0, 0), [192; 3])
            .patch(cell(1, 1), [150, 40, 40])
            .patch(cell(2, 1), [40, 60, 150])
            .light(|_, _| [0.9, 0.8, 0.6])
            .save(&data, "photo.jpeg");
    }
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
            refine(&mut camera, &shot, &photo, name);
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

/// Goes through the states of refining. The places to press are in `places.txt` beside the photo:
/// x, y and code in each line, the neutral one first.
fn refine(camera: &mut Camera, shot: &Shot, photo: &Path, name: impl Fn(&str) -> String) {
    let places = fs::read_to_string(photo.with_file_name("places.txt"));
    let places = places.unwrap_or_else(|_| "0.1 0.1 74.601\n0.3 0.3 72.010\n0.5 0.3 72.021".into());
    let places = places.lines().map(|line| {
        let parts: Vec<_> = line.split(' ').collect();
        let at = [parts[0], parts[1]].map(|v| v.parse().unwrap());
        let (vendor, code) = ("Vallejo".into(), parts[2].into());
        (at, PaintId { vendor, code })
    });
    let places: Vec<([f64; 2], PaintId)> = places.collect();
    camera.update(shot, |desk, window, cx| {
        desk.start_refining(None, window, cx);
    });
    camera.save(shot, &name("refine"));
    camera.update(shot, |desk, _, cx| desk.open_photo(photo.to_owned(), cx));
    camera.save(shot, &name("refine-photo"));
    for (index, (at, paint)) in places.iter().enumerate() {
        camera.update(shot, |desk, window, cx| {
            let refine = desk.state.refine.as_mut().unwrap();
            let photo = refine.photo.as_mut().unwrap();
            if index == 0 {
                photo.choice = Choice::Is(Neutral::Paint(paint.clone()));
            }
            desk.press_photo(*at, window, cx);
        });
        camera.settle(shot);
        if index == 1 {
            camera.save(shot, &name("refine-which"));
        }
        camera.update(shot, |desk, window, cx| {
            desk.take(paint.clone(), window, cx);
        });
        camera.settle(shot);
    }
    camera.save(shot, &name("refine-list"));
    camera.update(shot, |desk, window, cx| desk.open_shelf(window, cx));
    camera.save(shot, &name("refine-leave"));
    camera.update(shot, Desk::discard);
}
