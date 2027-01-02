//! Saves pictures of the screens to `target/screens/`. Has its own `main`, because drawing needs
//! the main thread on macOS. With a data folder as argument, it shows the projects in there.
//! Each picture is checked: contrast, size of controls, and whether anything is cut off.
//! `SKIP_SCREENS` leaves it out on machines that cannot draw.

mod common;
#[path = "../../core/tests/models/mod.rs"]
mod shapes;
mod sheet;

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use common::core::{
    Card, cell,
    knight::{ARMOUR, BELT, CLOAK, Knight, PACK, on},
    photo_of::{self, Shot as PhotoShot, photo_of_sheet, photo_with_mixes},
    write_mixes,
};
use gpui_kit::{
    App, Entity, ExternalPaths, FileDropEvent, HeadlessAppContext, InputEvent as _, Pixels, Role,
    WindowHandle,
    component::Root,
    platform, point, px, size,
    test::{ElementSnapshot, TestQueryExt as _, TestWindowExt as _},
};
use image::{Rgba, RgbaImage};
use paint_core::{
    colour::Lab,
    effects::{Effect, HowMuch},
    plan::Step,
    project::StepAt,
    projects::Stored,
    replacements::WayKind,
};
use paint_desktop::{
    Desk,
    chrome::Chrome,
    drawing::Press,
    icons::Icons,
    look::foundation::PRESS,
    prepare,
    state::{Choice, Choosing, Mixing, Neutral, Painted, Part as MixPart, Place, Shade, Tool},
    work::{ListFor, PaintId},
};
use serde_json::json;
use sheet::{Part, Sheet};
use tempfile::TempDir;

struct Camera {
    cx: HeadlessAppContext,
    folder: PathBuf,
    faults: Faults,
    checked: usize,
}

const PREVIEWS: [&str; 13] = [
    "overview",
    "front",
    "left",
    "right",
    "loading",
    "damaged",
    "more",
    "add-picture",
    "step-shadow",
    "step-base",
    "step-highlight",
    "step-dry-brush",
    "step-edges",
];

/// How the names of buttons start that show a picture or a colour.
const COLOURED: [&str; 4] = ["effect-mud-", "effect-rust-", "picture-", "colour-of-"];

/// What is wrong in the pictures.
#[derive(Default)]
struct Faults(Vec<String>);

struct Shot {
    window: WindowHandle<Root>,
    desk: Entity<Desk>,
}

impl Camera {
    fn new() -> Self {
        let text = platform::current_platform(true).text_system();
        let mut cx = HeadlessAppContext::with_platform(
            text,
            Arc::new(Icons),
            platform::current_headless_renderer,
        );
        cx.update(prepare);
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/screens");
        fs::create_dir_all(&folder).unwrap();
        Self {
            cx,
            folder,
            faults: Faults::default(),
            checked: 0,
        }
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

    /// Values and elements, before any page is made of them.
    fn sheet(&mut self) {
        let knight = common::knight();
        for part in Part::ALL {
            let (paints, height) = (knight.paints.clone(), px(part.height()));
            let window = self
                .cx
                .open_window(size(px(1440.0), height), |window, cx| {
                    use gpui_kit::AppContext as _;
                    let sheet = cx.new(|cx| Sheet::new(part, paints, window, cx));
                    cx.new(|cx| Root::new(sheet, window, cx))
                })
                .unwrap();
            self.cx.run_until_parked();
            let elements = self.capture(window, part.name(), |_| true);
            for element in elements {
                let end = element.bounds().bottom();
                assert!(end <= height, "{:?} is below {end:?}", element.label());
            }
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
        self.save_with(shot, name, |_| true);
    }

    /// Checks only the elements with these labels.
    fn save_with(&mut self, shot: &Shot, name: &str, is_checked: impl Fn(&str) -> bool) {
        self.settle(shot);
        self.capture(shot.window, name, is_checked);
    }

    fn capture(
        &mut self,
        window: WindowHandle<Root>,
        name: &str,
        is_checked: impl Fn(&str) -> bool,
    ) -> Vec<ElementSnapshot> {
        let picture = self.cx.capture_screenshot(window.into()).unwrap();
        picture
            .save(self.folder.join(format!("{name}.png")))
            .unwrap();
        let read = self.cx.update_window(window.into(), |_, window, _| {
            (window.elements(), window.scale_factor())
        });
        let (mut elements, scale) = read.unwrap();
        elements.retain(|e| is_checked(e.label().unwrap_or_default()));
        self.checked += self.faults.check(name, &picture, &elements, scale);
        elements
    }
}

fn light(Rgba([r, g, b, _]): Rgba<u8>) -> f64 {
    let channel = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

fn contrast(a: Rgba<u8>, b: Rgba<u8>) -> f64 {
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The most frequent colour, and its best contrast to another one.
fn best_contrast(pixels: impl Iterator<Item = Rgba<u8>>) -> f64 {
    let mut count = HashMap::<_, usize>::new();
    for pixel in pixels {
        *count.entry(pixel).or_default() += 1;
    }
    let ground = count.iter().max_by_key(|(_, n)| **n).map(|(p, _)| *p);
    let ground = ground.unwrap_or(Rgba([0; 4]));
    count
        .keys()
        .map(|p| contrast(*p, ground))
        .fold(1.0, f64::max)
}

/// Whether it shows nothing but a picture or a colour.
fn is_preview(element: &ElementSnapshot) -> bool {
    let id = element.path().last().map(ToString::to_string);
    let has_start = |id: &str| COLOURED.iter().any(|start| id.starts_with(start));
    id.is_some_and(|id| has_start(&id) || PREVIEWS.contains(&id.as_str()))
}

impl Faults {
    /// Returns how many elements it could check.
    fn check(
        &mut self,
        name: &str,
        picture: &RgbaImage,
        elements: &[ElementSnapshot],
        scale: f32,
    ) -> usize {
        let (width, height) = picture.dimensions();
        let mut checked = 0;
        // What is scrolled behind the bar at the bottom is hidden.
        let end = px(height as f32 / scale);
        let language = elements.iter().find(|e| e.label() == Some("English"));
        let middle = language.map_or(end, |e| e.bounds().center().y);
        let footer = middle - (end - middle);
        // What is scrolled behind the top bar, which has two rows in a narrow window.
        let in_bar = |e: &&ElementSnapshot| {
            let id = e.path().last().map(ToString::to_string);
            id.is_some_and(|id| id == "back" || id == "shelf")
        };
        let rows: Vec<_> = elements.iter().filter(in_bar).map(|e| e.bounds()).collect();
        let last_row = rows.iter().map(|row| row.bottom());
        let bar = last_row.fold(PRESS, Pixels::max) + px(16.0);
        let is_row = |y: Pixels| {
            let mut rows = rows.iter();
            rows.len() == 0 || rows.any(|row| (row.center().y - y).abs() < px(3.0))
        };
        for element in elements {
            let bounds = element.bounds();
            let label = element.label().unwrap_or_default();
            let mut fault = |what: String| self.0.push(format!("{name}: {label:?} {what}"));
            let [left, top, right, bottom] =
                [bounds.left(), bounds.top(), bounds.right(), bounds.bottom()]
                    .map(|v| (v.as_f32() * scale).round());
            if left < 0.0 || right > width as f32 {
                // Previews scroll sideways.
                if is_preview(element) {
                    continue;
                }
                fault(format!("is outside: {bounds:?}"));
                continue;
            }
            let role = element.role();
            let is_control = role == Some(Role::Button);
            let small = bounds.size.width.min(bounds.size.height).as_f32();
            if is_control && small < PRESS.as_f32() {
                fault(format!("is only {small} points"));
            }
            // What is scrolled away has no pixels.
            let is_below = bounds.top() >= footer && (bounds.center().y - middle).abs() < px(1.0);
            let is_above = bounds.top() < bar;
            let is_hidden = is_above
                && (bounds.bottom() > bar + px(1.0) || !is_row(bounds.center().y))
                || !is_below && bounds.bottom() > footer - px(7.0);
            if is_hidden
                || !element.visible()
                || bottom > height as f32
                || top < 0.0
                || right <= left
                || bottom <= top
            {
                continue;
            }
            let area = |x0: f32, y0: f32, x1: f32, y1: f32| {
                let xs = x0 as u32..x1 as u32;
                (y0 as u32..y1 as u32)
                    .flat_map(move |y| xs.clone().map(move |x| *picture.get_pixel(x, y)))
            };
            // A picture that can be pressed has its own colours.
            let is_picture = is_control && (small > 200.0 || is_preview(element));
            if role == Some(Role::Label) || is_control && !is_picture {
                checked += 1;
                let best = best_contrast(area(left, top, right, bottom));
                if best < 4.5 {
                    fault(format!("has a contrast of {best:.1}"));
                }
            }
            // Text is never clipped, so what does not fit continues outside. A last letter may lean
            // out by less than a point.
            let start = right + scale;
            if role == Some(Role::Label) && start < width as f32 {
                let end = (start + 2.0 * scale).min(width as f32);
                let outside = best_contrast(area(start, top, end, bottom));
                if outside > 2.0 {
                    fault("does not fit".into());
                }
            }
            if role == Some(Role::Image) && label.contains('#') {
                checked += 1;
                let middle = ((top + bottom) / 2.0) as u32;
                let at = |points: f32| *picture.get_pixel((left + points * scale) as u32, middle);
                let (around, edge, inside) = (at(-1.0), at(0.5), at(4.0));
                if contrast(around, inside) < 1.5 && contrast(around, edge) < 3.0 {
                    fault("cannot be seen".into());
                }
            }
        }
        checked
    }
}

/// The knight, with dry brush and edges on the armour.
fn save_with_highlights(knight: &Knight) -> Stored {
    let mut armour = on("front", "armour", ARMOUR);
    armour["steps"] = json!(["shadow", "base", "dry_brush", "edges"]);
    let areas = json!([
        on("front", "cloak", CLOAK),
        armour,
        on("front", "belt", BELT),
        on("back", "pack", PACK),
    ]);
    let request = knight.request(knight.front_and_back(), areas);
    knight.save_as("Knight", &request).unwrap()
}

fn main() {
    if std::env::var_os("SKIP_SCREENS").is_some() {
        println!("The screens are NOT checked, because SKIP_SCREENS is set.");
        return;
    }
    let mut camera = Camera::new();
    let given = std::env::args()
        .skip(1)
        .map(PathBuf::from)
        .find(|p| p.is_dir());
    let knight = common::knight();
    let mut marked = None;
    let data = given.unwrap_or_else(|| {
        let stored = save_with_highlights(&knight);
        let stored = common::mark(&knight, &stored, "cloak");
        common::change(&knight, &stored, |project| {
            let steps = &mut project.areas[1].steps;
            steps[0].optional = true;
        });
        marked = Some(stored.folder());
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
    // One language only, so that several can be checked side by side, or only the "sheet".
    let only = std::env::var("SCREENS_LANGUAGE").ok();
    let is_wanted = |language: &str| only.as_ref().is_none_or(|only| only == language);
    let troubles = Troubles::new();
    for language in ["en", "ru", "en-XA"] {
        if !is_wanted(language) {
            continue;
        }
        for width in [480.0, 700.0, 1100.0, 1440.0] {
            troubles.show(&mut camera, language, width);
            let shot = camera.open(&data, language, width);
            let name = |what: &str| format!("{what}-{language}-{width}");
            camera.update(&shot, |desk, _, _| desk.state.go(Place::Projects));
            camera.save(&shot, &name("projects"));
            let folder = first_project(&mut camera, &shot);
            camera.update(&shot, |desk, window, cx| {
                desk.open_project(&folder, window, cx)
            });
            camera.save(&shot, &name("project"));
            bars(&mut camera, &shot, name);
            camera.update(&shot, |desk, window, cx| desk.choose_area(1, window, cx));
            camera.save(&shot, &name("project-other-area"));
            paint(&mut camera, &shot, name);
            if let Some(marked) = &marked {
                camera.update(&shot, |desk, window, cx| {
                    desk.open_project(marked, window, cx);
                });
                camera.settle(&shot);
                camera.update(&shot, |desk, window, cx| desk.choose_area(1, window, cx));
                camera.save(&shot, &name("steps-optional"));
                camera.update(&shot, |desk, window, cx| {
                    desk.open_project(&folder, window, cx)
                });
            }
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
            camera.update(&shot, |desk, _, cx| desk.add_new(cx));
            camera.save(&shot, &name("shelf-new-missing"));
            camera.update(&shot, |desk, window, cx| {
                desk.search_for("no such paint", window, cx);
            });
            camera.save(&shot, &name("shelf-no-match"));
            refine(&mut camera, &shot, &photo, name);
            swatch_sheet(&mut camera, language, width);
            mixes(&mut camera, language, width);
            begin(&mut camera, language, width);
            correct(&mut camera, language, width);
            choose(&mut camera, language, width);
            effects(&mut camera, language, width);
            buy(&mut camera, language, width);
            mix_any(&mut camera, language, width);
            metallics(&mut camera, language, width);
            recipes(&mut camera, language, width);
            no_close_paint(&mut camera, language, width);
            model(&mut camera, language, width);
        }
    }
    outline_on_greys(&mut camera);
    if is_wanted("en") || is_wanted("sheet") {
        camera.sheet();
    }
    let faults = camera.faults.0;
    let is_sheet = only.as_deref() == Some("sheet");
    let least = if is_sheet { 100 } else { 1000 };
    assert!(camera.checked > least, "only {} checked", camera.checked);
    assert!(
        faults.is_empty(),
        "{} faults:\n{}",
        faults.len(),
        faults.join("\n")
    );
}

/// Folders without data, and with files that cannot be read.
struct Troubles {
    empty: TempDir,
    projects: Knight,
    /// The project that can be opened.
    whole: String,
    shelf: Knight,
}

impl Troubles {
    fn new() -> Self {
        let (projects, shelf) = (common::knight(), common::knight());
        let whole = projects.save().folder();
        let broken = projects.save_simple("Dragon").folder();
        let folder = projects.projects();
        let file = folder.join(broken).join("project.json");
        fs::write(file, "{ not json").unwrap();
        // One picture is missing.
        let pictures = folder.join(&whole).join("pictures");
        let picture = fs::read_dir(pictures).unwrap().next().unwrap().unwrap();
        fs::remove_file(picture.path()).unwrap();
        fs::write(common::data(&shelf).join("shelf.json"), "{ not json").unwrap();
        Self {
            empty: tempfile::tempdir().unwrap(),
            projects,
            whole,
            shelf,
        }
    }

    fn show(&self, camera: &mut Camera, language: &str, width: f32) {
        let name = |what: &str| format!("{what}-{language}-{width}");
        let shot = camera.open(self.empty.path(), language, width);
        camera.save(&shot, &name("empty-projects"));
        camera.update(&shot, |desk, window, cx| desk.open_shelf(window, cx));
        camera.save(&shot, &name("empty-shelf"));

        let data = common::data(&self.projects);
        let shot = camera.open(&data, language, width);
        camera.update(&shot, |desk, _, _| desk.state.go(Place::Projects));
        camera.save(&shot, &name("damaged-project"));
        camera.update(&shot, |desk, window, cx| {
            desk.open_project(&self.whole, window, cx)
        });
        camera.save(&shot, &name("missing-picture"));

        let shot = camera.open(&common::data(&self.shelf), language, width);
        camera.update(&shot, |desk, window, cx| desk.open_shelf(window, cx));
        camera.save(&shot, &name("damaged-shelf"));
    }
}

fn drag(camera: &mut Camera, shot: &Shot, event: FileDropEvent) {
    let sent = camera
        .cx
        .update_window(shot.window.into(), |_, window, cx| {
            window.dispatch_event(event.to_platform_input(), cx);
        });
    sent.unwrap();
    camera.cx.run_until_parked();
}

/// The bar with the buttons of each system, and the message for files over the window.
fn bars(camera: &mut Camera, shot: &Shot, name: impl Fn(&str) -> String) {
    for (chrome, what) in [(Chrome::Mac, "bar-mac"), (Chrome::Windows, "bar-windows")] {
        camera.update(shot, |desk, _, cx| {
            desk.chrome = chrome;
            cx.notify();
        });
        camera.save(shot, &name(what));
    }
    let position = point(px(240.0), px(400.0));
    let files = ["front.png", "back.png"].map(PathBuf::from);
    let paths = ExternalPaths(files.into_iter().collect());
    drag(camera, shot, FileDropEvent::Entered { position, paths });
    drag(camera, shot, FileDropEvent::Pending { position });
    let desk = shot.desk.clone();
    let message = camera.cx.update(|cx| {
        let words = &desk.read(cx).words;
        words.with("drop-pictures", [("count", 2.into())])
    });
    // The rest is dimmed.
    let checked = camera.checked;
    camera.save_with(shot, &name("dragged"), |label| label == message);
    assert!(camera.checked > checked, "{message} is not shown");
    drag(camera, shot, FileDropEvent::Exited);
    drag(camera, shot, FileDropEvent::Ended);
    camera.update(shot, |desk, _, cx| {
        desk.chrome = Chrome::own();
        cx.notify();
    });
}

fn first_project(camera: &mut Camera, shot: &Shot) -> String {
    let desk = shot.desk.clone();
    camera.cx.update(|cx| {
        let list = desk.read(cx).state.list.as_ref().unwrap();
        list.as_ref().unwrap().projects[0].folder()
    })
}

/// Changes the colour of the chosen area, without saving it.
fn paint(camera: &mut Camera, shot: &Shot, name: impl Fn(&str) -> String) {
    camera.update(shot, |desk, window, cx| {
        let open = desk.state.open.as_ref().unwrap();
        let area = open.areas()[open.chosen()].name().to_owned();
        desk.outline(Some(&area), window, cx);
    });
    camera.settle(shot);
    camera.save(shot, &name("paint"));
    camera.update(shot, |desk, window, cx| {
        let vendor = "Vallejo".into();
        let code = "72.021".into();
        desk.take(PaintId { vendor, code }, window, cx);
    });
    camera.settle(shot);
    camera.save(shot, &name("paint-new-colour"));
    camera.update(shot, |desk, window, cx| {
        desk.choose_colour(Some(Choosing::Mix), window, cx);
    });
    camera.settle(shot);
    camera.save(shot, &name("paint-mix"));
    camera.update(shot, |desk, window, cx| {
        desk.choose_colour(None, window, cx);
        desk.go_back(window, cx);
    });
    camera.settle(shot);
}

/// Starts a project, and outlines its first areas.
fn begin(camera: &mut Camera, language: &str, width: f32) {
    let name = |what: &str| format!("{what}-{language}-{width}");
    let knight = common::knight();
    let shot = camera.open(&common::data(&knight), language, width);
    camera.settle(&shot);
    camera.update(&shot, Desk::start_project);
    camera.save(&shot, &name("create"));
    camera.update(&shot, Desk::create_project);
    camera.save(&shot, &name("create-missing"));
    for file in ["front.png", "back.png"] {
        camera.update(&shot, |desk, _, cx| {
            desk.take_picture(knight.file(file), cx)
        });
        camera.settle(&shot);
    }
    camera.update(&shot, |desk, window, cx| {
        desk.name_project("Knight", window, cx)
    });
    camera.save(&shot, &name("create-ready"));
    camera.update(&shot, Desk::create_project);
    camera.save(&shot, &name("outline"));
    camera.update(&shot, Desk::save_area);
    camera.save(&shot, &name("outline-missing"));
    camera.update(&shot, |desk, window, cx| {
        for at in [[0.2, 0.3], [0.3, 0.6]] {
            desk.press_canvas(at, Press::Click, window, cx);
        }
        desk.choose_tool(Tool::Draw, cx);
        for at in [[0.6, 0.2], [0.8, 0.3]] {
            desk.press_canvas(at, Press::Click, window, cx);
        }
        desk.name_area("cloak", window, cx);
    });
    camera.save(&shot, &name("outline-marked"));
    let picture = |camera: &mut Camera, at: usize| {
        let desk = shot.desk.clone();
        camera.cx.update(|cx| {
            let open = desk.read(cx).state.open.as_ref().unwrap();
            open.loaded.as_ref().unwrap().stored.project.pictures[at]
                .id
                .clone()
        })
    };
    let back = picture(camera, 1);
    camera.update(&shot, |desk, window, cx| {
        desk.choose_colour(Some(Choosing::Point(back)), window, cx);
    });
    camera.save(&shot, &name("outline-point"));
    camera.update(&shot, |desk, window, cx| {
        desk.choose_colour(Some(Choosing::Paint), window, cx);
    });
    camera.save(&shot, &name("outline-paint"));
    camera.update(&shot, |desk, window, cx| {
        let paint = PaintId {
            vendor: "Vallejo".into(),
            code: "72.021".into(),
        };
        desk.take(paint, window, cx);
        desk.enlarge(true, cx);
    });
    camera.save(&shot, &name("outline-larger"));
    camera.update(&shot, Desk::save_area);
    camera.save(&shot, &name("first-area"));
}

/// The line of an outline differs from white, middle grey and black by at least 3 to 1.
fn outline_on_greys(camera: &mut Camera) {
    const GREYS: [u8; 3] = [255, 119, 0];
    let knight = common::knight();
    let file = knight.file("greys.png");
    let greys =
        image::RgbImage::from_fn(300, 300, |x, _| image::Rgb([GREYS[(x / 100) as usize]; 3]));
    greys.save(&file).unwrap();
    let shot = camera.open(&common::data(&knight), "en", 1440.0);
    camera.settle(&shot);
    camera.update(&shot, Desk::start_project);
    camera.update(&shot, |desk, _, cx| desk.take_picture(file, cx));
    camera.settle(&shot);
    camera.update(&shot, |desk, window, cx| {
        desk.name_project("Greys", window, cx)
    });
    camera.update(&shot, Desk::create_project);
    camera.settle(&shot);
    camera.update(&shot, |desk, window, cx| {
        desk.choose_tool(Tool::Draw, cx);
        for at in [[0.05, 0.2], [0.95, 0.2], [0.95, 0.8], [0.05, 0.8]] {
            desk.press_canvas(at, Press::Space, window, cx);
        }
        desk.press_canvas([0.05, 0.8], Press::Enter, window, cx);
    });
    camera.save(&shot, "outline-greys");
    let picture = camera.cx.capture_screenshot(shot.window.into()).unwrap();
    let read = camera.cx.update_window(shot.window.into(), |_, window, _| {
        (window.find("canvas").bounds(), window.scale_factor())
    });
    let (mut space, scale) = read.unwrap();
    let room = |desk: &Desk, _: &App| desk.view.room.get();
    space.size.height -= shot.desk.read_with(&camera.cx, room);
    let side = space.size.width.min(space.size.height).as_f32();
    let on = |x: f32, y: f32| {
        let at = |middle: Pixels, part: f32| (middle.as_f32() + side * (part - 0.5)) * scale;
        (
            at(space.center().x, x) as u32,
            at(space.center().y, y) as u32,
        )
    };
    for (index, grey) in GREYS.into_iter().enumerate() {
        let left = index as f32 / 3.0;
        for line in [0.2, 0.8] {
            let (from, to) = (on(left + 0.1, line - 0.05), on(left + 0.23, line + 0.05));
            let part = || (from.0..to.0).flat_map(|x| (from.1..to.1).map(move |y| (x, y)));
            let pixels = part().map(|(x, y)| *picture.get_pixel(x, y));
            let best = best_contrast(pixels);
            assert!(best >= 3.0, "outline on {grey}: {best}");
        }
    }
}

/// Changes a saved project.
fn correct(camera: &mut Camera, language: &str, width: f32) {
    let name = |what: &str| format!("{what}-{language}-{width}");
    let knight = common::knight();
    let folder = save_with_highlights(&knight).folder();
    let shot = camera.open(&common::data(&knight), language, width);
    camera.settle(&shot);
    camera.update(&shot, |desk, window, cx| {
        desk.open_project(&folder, window, cx)
    });
    camera.settle(&shot);
    camera.update(&shot, |desk, window, cx| {
        desk.write_note("cloak", window, cx);
    });
    camera.settle(&shot);
    camera.save(&shot, &name("note"));
    camera.update(&shot, |desk, window, cx| {
        desk.outline(Some("armour"), window, cx)
    });
    camera.settle(&shot);
    camera.save(&shot, &name("edit-area"));
    camera.update(&shot, |desk, window, cx| {
        let own = desk.state.outlining().unwrap();
        if !desk.chosen_steps(own).contains(&Step::Edges) {
            desk.switch_step(Step::Edges, cx);
        }
        desk.brush_highlight(Some(Step::Edges), window, cx);
        for at in [[0.6, 0.3], [0.65, 0.35], [0.7, 0.4]] {
            desk.press_canvas(at, Press::Click, window, cx);
        }
    });
    camera.save(&shot, &name("edit-area-places"));
    camera.update(&shot, |desk, window, cx| {
        desk.brush_highlight(None, window, cx)
    });
    camera.update(&shot, |desk, window, cx| desk.go_back(window, cx));
    for (shade, what) in [
        (Shade::Painted, "painted-picture"),
        (Shade::Original, "original-picture"),
        (Shade::Grey, "grey-picture"),
        (Shade::Planned, "grey-plan"),
    ] {
        camera.update(&shot, |desk, _, cx| desk.choose_shade(shade, cx));
        camera.settle(&shot);
        camera.save(&shot, &name(what));
    }
    camera.update(&shot, Desk::pick_overview);
    camera.settle(&shot);
    camera.save(&shot, &name("overview-grey"));
    camera.update(&shot, |desk, _, cx| desk.choose_shade(Shade::Painted, cx));
    camera.settle(&shot);
    camera.save(&shot, &name("overview"));
    camera.update(&shot, Desk::open_settings);
    camera.settle(&shot);
    camera.save(&shot, &name("settings"));
    camera.update(&shot, |desk, window, cx| {
        let picture = desk.state.open.as_ref().unwrap().pictures()[0].clone();
        desk.remove_picture(&picture, cx);
        desk.rename_picture(&picture.id, window, cx);
    });
    camera.save(&shot, &name("settings-picture"));
    camera.update(&shot, |desk, window, cx| {
        desk.delete_project(false, window, cx)
    });
    camera.save(&shot, &name("settings-delete"));
}

fn choose(camera: &mut Camera, language: &str, width: f32) {
    let name = |what: &str| format!("{what}-{language}-{width}");
    let knight = common::knight();
    let folder = knight.save().folder();
    let shot = camera.open(&common::data(&knight), language, width);
    camera.settle(&shot);
    camera.update(&shot, |desk, window, cx| {
        desk.open_project(&folder, window, cx)
    });
    camera.settle(&shot);
    camera.update(&shot, |desk, window, cx| {
        desk.open_step(StepAt::area("cloak", Step::Base), window, cx)
    });
    camera.settle(&shot);
    camera.save(&shot, &name("step"));
    camera.update(&shot, |desk, window, cx| {
        let picture = desk.state.open.as_ref().unwrap().pictures()[0].id.clone();
        desk.choose_step_colour(Some(Choosing::Point(picture)), window, cx);
    });
    camera.settle(&shot);
    camera.save(&shot, &name("step-point"));
    camera.update(&shot, |desk, window, cx| {
        desk.choose_step_colour(Some(Choosing::Paint), window, cx);
    });
    camera.save(&shot, &name("step-paint"));
    camera.update(&shot, |desk, window, cx| {
        desk.choose_step_colour(None, window, cx);
        desk.start_mixing(window, cx);
    });
    camera.save(&shot, &name("mixing"));
}

/// Effects to add, one that is being brushed on, and a project with two.
fn effects(camera: &mut Camera, language: &str, width: f32) {
    let name = |what: &str| format!("{what}-{language}-{width}");
    let knight = common::knight();
    let mut areas = [on("front", "cloak", CLOAK), on("front", "armour", ARMOUR)];
    areas[0]["material"] = "cloth".into();
    areas[1]["material"] = "metal".into();
    let folder = common::save_areas(&knight, "Knight", json!(areas)).folder();
    let shot = camera.open(&common::data(&knight), language, width);
    camera.settle(&shot);
    camera.update(&shot, |desk, window, cx| {
        desk.open_project(&folder, window, cx)
    });
    camera.settle(&shot);
    camera.update(&shot, |desk, window, cx| {
        desk.choose_effect(true, window, cx)
    });
    camera.settle(&shot);
    camera.save(&shot, &name("effects-add"));
    camera.update(&shot, |desk, window, cx| {
        desk.open_effect(Effect::Glaze, window, cx)
    });
    camera.settle(&shot);
    camera.save(&shot, &name("effect-new"));
    for effect in [Effect::Mud, Effect::Rust] {
        camera.update(&shot, |desk, window, cx| {
            desk.open_effect(effect, window, cx)
        });
        camera.update(&shot, |desk, _, cx| {
            let own = desk.state.brushing_mut().unwrap();
            own.stroke(&[[0.2, 0.8], [0.9, 0.5]], 0.12);
            own.step = Some(own.effect.steps()[0]);
            own.area = Some("armour".into());
            desk.choose_amount(HowMuch::Lot, cx);
        });
        camera.settle(&shot);
        camera.save(&shot, &name(&format!("effect-{}", effect.name())));
        camera.update(&shot, Desk::save_effect);
        camera.settle(&shot);
    }
    camera.save(&shot, &name("effects"));
    camera.update(&shot, Desk::pick_overview);
    camera.settle(&shot);
    camera.save(&shot, &name("effects-overview"));
}

/// Takes pictures of a model for a new project. `PAINT_HELPER_MODEL` may name the folder of one.
fn model(camera: &mut Camera, language: &str, width: f32) {
    let name = |what: &str| format!("{what}-{language}-{width}");
    let knight = common::knight();
    let own = shapes::folder_with(&shapes::box_with_belt());
    fs::write(own.path().join("broken.stl"), "nothing").unwrap();
    let given = std::env::var_os("PAINT_HELPER_MODEL").map(PathBuf::from);
    let folder = given.unwrap_or_else(|| own.path().to_owned());
    let shot = camera.open(&common::data(&knight), language, width);
    camera.settle(&shot);
    camera.update(&shot, Desk::start_project);
    camera.update(&shot, |desk, window, cx| {
        desk.name_project("Vader", window, cx)
    });
    camera.update(&shot, Desk::open_model);
    let gone = folder.join("gone");
    camera.update(&shot, |desk, _, cx| desk.read_model(gone, None, cx));
    camera.save(&shot, &name("model-choice"));
    camera.update(&shot, |desk, _, cx| desk.read_model(folder, None, cx));
    camera.save(&shot, &name("model"));
    camera.update(&shot, Desk::take_view);
    camera.settle(&shot);
    camera.update(&shot, |desk, _, cx| {
        desk.change_view(cx, |view| {
            view.view.part_colours = true;
            view.hide(0, true);
            view.turn([30.0, 15.0]);
            view.enlarge(1.5, [0.5, 0.5]);
        });
    });
    camera.settle(&shot);
    camera.update(&shot, Desk::take_view);
    camera.settle(&shot);
    camera.update(&shot, Desk::take_view);
    camera.save(&shot, &name("model-taken"));
    camera.update(&shot, Desk::go_back);
    camera.save(&shot, &name("model-outline"));
    // Until the picture is prepared, marks wait.
    camera.settle(&shot);
    camera.update(&shot, |desk, window, cx| {
        desk.press_canvas([0.5, 0.54], Press::Click, window, cx);
        desk.name_area("belt", window, cx);
    });
    camera.settle(&shot);
    camera.save(&shot, &name("model-outlined"));
    camera.update(&shot, |desk, window, cx| {
        desk.choose_colour(Some(Choosing::Point(String::new())), window, cx);
    });
    camera.save(&shot, &name("model-no-colours"));
}

/// Mixes any colour, and corrects a paint.
fn mix_any(camera: &mut Camera, language: &str, width: f32) {
    let name = |what: &str| format!("{what}-{language}-{width}");
    let knight = common::knight();
    let shot = camera.open(&common::data(&knight), language, width);
    camera.settle(&shot);
    camera.update(&shot, Desk::open_shelf);
    camera.update(&shot, Desk::mix_colour);
    camera.save(&shot, &name("colour"));
    camera.update(&shot, Desk::want_code);
    camera.save(&shot, &name("colour-invalid"));
    let blue = PaintId {
        vendor: "Vallejo".into(),
        code: "72.022".into(),
    };
    camera.update(&shot, |desk, window, cx| {
        desk.pick_colour_paint(true, window, cx);
    });
    camera.save(&shot, &name("colour-paint"));
    camera.update(&shot, |desk, window, cx| desk.take(blue, window, cx));
    camera.save(&shot, &name("colour-recipes"));
    camera.update(&shot, |desk, _, cx| {
        desk.take_picture(knight.file("front.png"), cx);
    });
    camera.settle(&shot);
    camera.update(&shot, |desk, window, cx| {
        desk.want_point([0.25, 0.5], window, cx);
    });
    camera.save(&shot, &name("colour-picture"));
    camera.update(&shot, |desk, window, cx| desk.mix_any(None, window, cx));
    camera.save(&shot, &name("colour-mixing"));
    camera.update(&shot, Desk::open_shelf);
    camera.update(&shot, |desk, window, cx| {
        let own = PaintId {
            vendor: "Vallejo".into(),
            code: "72.021".into(),
        };
        desk.open_paint(own, cx);
        desk.correct_paint(window, cx);
    });
    camera.save(&shot, &name("correct-paint"));
}

fn buy(camera: &mut Camera, language: &str, width: f32) {
    let name = |what: &str| format!("{what}-{language}-{width}");
    let knight = common::knight();
    let folder = knight.save().folder();
    let axe = serde_json::json!([{ "name": "axe", "paint": { "code": "72.056" } }]);
    common::save_areas(&knight, "Orc", axe);
    common::take_off(&knight, "72.001");
    let shot = camera.open(&common::data(&knight), language, width);
    camera.settle(&shot);
    camera.update(&shot, |desk, window, cx| {
        desk.open_project(&folder, window, cx)
    });
    camera.settle(&shot);
    camera.save(&shot, &name("shelf-changed"));
    camera.update(&shot, Desk::open_shopping);
    camera.update(&shot, |desk, _, cx| desk.list_for(ListFor::All, cx));
    camera.settle(&shot);
    camera.update(&shot, |desk, _, cx| desk.copy_list(cx));
    camera.save(&shot, &name("shopping"));
    sold_out(camera, language, width);
}

/// A paint that cannot be got, with all three ways without it: in the list, at its step and on its
/// own page.
fn sold_out(camera: &mut Camera, language: &str, width: f32) {
    let name = |what: &str| format!("{what}-{language}-{width}");
    let mut knight = common::knight();
    let (id, stored) = common::sold_out(&mut knight);
    let folder = stored.folder();
    let shot = camera.open(&common::data(&knight), language, width);
    camera.settle(&shot);
    camera.update(&shot, Desk::open_shopping);
    camera.settle(&shot);
    camera.update(&shot, |desk, _, cx| {
        desk.cannot_get(id.clone(), ListFor::All, true, cx);
    });
    camera.settle(&shot);
    camera.save(&shot, &name("ways"));
    camera.update(&shot, |desk, _, cx| desk.take_way(WayKind::Mix, cx));
    camera.settle(&shot);
    camera.save(&shot, &name("way-taken"));
    camera.update(&shot, |desk, _, cx| desk.take_way_back(cx));
    camera.settle(&shot);
    camera.update(&shot, |desk, window, cx| {
        desk.open_project(&folder, window, cx)
    });
    camera.settle(&shot);
    camera.update(&shot, |desk, window, cx| {
        desk.open_step(StepAt::area("ring", Step::Base), window, cx);
    });
    camera.settle(&shot);
    camera.save(&shot, &name("step-sold-out"));
    camera.update(&shot, Desk::open_shelf);
    camera.update(&shot, |desk, _, cx| desk.open_paint(id, cx));
    camera.settle(&shot);
    camera.save(&shot, &name("paint-sold-out"));
}

/// A colour that nothing owned comes close to, with what is to be bought for it.
fn no_close_paint(camera: &mut Camera, language: &str, width: f32) {
    let name = |what: &str| format!("{what}-{language}-{width}");
    let mut knight = common::knight();
    common::own(&knight, &common::core::PAINTER);
    let store = common::core::store_in(&common::data(&knight));
    knight.paints = store.paints().unwrap();
    let area = |name: &str, colour: &str| {
        serde_json::json!({
            "name": name, "steps": ["base"], "colours": { "base": colour },
        })
    };
    let areas = serde_json::json!([area("ring", "#130747"), area("gem", "#00FF40")]);
    let folder = common::save_areas(&knight, "Orc", areas).folder();
    let shot = camera.open(&common::data(&knight), language, width);
    camera.settle(&shot);
    camera.update(&shot, |desk, window, cx| {
        desk.open_project(&folder, window, cx)
    });
    camera.settle(&shot);
    camera.save(&shot, &name("project-far"));
    for (area, what) in [("ring", "step-far"), ("gem", "step-far-mix")] {
        camera.update(&shot, |desk, window, cx| {
            desk.open_step(StepAt::area(area, Step::Base), window, cx);
        });
        camera.settle(&shot);
        camera.save(&shot, &name(what));
        camera.update(&shot, |desk, _, cx| {
            desk.step_page.scroll_to_bottom();
            cx.notify();
        });
        camera.save(&shot, &name(&format!("{what}-below")));
    }
    camera.update(&shot, |desk, _, cx| desk.wait_for_closer(0, cx));
    camera.settle(&shot);
    camera.save(&shot, &name("step-waits"));
    camera.update(&shot, Desk::open_shelf);
    camera.settle(&shot);
    camera.save(&shot, &name("shelf-worth"));
    camera.update(&shot, Desk::mix_colour);
    camera.update(&shot, |desk, window, cx| {
        let code = desk.colour_code.clone();
        code.update(cx, |input, cx| input.set_value("#130747", window, cx));
        desk.want_code(window, cx);
    });
    camera.settle(&shot);
    camera.save(&shot, &name("colour-far"));
}

/// Paints that are more than a colour: on the shelf, estimated, measured, in the catalogue, and as
/// a replacement.
fn metallics(camera: &mut Camera, language: &str, width: f32) {
    let name = |what: &str| format!("{what}-{language}-{width}");
    let mut knight = common::knight();
    common::own(&knight, &common::core::METALLICS);
    let store = common::core::store_in(&common::data(&knight));
    knight.paints = store.paints().unwrap();
    let id = |code: &str| PaintId {
        vendor: "Vallejo".into(),
        code: code.into(),
    };
    let change = paint_core::shelf::PaintChange {
        measured_colour: Some(Some(paint_core::colour::Colour::Hex("#8A4A2C".into()))),
        ..Default::default()
    };
    store.update(&id("72.059").to_ref(), change).unwrap();
    let areas = serde_json::json!([{ "name": "axe", "paint": { "code": "72.055" } }]);
    let folder = common::save_areas(&knight, "Orc", areas).folder();
    let shot = camera.open(&common::data(&knight), language, width);
    camera.settle(&shot);
    camera.update(&shot, Desk::open_shelf);
    camera.update(&shot, |desk, window, cx| {
        desk.search_for("metallic", window, cx)
    });
    camera.settle(&shot);
    camera.save(&shot, &name("metallics"));
    for (code, what) in [
        ("72.056", "metallic-estimated"),
        ("72.059", "metallic-measured"),
    ] {
        camera.update(&shot, |desk, _, cx| desk.open_paint(id(code), cx));
        camera.settle(&shot);
        camera.save(&shot, &name(what));
    }
    camera.update(&shot, |desk, window, cx| {
        desk.search_for("effect", window, cx)
    });
    camera.settle(&shot);
    camera.save(&shot, &name("effect-paints"));
    camera.update(&shot, |desk, window, cx| {
        desk.open_project(&folder, window, cx)
    });
    camera.settle(&shot);
    camera.save(&shot, &name("project-metallic"));
}

/// A step with as many recipes as there can be.
fn recipes(camera: &mut Camera, language: &str, width: f32) {
    let mut knight = common::knight();
    common::own(&knight, &common::core::PAINTER);
    let store = common::core::store_in(&common::data(&knight));
    knight.paints = store.paints().unwrap();
    let colours = [
        "#7A5A3C", "#5B6B3A", "#8C8C7A", "#A86E50", "#4A5E70", "#90784A",
    ];
    let found = colours.iter().enumerate().find_map(|(n, colour)| {
        let areas = serde_json::json!([{ "name": "ring", "colours": { "base": colour } }]);
        let stored = common::save_areas(&knight, &format!("Orc {n}"), areas);
        let step = &stored.project.areas[0].steps;
        let base = step.iter().find(|s| s.step == Step::Base)?;
        (base.alternatives.len() == 3).then_some(stored)
    });
    let folder = found.expect("four recipes").folder();
    let shot = camera.open(&common::data(&knight), language, width);
    camera.settle(&shot);
    camera.update(&shot, |desk, window, cx| {
        desk.open_project(&folder, window, cx)
    });
    camera.settle(&shot);
    camera.update(&shot, |desk, window, cx| {
        desk.open_step(StepAt::area("ring", Step::Base), window, cx);
    });
    camera.settle(&shot);
    camera.save(&shot, &format!("step-recipes-{language}-{width}"));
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

/// The page to print, and a photo of it with a box that the user has to say something about.
fn swatch_sheet(camera: &mut Camera, language: &str, width: f32) {
    let name = |what: &str| format!("{what}-{language}-{width}");
    let knight = common::knight();
    common::own(&knight, &["72.021", "72.010", "72.051", "72.001", "74.601"]);
    let data = common::data(&knight);
    let boxes = [
        ("72.021", Some([40, 60, 150])),
        ("72.010", Some([170, 40, 45])),
        ("72.051", None),
        ("72.001", None),
    ];
    let photo = photo_of_sheet(&boxes, &PhotoShot::new(4));
    let photo = photo_of::save(&photo, &data, "sheet.jpg");
    let shot = camera.open(&data, language, width);
    camera.update(&shot, |desk, window, cx| desk.open_shelf(window, cx));
    camera.settle(&shot);
    camera.update(&shot, Desk::open_sheet);
    camera.settle(&shot);
    camera.save(&shot, &name("swatch-sheet"));
    camera.update(&shot, |desk, window, cx| {
        desk.start_refining(None, window, cx);
        desk.open_photo(photo, cx);
    });
    camera.settle(&shot);
    camera.save(&shot, &name("refine-sheet"));
}

/// Measuring a mix, a sheet with mixes and its photo, and what the mixes taught.
fn mixes(camera: &mut Camera, language: &str, width: f32) {
    let name = |what: &str| format!("{what}-{language}-{width}");
    let knight = common::knight();
    knight.save();
    common::own(&knight, &["74.601"]);
    let data = common::data(&knight);
    let card = Card::new()
        .patch(cell(0, 0), [128; 3])
        .patch(cell(2, 1), [60, 80, 120])
        .patch(cell(3, 1), [150, 40, 40]);
    let card = card.save(&data, "mix.png");
    let sheet = photo_with_mixes(
        &[("72.021", Some([40, 60, 150]))],
        &[
            (&[("72.021", 2), ("72.001", 1)], Some([90, 120, 180])),
            (&[("72.021", 1), ("72.051", 2), ("72.001", 1)], None),
        ],
        &PhotoShot::new(4),
    );
    let sheet = photo_of::save(&sheet, &data, "sheet.jpg");
    let own = |code: &str, drops: u8| MixPart {
        paint: PaintId {
            vendor: "Vallejo".into(),
            code: code.into(),
        },
        drops,
    };
    let parts = vec![own("72.021", 2), own("72.001", 1)];

    let shot = camera.open(&data, language, width);
    camera.update(&shot, |desk, window, cx| desk.open_shelf(window, cx));
    camera.settle(&shot);
    camera.update(&shot, Desk::open_sheet);
    camera.settle(&shot);
    camera.save(&shot, &name("mix-on-sheet"));
    camera.update(&shot, |desk, window, cx| {
        desk.start_refining(None, window, cx);
        desk.open_photo(card, cx);
    });
    camera.settle(&shot);
    camera.update(&shot, |desk, window, cx| {
        let photo = desk.state.refine.as_mut().unwrap().photo.as_mut().unwrap();
        photo.choice = Choice::Is(Neutral::Grey);
        let middle = |[l, t, r, b]: [f64; 4]| [(l + r) / 2.0, (t + b) / 2.0];
        desk.press_photo(middle(cell(0, 0)), window, cx);
        desk.press_photo(middle(cell(2, 1)), window, cx);
        desk.choose_mix(window, cx);
    });
    camera.save(&shot, &name("mix-which"));
    camera.update(&shot, |desk, window, cx| {
        let mixing = Mixing::new(parts.clone());
        desk.choose_painted(Painted::OtherMix(mixing), window, cx);
    });
    camera.save(&shot, &name("mix-other"));
    camera.update(&shot, |desk, window, cx| desk.take_mix(parts, window, cx));
    camera.save(&shot, &name("mix-measured"));
    camera.update(&shot, |desk, window, cx| {
        desk.start_refining(None, window, cx);
        desk.open_photo(sheet, cx);
    });
    camera.save(&shot, &name("mix-sheet-photo"));

    write_mixes(
        &data,
        &[
            (
                vec![("72.021", 1), ("72.001", 1)],
                Lab::new(40.0, 8.0, -45.0),
            ),
            (
                vec![("72.021", 1), ("72.001", 3)],
                Lab::new(58.0, 2.0, -36.0),
            ),
            (
                vec![("72.021", 1), ("72.001", 2), ("72.051", 1)],
                Lab::new(60.0, -50.0, 40.0),
            ),
        ],
    );
    let shot = camera.open(&data, language, width);
    camera.update(&shot, |desk, window, cx| {
        desk.open_shelf(window, cx);
    });
    camera.settle(&shot);
    camera.update(&shot, |desk, _, cx| {
        let (vendor, code) = ("Vallejo".into(), "72.021".into());
        desk.open_paint(PaintId { vendor, code }, cx);
    });
    let start = Instant::now();
    let desk = shot.desk.clone();
    while camera
        .cx
        .update(|cx| desk.read(cx).state.mixes_of_paint().is_empty())
    {
        assert!(start.elapsed() < Duration::from_secs(20), "no mixes");
        camera.update(&shot, Desk::receive_all);
        thread::sleep(Duration::from_millis(10));
    }
    camera.save(&shot, &name("mix-taught"));
    camera.update(&shot, |desk, window, cx| {
        desk.correct_photo("mixes.jpg".into(), window, cx);
    });
    camera.save(&shot, &name("mix-correct"));
}
