//! From a picture to recipes, without an agent.

mod common;

use std::{fs, path::PathBuf};

use common::{
    core::{
        even,
        knight::{Knight, replan_from},
        picture,
    },
    *,
};
use gpui_kit::TestAppContext;
use paint_core::{
    colour::Lab, mixer::KubelkaMunk, project::Project, projects::Stored, replan::replan,
};
use paint_desktop::{
    drawing::{BRUSH, Cross},
    state::{Outlining, Place},
};
use serde_json::json;

fn place(screen: &Screen, cx: &TestAppContext) -> Place {
    cx.read(|cx| screen.desk.read(cx).state.place)
}

/// Reads the outlining that is shown.
fn own<T>(screen: &Screen, cx: &TestAppContext, read: impl Fn(&Outlining) -> T) -> T {
    cx.read(|cx| {
        read(
            screen
                .desk
                .read(cx)
                .state
                .outlining()
                .expect("nothing is outlined"),
        )
    })
}

fn outlines(screen: &Screen, cx: &TestAppContext) -> usize {
    own(screen, cx, |o| o.sheet().map_or(0, |s| s.outlines.len()))
}

/// The only project, as it is saved.
fn saved(knight: &Knight) -> Stored {
    let mut list = knight.store.list().unwrap();
    assert_eq!(list.projects.len(), 1);
    list.projects.remove(0)
}

fn names(project: &Project) -> Vec<&str> {
    project.areas.iter().map(|a| a.name()).collect()
}

/// Creates a project with these pictures, up to its first area.
fn create(cx: &mut TestAppContext, screen: &Screen, name: &str, files: &[PathBuf]) {
    screen.settle(cx);
    screen.click(cx, "new-project");
    screen.input(cx, name);
    screen.choose_files(cx, "add-picture", files);
    screen.click(cx, "create-project");
    screen.wait_for(cx, "New area");
    screen.settle(cx);
}

fn begin(cx: &mut TestAppContext, knight: &Knight, files: &[&str]) -> Screen {
    let screen = start(cx, &data(knight));
    let files: Vec<_> = files.iter().map(|f| knight.file(f)).collect();
    create(cx, &screen, "Knight", &files);
    screen
}

fn name_area(cx: &mut TestAppContext, screen: &Screen, name: &str) {
    screen.reach(cx, "area-name");
    screen.replace(cx, name);
}

/// Waits for the recipes of an area that was just saved.
fn recipes(cx: &mut TestAppContext, screen: &Screen, area: &str) {
    screen.wait_for(cx, &format!("{area} is added."));
    screen.settle(cx);
    assert_eq!(place(screen, cx), Place::Project);
}

#[gpui_kit::test]
fn from_a_picture_to_recipes_with_the_brush(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = start(cx, &data(&knight));
    screen.wait_for(cx, "No projects yet");
    create(
        cx,
        &screen,
        "Knight",
        &[knight.file("front.png"), knight.file("back.png")],
    );
    screen.sees(cx, &["Brush over the part you want to paint.", "Knight"]);
    assert_eq!(saved(&knight).project.areas.len(), 0, "it is saved already");

    screen.brush(cx, [0.1, 0.2], [0.4, 0.8]);
    assert_eq!(outlines(&screen, cx), 1);
    name_area(cx, &screen, "cloak");
    screen.reach_and_press(cx, "save-area");
    recipes(cx, &screen, "cloak");
    screen.sees(cx, &["cloak", "Shadow", "Base", "Highlight · layers"]);
    let labels = screen.labels(cx);
    let at = |text: &str| labels.iter().position(|l| l == text).unwrap();
    assert!(at("Shadow") < at("Base") && at("Base") < at("Highlight · layers"));

    // The second area in the other picture.
    screen.click(cx, "add-area");
    screen.settle(cx);
    assert!(screen.is_current(cx, "picture-front"), "the one shown last");
    screen.click(cx, "picture-back");
    screen.settle(cx);
    screen.brush(cx, [0.3, 0.3], [0.5, 0.6]);
    name_area(cx, &screen, "pack");
    screen.press(cx, "enter");
    recipes(cx, &screen, "pack");
    let project = saved(&knight).project;
    assert_eq!(names(&project), ["cloak", "pack"]);
    let pictures: Vec<_> = project
        .areas
        .iter()
        .map(|a| a.input.picture.as_deref())
        .collect();
    assert_eq!(pictures, [Some("front"), Some("back")]);

    screen.click(cx, "undo");
    screen.settle(cx);
    assert_eq!(names(&saved(&knight).project), ["cloak"]);
}

#[gpui_kit::test]
fn single_clicks_are_enough(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = begin(cx, &knight, &["front.png"]);
    screen.click_in(cx, "canvas", 0.2, 0.3);
    screen.settle(cx);
    assert_eq!(outlines(&screen, cx), 1);
    screen.click(cx, "tool-take-away");
    screen.sees(cx, &["Brush over what does not belong to it."]);
    screen.click_in(cx, "canvas", 0.2, 0.3);
    screen.settle(cx);
    screen.click(cx, "undo-mark");
    screen.settle(cx);
    assert_eq!(outlines(&screen, cx), 1);
    name_area(cx, &screen, "cloak");
    screen.reach_and_press(cx, "save-area");
    recipes(cx, &screen, "cloak");
}

#[gpui_kit::test]
fn the_keyboard_is_enough(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = start(cx, &data(&knight));
    screen.settle(cx);
    screen.reach_and_press(cx, "new-project");
    screen.input(cx, "Knight");
    screen.reach_and_press(cx, "add-picture");
    let file = knight.file("front.png");
    cx.simulate_path_prompt_response(|_| Some(vec![file]));
    screen.refresh(cx);
    screen.settle(cx);
    screen.reach_and_press(cx, "create-project");
    screen.wait_for(cx, "New area");
    screen.settle(cx);

    // The picture has the focus, and the cross is in its middle.
    for key in ["home", "home", "home", "space"] {
        screen.press(cx, key);
    }
    screen.settle(cx);
    assert_eq!(outlines(&screen, cx), 1);
    screen.press(cx, "t");
    assert!(screen.is_current(cx, "tool-take-away"));
    screen.press(cx, "d");
    assert!(screen.is_current(cx, "tool-draw"));
    screen.press(cx, "a");
    screen.press(cx, "+");
    let zoom = |cx: &TestAppContext| cx.read(|cx| screen.desk.read(cx).view.zoom());
    assert_eq!(zoom(cx), 2.0);
    screen.press(cx, "-");
    assert_eq!(zoom(cx), 1.0);
    screen.reach(cx, "area-name");
    screen.input(cx, "cloak");
    screen.press(cx, "enter");
    recipes(cx, &screen, "cloak");
}

#[gpui_kit::test]
fn a_shape_is_drawn_by_its_corners(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = begin(cx, &knight, &["front.png"]);
    screen.click(cx, "tool-draw");
    for [x, y] in [[0.6, 0.2], [0.9, 0.2], [0.9, 0.6], [0.6, 0.6]] {
        screen.click_in(cx, "canvas", x, y);
    }
    assert_eq!(own(&screen, cx, |o| o.sheet().unwrap().corners.len()), 4);
    screen.press(cx, UNDO);
    assert_eq!(own(&screen, cx, |o| o.sheet().unwrap().corners.len()), 3);
    screen.click_in(cx, "canvas", 0.6, 0.6);
    // The first corner again closes it.
    screen.click_in(cx, "canvas", 0.601, 0.201);
    screen.settle(cx);
    assert_eq!(own(&screen, cx, |o| o.sheet().unwrap().corners.len()), 0);
    let shape = own(&screen, cx, |o| o.sheet().unwrap().outlines.clone());
    assert_eq!(shape.len(), 1);
    for corner in &shape[0] {
        let is_near = |v: f64, sides: [f64; 2]| sides.iter().any(|s| (v - s).abs() < 0.02);
        assert!(
            is_near(corner[0], [0.6, 0.9]) || is_near(corner[1], [0.2, 0.6]),
            "{shape:?}"
        );
    }
    screen.press(cx, UNDO);
    screen.settle(cx);
    assert_eq!(outlines(&screen, cx), 0);
}

const UNDO: &str = if cfg!(target_os = "macos") {
    "cmd-z"
} else {
    "ctrl-z"
};

#[gpui_kit::test]
fn a_grey_render_gets_its_colours_from_paints(cx: &mut TestAppContext) {
    let knight = knight();
    let grey = picture(
        knight.dir.path(),
        "grey.png",
        (100, 100),
        &[
            ([0.0, 0.0, 0.5, 1.0], even(Lab::new(60.0, 0.0, 0.0))),
            ([0.5, 0.0, 1.0, 1.0], even(Lab::new(75.0, 0.0, 0.0))),
        ],
    );
    let screen = start(cx, &data(&knight));
    create(cx, &screen, "Statue", &[grey]);
    screen.brush(cx, [0.1, 0.2], [0.3, 0.8]);
    screen.click(cx, "colour-from-paint");
    // The paints of the user are there to choose from.
    screen.sees(cx, &["One of your paints"]);
    assert!(screen.labels(cx).iter().any(|l| l.contains("72.021")));
    screen.input(cx, "72.021");
    screen.press(cx, "enter");
    assert_eq!(outlines(&screen, cx), 1, "the outline stays");
    name_area(cx, &screen, "cloak");
    screen.reach_and_press(cx, "save-area");
    recipes(cx, &screen, "cloak");
    screen.sees(cx, &["Shadow", "Base", "Highlight · layers"]);

    // A paint that cannot be mixed is the only step.
    screen.click(cx, "add-area");
    screen.settle(cx);
    screen.click_in(cx, "canvas", 0.8, 0.5);
    screen.click(cx, "colour-from-paint");
    screen.input(cx, "72.056");
    screen.press(cx, "enter");
    name_area(cx, &screen, "trim");
    screen.reach_and_press(cx, "save-area");
    recipes(cx, &screen, "trim");
    screen.sees(cx, &["Use it as it is, without mixing."]);
    screen.sees_not(cx, &["Shadow", "Left out"]);
}

#[gpui_kit::test]
fn a_picture_is_added_while_choosing_a_colour(cx: &mut TestAppContext) {
    let knight = knight();
    let red = picture(
        knight.dir.path(),
        "red.png",
        (100, 100),
        &[([0.0, 0.0, 1.0, 1.0], even(Lab::new(40.0, 45.0, 25.0)))],
    );
    let screen = begin(cx, &knight, &["front.png"]);
    screen.brush(cx, [0.1, 0.2], [0.4, 0.8]);
    let before = own(&screen, cx, |o| o.sheet().unwrap().outlines.clone());
    screen.click(cx, "colour-from-picture");
    screen.sees(cx, &["Point at the colour"]);
    screen.choose_files(cx, "add-picture", &[red]);
    screen.wait_until(cx, "the added picture", |s, cx| {
        s.shows(cx, "picture") || s.labels(cx).iter().any(|l| l == "red")
    });
    screen.settle(cx);
    assert!(
        screen.is_current(cx, "picture-red"),
        "it is ready for pointing"
    );
    screen.click_in(cx, "canvas", 0.5, 0.5);
    screen.settle(cx);
    assert!(
        screen.is_current(cx, "picture-front"),
        "back to the outline"
    );
    assert_eq!(
        own(&screen, cx, |o| o.sheet().unwrap().outlines.clone()),
        before
    );
    name_area(cx, &screen, "cloak");
    screen.reach_and_press(cx, "save-area");
    recipes(cx, &screen, "cloak");
    let project = saved(&knight).project;
    let area = &project.areas[0];
    assert_eq!(area.input.picture.as_deref(), Some("front"));
    let base = area
        .steps
        .iter()
        .find(|s| s.step == paint_core::plan::Step::Base);
    let lab = base.unwrap().original_colour.as_ref().unwrap().lab();
    assert!((lab.a - 45.0).abs() < 4.0, "{lab:?}");
}

#[gpui_kit::test]
fn escape_leaves_the_choice_of_a_colour_first(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = begin(cx, &knight, &["front.png"]);
    screen.click(cx, "colour-from-picture");
    screen.press(cx, "escape");
    screen.sees(cx, &["New area"]);
    screen.press(cx, "escape");
    assert_eq!(place(&screen, cx), Place::Projects);
    screen.settle(cx);
    assert!(screen.labels(cx).iter().any(|l| l == "No areas yet"));
}

#[gpui_kit::test]
fn a_colour_out_of_reach_names_the_paint_that_would_help(cx: &mut TestAppContext) {
    let knight = knight();
    let red = picture(
        knight.dir.path(),
        "red.png",
        (100, 100),
        &[([0.0, 0.0, 1.0, 1.0], even(Lab::new(50.0, 70.0, -15.0)))],
    );
    let screen = start(cx, &data(&knight));
    create(cx, &screen, "Sun", &[red]);
    screen.click_in(cx, "canvas", 0.5, 0.5);
    name_area(cx, &screen, "sun");
    screen.reach_and_press(cx, "save-area");
    recipes(cx, &screen, "sun");
    screen.sees(
        cx,
        &[
            "This mix",
            "Wanted",
            "This paint would come closer:",
            "Not owned",
        ],
    );
}

#[gpui_kit::test]
fn what_is_wrong_is_told_where_it_is_wrong(cx: &mut TestAppContext) {
    let knight = knight();
    knight.save();
    let screen = start(cx, &data(&knight));
    screen.settle(cx);
    screen.click(cx, "new-project");
    screen.click(cx, "create-project");
    screen.sees(cx, &["Give it a name.", "Add at least one picture."]);
    screen.input(cx, " knight");
    screen.sees_not(cx, &["Give it a name."]);
    let damaged = knight.file("damaged.png");
    fs::write(&damaged, "not a picture").unwrap();
    screen.choose_files(cx, "add-picture", &[damaged]);
    assert!(screen.mentions(cx, "damaged.png"));
    let front = knight.file("front.png");
    screen.choose_files(cx, "add-picture", std::slice::from_ref(&front));
    assert!(!screen.mentions(cx, "damaged.png"));
    screen.choose_files(cx, "add-picture", std::slice::from_ref(&front));
    screen.sees(cx, &["This picture is there already. It is called front."]);
    screen.click(cx, "create-project");
    screen.sees(cx, &["This name is used already. Choose another one."]);
    screen.replace(cx, "Squire");
    screen.press(cx, "enter");
    screen.wait_for(cx, "New area");
    screen.settle(cx);

    screen.reach_and_press(cx, "save-area");
    screen.sees(
        cx,
        &["Nothing is outlined yet. Brush over the part, or give it a colour."],
    );
    screen.choose_files(cx, "add-picture", &[front]);
    screen.sees(cx, &["This picture is there already. It is called front."]);
    let heic = knight.file("photo.heic");
    fs::write(&heic, "not a picture").unwrap();
    screen.choose_files(cx, "add-picture", &[heic]);
    assert!(screen.mentions(cx, "photo.heic"));
}

#[gpui_kit::test]
fn an_unfinished_area_is_kept(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    screen.click(cx, "add-area");
    screen.settle(cx);
    screen.click(cx, "picture-back");
    screen.settle(cx);
    screen.click_in(cx, "canvas", 0.4, 0.4);
    screen.settle(cx);
    name_area(cx, &screen, "strap");
    screen.click(cx, "shelf");
    screen.settle(cx);
    screen.click(cx, "back");
    assert_eq!(place(&screen, cx), Place::Outline);
    screen.click(cx, "back");
    assert_eq!(place(&screen, cx), Place::Project);
    screen.click(cx, "add-area");
    screen.settle(cx);
    assert_eq!(outlines(&screen, cx), 1);
    assert_eq!(own(&screen, cx, |o| o.name.clone()), "strap");
    screen.reach_and_press(cx, "save-area");
    recipes(cx, &screen, "strap");
}

#[gpui_kit::test]
fn an_empty_shelf_is_told(cx: &mut TestAppContext) {
    let knight = Knight::new();
    let screen = begin(cx, &knight, &["front.png"]);
    screen.sees(cx, &["Your shelf is empty, so there are no recipes yet."]);
    screen.click_in(cx, "canvas", 0.2, 0.5);
    name_area(cx, &screen, "cloak");
    screen.reach_and_press(cx, "save-area");
    recipes(cx, &screen, "cloak");
    screen.sees(cx, &["Your shelf is empty, so there are no recipes yet."]);
    screen.click(cx, "to-shelf");
    assert_eq!(place(&screen, cx), Place::Shelf);
}

/// Adds an area as the agent would.
fn agent_adds(knight: &Knight, name: &str) {
    let stored = saved(knight);
    let area = json!([{ "name": name, "colours": { "base": "#804020" } }]);
    let change = replan_from(json!({ "areas": area }));
    let new = replan(&KubelkaMunk, &knight.paints, &stored, &change).unwrap();
    knight
        .store
        .save_change(&stored, new.project, &new.pictures)
        .unwrap();
}

#[gpui_kit::test]
fn the_agent_changes_the_project_meanwhile(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = begin(cx, &knight, &["front.png"]);
    screen.click_in(cx, "canvas", 0.2, 0.5);
    screen.settle(cx);
    name_area(cx, &screen, "cloak");
    agent_adds(&knight, "base");
    screen.wait_until(cx, "the change", |s, cx| {
        cx.read(|cx| s.desk.read(cx).state.open.as_ref().unwrap().areas().len() == 1)
    });
    assert_eq!(place(&screen, cx), Place::Outline, "what is outlined stays");
    screen.reach_and_press(cx, "save-area");
    recipes(cx, &screen, "cloak");
    assert_eq!(names(&saved(&knight).project), ["base", "cloak"]);

    // The same name at the same moment.
    screen.click(cx, "add-area");
    screen.settle(cx);
    screen.click_in(cx, "canvas", 0.8, 0.5);
    screen.settle(cx);
    name_area(cx, &screen, "armour");
    agent_adds(&knight, "armour");
    screen.reach_and_press(cx, "save-area");
    screen.settle(cx);
    assert_eq!(place(&screen, cx), Place::Outline);
    assert_eq!(outlines(&screen, cx), 1);
    name_area(cx, &screen, "plate");
    screen.reach_and_press(cx, "save-area");
    recipes(cx, &screen, "plate");
    assert_eq!(
        names(&saved(&knight).project),
        ["base", "cloak", "armour", "plate"]
    );
}

#[gpui_kit::test]
fn an_empty_project_shows_what_the_agent_adds(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = begin(cx, &knight, &["front.png"]);
    agent_adds(&knight, "base");
    screen.wait_until(cx, "the project", |s, cx| place(s, cx) == Place::Project);
    screen.click(cx, "back");
    assert_eq!(place(&screen, cx), Place::Projects);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_failed_save_keeps_what_was_entered(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;
    let knight = knight();
    let screen = begin(cx, &knight, &["front.png"]);
    screen.click_in(cx, "canvas", 0.2, 0.5);
    screen.settle(cx);
    name_area(cx, &screen, "cloak");
    let folder = knight.projects().join(saved(&knight).folder());
    let may = |mode| fs::set_permissions(&folder, fs::Permissions::from_mode(mode)).unwrap();
    may(0o555);
    screen.reach_and_press(cx, "save-area");
    screen.settle(cx);
    may(0o755);
    assert!(
        screen.mentions(cx, "could not be saved"),
        "{:?}",
        screen.labels(cx)
    );
    assert_eq!(outlines(&screen, cx), 1);
    screen.reach_and_press(cx, "save-area");
    recipes(cx, &screen, "cloak");
}

#[gpui_kit::test]
fn an_enlarged_picture_follows_the_cross(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = begin(cx, &knight, &["front.png"]);
    let radius = |cx: &TestAppContext| cx.read(|cx| screen.desk.read(cx).view.radius(BRUSH));
    let whole = radius(cx);
    screen.click(cx, "larger");
    screen.click(cx, "larger");
    assert!(
        (4.0..5.0).contains(&(whole / radius(cx))),
        "the brush is finer"
    );
    screen.sees_not(cx, &["Larger"]);
    screen.reach(cx, "canvas");
    for _ in 0..5 {
        screen.press(cx, "home");
        screen.press(cx, "pageup");
    }
    let Cross(cross) = cx.read(|cx| screen.desk.read(cx).view.cross);
    assert!(cross.iter().all(|c| *c < 1e-9), "{cross:?}");
    // The upper left corner of the picture is in the middle now, so a click there marks it.
    screen.click_in(cx, "canvas", 0.55, 0.55);
    screen.settle(cx);
    let mark = own(&screen, cx, |o| o.sheet().unwrap().outlines.clone());
    assert_eq!(mark.len(), 1, "{mark:?}");
    let left = mark[0].iter().map(|c| c[0]).fold(1.0, f64::min);
    assert!(left < 0.02, "{mark:?}");
}
