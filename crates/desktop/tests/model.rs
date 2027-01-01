//! A 3D model is turned, and pictures are taken of it.

mod common;
#[path = "../../core/tests/models/mod.rs"]
mod shapes;

use std::{fs, path::Path};

use common::{core::knight::Knight, *};
use gpui_kit::{ScrollDelta, TestAppContext, point, px, test::TestWindowExt as _};
use paint_core::{
    model::{ModelView, Side},
    project::StepAt,
    projects::Stored,
    stl::Direction,
};
use paint_desktop::state::{OpenedModel, Place, TakeBack};
use shapes::{box_with_belt, cube_on_plate, folder_with, for_printing, standing, write};
use tempfile::TempDir;

fn place(screen: &Screen, cx: &TestAppContext) -> Place {
    screen.desk.read_with(cx, |desk, _| desk.state.place)
}

fn opened<T>(screen: &Screen, cx: &TestAppContext, read: impl FnOnce(&OpenedModel) -> T) -> T {
    screen.desk.read_with(cx, |desk, _| {
        read(desk.state.model.as_ref().unwrap().opened().unwrap())
    })
}

fn turn(screen: &Screen, cx: &TestAppContext) -> [f64; 2] {
    opened(screen, cx, |o| o.view.turn)
}

fn taken(screen: &Screen, cx: &TestAppContext) -> Vec<String> {
    screen.desk.read_with(cx, |desk, _| {
        let taken = &desk.state.model.as_ref().unwrap().taken;
        taken.iter().map(|t| t.label.clone()).collect()
    })
}

fn saved(knight: &Knight) -> Vec<Stored> {
    knight.store.list().unwrap().projects
}

fn labels(stored: &Stored) -> Vec<&str> {
    let pictures = stored.project.pictures.iter();
    pictures.map(|p| p.label.as_str()).collect()
}

fn views(stored: &Stored) -> Vec<&ModelView> {
    let pictures = stored.project.pictures.iter();
    pictures.filter_map(|p| p.model.as_ref()).collect()
}

/// Opens the model from a new project.
fn begin(cx: &mut TestAppContext, knight: &Knight, folder: &Path) -> Screen {
    let screen = start(cx, &data(knight));
    screen.settle(cx);
    screen.click(cx, "new-project");
    screen.input(cx, "Vader");
    screen.click(cx, "from-model");
    screen.choose_files(cx, "choose-folder", &[folder.to_owned()]);
    screen
}

fn take(cx: &mut TestAppContext, screen: &Screen) {
    screen.click(cx, "take-picture");
    screen.settle(cx);
}

/// A project with a picture of the front of this model.
fn project(cx: &mut TestAppContext, knight: &Knight, folder: &TempDir) -> Screen {
    let screen = begin(cx, knight, folder.path());
    take(cx, &screen);
    screen
}

#[gpui_kit::test]
fn a_project_starts_with_the_sides_of_a_model(cx: &mut TestAppContext) {
    let knight = knight();
    let folder = folder_with(&box_with_belt());
    let screen = begin(cx, &knight, folder.path());
    screen.sees(cx, &["3D model", "Parts: 3 of 3 shown"]);
    assert!(screen.is_current(cx, "side-front"));
    assert_eq!(saved(&knight).len(), 0);
    screen.sees_not(cx, &["Done", "Undo"]);

    take(cx, &screen);
    assert_eq!(place(&screen, cx), Place::Model);
    screen.sees(cx, &["Pictures you took", "Front", "Undo", "Done"]);
    screen.click(cx, "side-back");
    screen.settle(cx);
    take(cx, &screen);
    assert_eq!(taken(&screen, cx), ["Front", "Back"]);
    let projects = saved(&knight);
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].project.name, "Vader");
    assert_eq!(labels(&projects[0]), ["Front", "Back"]);
    let sides: Vec<_> = views(&projects[0]).iter().map(|v| v.side()).collect();
    assert_eq!(sides, [Side::Front, Side::Back]);

    // The project no longer needs the model.
    folder.close().unwrap();
    screen.click(cx, "model-done");
    screen.wait_for(cx, "New area");
    screen.settle(cx);
    assert_eq!(place(&screen, cx), Place::Outline);
    screen.sees(cx, &["Front", "Back"]);
    // Without a colour there is no recipe.
    screen.press(cx, "d");
    for (x, y) in [(0.4, 0.4), (0.6, 0.4), (0.6, 0.6)] {
        screen.click_in(cx, "canvas", x, y);
    }
    screen.click(cx, "close-shape");
    screen.click(cx, "area-name");
    screen.input(cx, "chest");
    screen.settle(cx);
    screen.sees(cx, &["Choose a colour, then brush it on."]);
    screen.sees_not(cx, &["Show recipes"]);
    screen.click(cx, "colour-from-paint");
    screen.input(cx, "72.021");
    screen.press(cx, "enter");
    screen.click(cx, "save-area");
    screen.wait_until(cx, "the recipes", |s, cx| place(s, cx) == Place::Project);
    screen.settle(cx);
    let area = &saved(&knight)[0].project.areas[0];
    assert_eq!(area.name(), "chest");
    assert!(area.share > 0.0);
}

#[gpui_kit::test]
fn the_name_comes_first(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = start(cx, &data(&knight));
    screen.settle(cx);
    screen.click(cx, "new-project");
    screen.click(cx, "from-model");
    screen.sees(cx, &["Give it a name."]);
    assert_eq!(place(&screen, cx), Place::Create);
    // The field has the focus.
    screen.input(cx, "Vader");
    screen.click(cx, "from-model");
    assert_eq!(place(&screen, cx), Place::Model);
    screen.sees(cx, &["Choose folder", "Choose files"]);
    // Nothing is saved if no picture is taken, and what was entered is still there.
    screen.press(cx, "escape");
    assert_eq!(place(&screen, cx), Place::Create);
    assert_eq!(saved(&knight).len(), 0);
    let front = knight.file("front.png");
    screen.choose_files(cx, "add-picture", &[front]);
    screen.click(cx, "from-model");
    let folder = folder_with(&box_with_belt());
    screen.choose_files(cx, "choose-folder", &[folder.path().to_owned()]);
    take(cx, &screen);
    // Pictures that were chosen before belong to the project too.
    assert_eq!(labels(&saved(&knight)[0]), ["front", "Front 2"]);
}

#[gpui_kit::test]
fn a_model_is_turned_with_buttons_mouse_and_keys(cx: &mut TestAppContext) {
    let knight = knight();
    let folder = folder_with(&cube_on_plate());
    let screen = begin(cx, &knight, folder.path());
    for (id, side) in [
        ("side-back", Side::Back),
        ("side-left", Side::Left),
        ("side-right", Side::Right),
        ("side-top", Side::Top),
        ("side-front", Side::Front),
    ] {
        screen.click(cx, id);
        assert_eq!(opened(&screen, cx, |o| o.view.side()), side);
        assert!(screen.is_current(cx, id));
    }
    screen.click(cx, "turn-right");
    assert_eq!(turn(&screen, cx), [-15.0, 0.0]);
    screen.click(cx, "turn-down");
    assert_eq!(turn(&screen, cx), [-15.0, 15.0]);
    screen.click(cx, "turn-left");
    screen.click(cx, "turn-up");
    assert_eq!(turn(&screen, cx), [0.0, 0.0]);

    // The model has the focus after a click.
    screen.click(cx, "model");
    assert_eq!(turn(&screen, cx), [0.0, 0.0], "a click changes nothing");
    assert_eq!(taken(&screen, cx).len(), 0);
    for (key, side) in [
        ("2", Side::Back),
        ("3", Side::Left),
        ("4", Side::Right),
        ("5", Side::Top),
        ("1", Side::Front),
    ] {
        screen.press(cx, key);
        assert_eq!(opened(&screen, cx, |o| o.view.side()), side, "{key}");
    }
    screen.press(cx, "left");
    assert_eq!(turn(&screen, cx), [15.0, 0.0]);
    screen.press(cx, "1");
    screen.press(cx, "+");
    screen.press(cx, "shift-right");
    let (zoom, centre) = opened(&screen, cx, |o| (o.view.zoom, o.view.centre));
    assert!(zoom > 1.4 && centre[0] > 0.5, "{zoom} {centre:?}");
    screen.sees(cx, &["Fit"]);
    screen.press(cx, "0");
    screen.sees_not(cx, &["Fit"]);
    assert_eq!(turn(&screen, cx), [0.0, 0.0]);

    // The whole width turns it once around.
    let bounds = screen.find(cx, "model").bounds();
    let quarter = point(bounds.size.width / 4.0, px(0.0));
    let from = bounds.center() - quarter / 2.0;
    screen.update(cx, |window, cx| window.drag(from, from + quarter, cx));
    screen.refresh(cx);
    let [around, above] = turn(&screen, cx);
    assert!((around + 90.0).abs() < 3.0 && above == 0.0, "{around}");

    screen.click(cx, "side-front");
    screen.update(cx, |window, cx| {
        let by = ScrollDelta::Pixels(point(px(0.0), px(80.0)));
        window.scroll("model", by, cx);
    });
    screen.refresh(cx);
    assert_eq!(opened(&screen, cx, |o| o.view.zoom), 1.0);
}

#[gpui_kit::test]
fn a_picture_is_taken_with_the_keyboard_alone(cx: &mut TestAppContext) {
    let knight = knight();
    let folder = folder_with(&cube_on_plate());
    let screen = start(cx, &data(&knight));
    screen.settle(cx);
    screen.reach_and_press(cx, "new-project");
    screen.input(cx, "Vader");
    screen.reach_and_press(cx, "from-model");
    screen.reach_and_press(cx, "choose-folder");
    let path = folder.path().to_owned();
    cx.simulate_path_prompt_response(|_| Some(vec![path]));
    screen.refresh(cx);
    screen.settle(cx);
    screen.reach(cx, "model");
    screen.press(cx, "2");
    screen.press(cx, "enter");
    screen.settle(cx);
    assert_eq!(taken(&screen, cx), ["Back"]);
    screen.reach_and_press(cx, "model-done");
    screen.wait_for(cx, "New area");
}

#[gpui_kit::test]
fn a_picture_is_taken_from_the_page_of_the_project(cx: &mut TestAppContext) {
    let knight = knight();
    let folder = folder_with(&cube_on_plate());
    let screen = open(cx, &knight, &knight.save());
    screen.settle(cx);
    let [add, model] = ["add-picture", "from-model"].map(|id| screen.find(cx, id).bounds());
    assert_eq!((add.size, add.top()), (model.size, model.top()));
    assert_eq!(model.size.width, model.size.height);

    screen.reach_and_press(cx, "from-model");
    screen.choose_files(cx, "choose-folder", &[folder.path().to_owned()]);
    take(cx, &screen);
    screen.click(cx, "model-done");
    screen.settle(cx);
    assert_eq!(place(&screen, cx), Place::Project);
    assert_eq!(labels(&saved(&knight)[0]), ["front", "back", "Front 2"]);
}

#[gpui_kit::test]
fn a_model_that_lies_is_put_upright(cx: &mut TestAppContext) {
    let knight = knight();
    let lying: Vec<_> = cube_on_plate()
        .iter()
        .map(|(name, shape)| (*name, standing(shape, "x")))
        .collect();
    let folder = folder_with(&lying);
    let screen = begin(cx, &knight, folder.path());
    let first = opened(&screen, cx, |o| o.view.up);
    let mut seen = Vec::<Direction>::new();
    for _ in 0..6 {
        screen.click(cx, "stand-upright");
        seen.push(opened(&screen, cx, |o| o.view.up));
    }
    assert_eq!(seen[5], first);
    assert!((0..6).all(|i| !seen[..i].contains(&seen[i])), "{seen:?}");
    screen.click(cx, "stand-upright");
    screen.click(cx, "side-left");
    screen.click(cx, "is-front");
    assert_eq!(turn(&screen, cx), [0.0, 0.0]);
    assert!(screen.is_current(cx, "side-front"));
    screen.click(cx, "hide-part-plate");
    screen.settle(cx);
    take(cx, &screen);
    let (up, front) = opened(&screen, cx, |o| (o.view.up, o.view.front));
    assert_ne!(front, 0.0);

    // Known when it is opened again.
    screen.click(cx, "model-done");
    screen.wait_for(cx, "New area");
    screen.settle(cx);
    screen.click(cx, "from-model");
    screen.settle(cx);
    let again = opened(&screen, cx, |o| (o.view.up, o.view.front, o.shown()));
    assert_eq!(again, (up, front, 7));
    screen.press(cx, "escape");
    assert_eq!(place(&screen, cx), Place::Outline);
}

#[gpui_kit::test]
fn only_the_newest_picture_is_taken_back(cx: &mut TestAppContext) {
    let knight = knight();
    let folder = folder_with(&box_with_belt());
    let screen = project(cx, &knight, &folder);
    screen.click(cx, "side-back");
    take(cx, &screen);
    screen.click(cx, "turn-left");
    take(cx, &screen);
    assert_eq!(taken(&screen, cx), ["Front", "Back", "Back 2"]);
    screen.click(cx, "undo-picture");
    screen.settle(cx);
    assert_eq!(taken(&screen, cx), ["Front", "Back"]);
    assert_eq!(labels(&saved(&knight)[0]), ["Front", "Back"]);
    screen.sees_not(cx, &["Undo"]);

    // The same view again adds nothing.
    screen.click(cx, "side-front");
    take(cx, &screen);
    screen.sees(cx, &["You took this picture already. It is called Front."]);
    assert_eq!(labels(&saved(&knight)[0]), ["Front", "Back"]);
    assert_eq!(taken(&screen, cx).len(), 2);
}

#[gpui_kit::test]
fn taking_back_the_first_picture_removes_the_project(cx: &mut TestAppContext) {
    let knight = knight();
    let folder = folder_with(&cube_on_plate());
    let screen = project(cx, &knight, &folder);
    screen.click(cx, "undo-picture");
    screen.settle(cx);
    assert_eq!(saved(&knight).len(), 0);
    assert_eq!(place(&screen, cx), Place::Model);
    screen.sees_not(cx, &["Undo", "Done", "deleted"]);
    // The next one creates it again, under the same name.
    screen.click(cx, "side-top");
    take(cx, &screen);
    let projects = saved(&knight);
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].project.name, "Vader");
    assert_eq!(labels(&projects[0]), ["Top"]);
}

#[gpui_kit::test]
fn a_change_by_the_agent_stays(cx: &mut TestAppContext) {
    let knight = knight();
    let folder = folder_with(&box_with_belt());
    let screen = project(cx, &knight, &folder);
    let now = saved(&knight).remove(0);
    change(&knight, &now, |p| p.note = Some("from the agent".into()));
    screen.wait_until(cx, "the change", |s, cx| !s.shows(cx, "Undo"));
    let can = screen.desk.read_with(cx, |desk, _| {
        matches!(desk.state.can_take_back(), Some(TakeBack::Project(_)))
    });
    assert!(!can);
    screen.click(cx, "side-back");
    take(cx, &screen);
    let now = saved(&knight).remove(0);
    assert_eq!(labels(&now), ["Front", "Back"]);
    assert_eq!(now.project.note.as_deref(), Some("from the agent"));
}

#[gpui_kit::test]
fn a_known_model_opens_at_once_from_the_settings(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    let folder = folder_with(&cube_on_plate());
    let settings = |cx: &mut TestAppContext| {
        screen.click(cx, "edit-project");
        screen.settle(cx);
    };
    settings(cx);
    screen.reach_and_press(cx, "from-model");
    // No picture of this project shows a model yet.
    screen.sees(cx, &["Choose folder"]);
    let files = ["cube.stl", "plate.stl", "front.stl"];
    let files = files.map(|f| folder.path().join(f));
    screen.choose_files(cx, "choose-stl", &files);
    screen.sees(cx, &["Parts: 3 of 3 shown"]);
    screen.click(cx, "hide-part-plate");
    screen.settle(cx);
    screen.click(cx, "side-back");
    screen.settle(cx);
    take(cx, &screen);
    screen.click(cx, "model-done");
    screen.settle(cx);
    assert_eq!(place(&screen, cx), Place::Settings);
    let path = folder.path().display().to_string();
    screen.sees(cx, &["From a 3D model: back, without plate", &path]);

    screen.reach_and_press(cx, "from-model");
    screen.settle(cx);
    screen.sees(cx, &["Parts: 2 of 3 shown"]);
    // The app asks for the folder when the model is gone, and says which one is missing.
    screen.press(cx, "escape");
    screen.settle(cx);
    let moved = TempDir::new().unwrap();
    write(moved.path(), &cube_on_plate());
    folder.close().unwrap();
    screen.reach_and_press(cx, "from-model");
    screen.settle(cx);
    assert!(screen.mentions(cx, &path));
    screen.choose_files(cx, "choose-folder", &[moved.path().to_owned()]);
    screen.sees(cx, &["Parts: 7 of 8 shown"]);
    take(cx, &screen);
    let views = saved(&knight).remove(0);
    let views = self::views(&views).into_iter().cloned().collect::<Vec<_>>();
    assert_eq!(views.len(), 2);
    assert_eq!(views[1].folder, moved.path().display().to_string());
    assert_eq!(views[1].hidden_parts(), ["plate"]);
}

#[gpui_kit::test]
fn folders_without_a_model_are_explained(cx: &mut TestAppContext) {
    let knight = knight();
    let folder = TempDir::new().unwrap();
    fs::write(folder.path().join("vader.3mf"), "x").unwrap();
    let screen = begin(cx, &knight, folder.path());
    assert!(screen.mentions(cx, "There are no STL files in"));
    assert!(screen.mentions(cx, ".3mf"));
    screen.sees(cx, &["Choose folder", "Choose files"]);

    let below = folder.path().join("STL");
    fs::create_dir(&below).unwrap();
    write(&below, &box_with_belt());
    screen.choose_files(cx, "choose-folder", &[folder.path().to_owned()]);
    screen.sees(cx, &["STL (3 STL)"]);
    screen.click(cx, "below-STL");
    screen.settle(cx);
    screen.sees(cx, &["Parts: 3 of 3 shown"]);

    // One file that cannot be read does not stop the others.
    fs::write(below.join("broken.stl"), "nothing").unwrap();
    screen.click(cx, "other-files");
    screen.sees(cx, &["Choose folder"]);
    screen.choose_files(cx, "choose-folder", std::slice::from_ref(&below));
    screen.sees(cx, &["broken.stl is left out.", "Parts: 3 of 3 shown"]);

    screen.click(cx, "other-files");
    let broken = below.join("broken.stl");
    screen.choose_files(cx, "choose-stl", &[broken]);
    screen.sees(cx, &["None of these files can be shown."]);
}

#[gpui_kit::test]
fn parts_are_hidden_and_shown(cx: &mut TestAppContext) {
    let knight = knight();
    let mut shapes = box_with_belt();
    shapes.push(("twin", shapes[1].1.clone()));
    let folder = folder_with(&shapes);
    let screen = begin(cx, &knight, folder.path());
    // Files with the same content are one part.
    screen.sees(cx, &["Parts: 3 of 3 shown", "body", "belt-1", "belt-2"]);
    screen.sees_not(cx, &["Show all"]);
    screen.click(cx, "only-part-belt-1");
    screen.settle(cx);
    screen.sees(cx, &["Parts: 1 of 3 shown", "Show body", "Show belt-2"]);
    // The last part cannot be hidden.
    screen.sees_not(cx, &["Hide belt-1", "Show only belt-1"]);
    screen.click(cx, "show-part-body");
    screen.click(cx, "hide-part-belt-1");
    screen.settle(cx);
    screen.click(cx, "part-colours");
    screen.settle(cx);
    assert!(screen.is_current(cx, "part-colours"));
    take(cx, &screen);
    let now = saved(&knight).remove(0);
    assert_eq!(views(&now)[0].hidden_parts(), ["belt-1", "belt-2"]);
    assert!(views(&now)[0].part_colours);
    screen.click(cx, "show-all");
    screen.settle(cx);
    screen.sees(cx, &["Parts: 3 of 3 shown"]);
    screen.sees_not(cx, &["for printing"]);
}

#[gpui_kit::test]
fn files_for_printing_are_mentioned(cx: &mut TestAppContext) {
    let knight = knight();
    let folder = folder_with(&for_printing());
    let screen = begin(cx, &knight, folder.path());
    assert!(screen.mentions(cx, "laid out for printing"));
}

#[gpui_kit::test]
fn the_size_of_the_window_does_not_change_the_picture(cx: &mut TestAppContext) {
    let folder = folder_with(&cube_on_plate());
    let ids = [(1440.0, 900.0), (900.0, 700.0)].map(|size| {
        let knight = knight();
        let screen = start_in(cx, &data(&knight), "en", size);
        screen.settle(cx);
        screen.click(cx, "new-project");
        screen.input(cx, "Vader");
        screen.click(cx, "from-model");
        screen.choose_files(cx, "choose-folder", &[folder.path().to_owned()]);
        let model = screen.find(cx, "model").bounds().size;
        let share = if size.0 > 1100.0 { 0.6 } else { 0.9 };
        assert!(f32::from(model.width) >= size.0 * share, "{model:?}");
        assert!(f32::from(model.height) >= 200.0, "{model:?}");
        take(cx, &screen);
        saved(&knight)[0].project.pictures[0].id.clone()
    });
    assert_eq!(ids[0], ids[1]);
}

#[gpui_kit::test]
fn a_picture_is_saved_after_the_place_was_left(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    let folder = folder_with(&cube_on_plate());
    screen.click(cx, "edit-project");
    screen.settle(cx);
    screen.reach_and_press(cx, "from-model");
    screen.choose_files(cx, "choose-folder", &[folder.path().to_owned()]);
    screen.click(cx, "take-picture");
    screen.press(cx, "escape");
    screen.settle(cx);
    assert_eq!(place(&screen, cx), Place::Settings);
    assert_eq!(labels(&saved(&knight)[0]), ["front", "back", "Front 2"]);
}

#[gpui_kit::test]
fn the_shape_files_are_there(cx: &mut TestAppContext) {
    let knight = knight();
    let folder = folder_with(&cube_on_plate());
    project(cx, &knight, &folder);
    let stored = saved(&knight).remove(0);
    let picture = &stored.project.pictures[0];
    assert!(stored.open_shape(picture).is_ok());
}

/// Left, top, right and bottom of what is outlined in the shown picture.
fn outlined(screen: &Screen, cx: &TestAppContext) -> Option<[f64; 4]> {
    screen.desk.read_with(cx, |desk, _| {
        let outlines = &desk.state.outlining().unwrap().sheet()?.outlines;
        let points = || outlines.iter().flatten();
        points().next()?;
        let of = |i: usize, start: f64, best: fn(f64, f64) -> f64| {
            points().map(|p| p[i]).fold(start, best)
        };
        Some([
            of(0, 1.0, f64::min),
            of(1, 1.0, f64::min),
            of(0, 0.0, f64::max),
            of(1, 0.0, f64::max),
        ])
    })
}

fn is_belt(outlined: Option<[f64; 4]>) -> bool {
    outlined.is_some_and(|[left, top, right, bottom]| {
        top > 0.4 && bottom < 0.66 && right - left > 0.2 && left > 0.1 && right < 0.9
    })
}

/// A project with a view of the box with the belt, whose files are gone, and a new area in it.
fn outlining(cx: &mut TestAppContext, knight: &Knight) -> Screen {
    let folder = folder_with(&box_with_belt());
    let screen = project(cx, knight, &folder);
    folder.close().unwrap();
    screen.click(cx, "model-done");
    screen.wait_for(cx, "New area");
    screen.settle(cx);
    screen
}

fn shape_files(knight: &Knight) -> Vec<std::path::PathBuf> {
    let files = fs::read_dir(
        data(knight)
            .join("projects")
            .join(saved(knight)[0].folder())
            .join("pictures"),
    )
    .unwrap();
    let files = files.map(|f| f.unwrap().path());
    files
        .filter(|f| f.to_string_lossy().ends_with("-shape.png"))
        .collect()
}

#[gpui_kit::test]
fn the_brush_follows_the_shape_of_a_model(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = outlining(cx, &knight);
    // One click gives one piece of the belt.
    screen.click_in(cx, "canvas", 0.5, 0.54);
    screen.settle(cx);
    let piece = outlined(&screen, cx);
    assert!(is_belt(piece), "{piece:?}");
    // A stroke gives all three.
    screen.brush(cx, [0.25, 0.54], [0.75, 0.54]);
    screen.settle(cx);
    let belt = outlined(&screen, cx);
    assert!(is_belt(belt), "{belt:?}");
    assert!(belt.unwrap()[2] - belt.unwrap()[0] > 0.6, "{belt:?}");
    screen.click(cx, "undo-mark");
    screen.settle(cx);
    assert_eq!(outlined(&screen, cx), piece);

    screen.click(cx, "tool-take-away");
    screen.click_in(cx, "canvas", 0.5, 0.54);
    screen.settle(cx);
    assert_eq!(outlined(&screen, cx), None);
}

#[gpui_kit::test]
fn a_detail_of_a_model_is_outlined_with_the_keyboard(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = outlining(cx, &knight);
    screen.reach(cx, "canvas");
    // The cross starts in the middle, and the belt is just below.
    screen.press(cx, "down");
    screen.press(cx, "space");
    screen.settle(cx);
    let found = outlined(&screen, cx);
    assert!(found.is_some(), "{:#?}", screen.labels(cx));
}

#[gpui_kit::test]
fn without_its_shape_a_picture_is_drawn_in(cx: &mut TestAppContext) {
    let knight = knight();
    let folder = folder_with(&box_with_belt());
    let screen = project(cx, &knight, &folder);
    let files = shape_files(&knight);
    assert_eq!(files.len(), 1);
    fs::remove_file(&files[0]).unwrap();
    screen.click(cx, "model-done");
    screen.wait_for(cx, "New area");
    screen.settle(cx);
    assert!(
        screen.mentions(cx, "The brush cannot follow the shape"),
        "{:#?}",
        screen.labels(cx)
    );
    assert!(screen.is_current(cx, "tool-draw"));
    for (x, y) in [(0.4, 0.4), (0.6, 0.4), (0.6, 0.6)] {
        screen.click_in(cx, "canvas", x, y);
    }
    screen.click(cx, "close-shape");
    screen.settle(cx);
    let drawn = outlined(&screen, cx).unwrap();
    assert!((drawn[0] - 0.4).abs() < 0.02 && (drawn[3] - 0.6).abs() < 0.02);
    screen.click(cx, "tool-add");
    screen.click_in(cx, "canvas", 0.2, 0.2);
    screen.settle(cx);
    assert_eq!(outlined(&screen, cx), Some(drawn));
}

fn draw(screen: &Screen, cx: &mut TestAppContext) {
    screen.click(cx, "tool-draw");
    for (x, y) in [(0.4, 0.4), (0.6, 0.4), (0.6, 0.6)] {
        screen.click_in(cx, "canvas", x, y);
    }
    screen.click(cx, "close-shape");
    screen.settle(cx);
}

fn sources(knight: &Knight) -> Vec<String> {
    let area = &saved(knight)[0].project.areas[0];
    let sources = area.steps.iter().map(|s| format!("{:?}", s.source));
    sources.collect()
}

#[gpui_kit::test]
fn the_colour_comes_from_another_picture(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = outlining(cx, &knight);
    draw(&screen, cx);
    let drawn = outlined(&screen, cx);
    screen.click(cx, "area-name");
    screen.input(cx, "cloak");
    screen.sees(
        cx,
        &[
            "Choose a colour, then brush it on.",
            "From a picture",
            "One of your paints",
        ],
    );
    screen.sees_not(cx, &["Show recipes", "It comes from the outlined part."]);
    screen.press(cx, "enter");
    assert_eq!(place(&screen, cx), Place::Outline);

    // There is only the model, so a picture is added first.
    screen.reach_and_press(cx, "colour-from-picture");
    assert!(
        screen.mentions(cx, "which has no colours"),
        "{:#?}",
        screen.labels(cx)
    );
    screen.sees_not(cx, &["Front", "From a 3D model"]);
    screen.choose_files(cx, "add-picture", &[knight.file("front.png")]);
    screen.settle(cx);
    screen.sees(cx, &["front 2"]);
    screen.sees_not(cx, &["Front"]);
    screen.click_in(cx, "canvas", 0.2, 0.3);
    screen.settle(cx);

    // Back in the picture of the model, with the outline.
    assert_eq!(outlined(&screen, cx), drawn);
    screen.sees_not(
        cx,
        &["Choose a colour for it", "Take it from the outlined part"],
    );
    screen.click(cx, "save-area");
    screen.wait_until(cx, "the recipes", |s, cx| place(s, cx) == Place::Project);
    screen.settle(cx);
    let stored = saved(&knight).remove(0);
    let input = &stored.project.areas[0].input;
    assert_eq!(input.picture.as_deref(), Some("Front"));
    assert!(input.colours.base.is_some());
    assert!(sources(&knight).iter().all(|s| s != "Measured"));

    // The colour of a step is not pointed at in the model either.
    screen.update(cx, |window, cx| {
        let base = paint_core::plan::Step::Base;
        screen.desk.update(cx, |desk, cx| {
            desk.open_step(StepAt::area("cloak", base), window, cx)
        });
    });
    screen.settle(cx);
    screen.reach_and_press(cx, "step-point");
    screen.settle(cx);
    screen.sees(cx, &["front 2"]);
    screen.sees_not(cx, &["Front"]);
}

#[gpui_kit::test]
fn sides_arrows_and_sizes_lie_on_the_model(cx: &mut TestAppContext) {
    let knight = knight();
    let folder = folder_with(&cube_on_plate());
    let screen = begin(cx, &knight, folder.path());
    let space = screen.find(cx, "model").bounds();
    for id in [
        "side-front",
        "side-top",
        "turn-left",
        "turn-down",
        "smaller",
        "larger",
    ] {
        let button = screen.find(cx, id).bounds();
        assert!(
            button.left() >= space.left() && button.right() <= space.right(),
            "{id}"
        );
        assert!(
            button.bottom() <= space.bottom(),
            "{id}: {button:?} {space:?}"
        );
    }
}
