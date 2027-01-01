//! Files are dragged onto the window: what it says before, and what it does after.

mod common;
#[path = "../../core/tests/models/mod.rs"]
mod shapes;

use std::{
    fs,
    path::{Path, PathBuf},
};

use common::{
    core::{
        Card, cell,
        knight::Knight,
        photo_of::{self, Shot, photo_of_sheet},
    },
    *,
};
use gpui_kit::{TestAppContext, test::TestWindowExt as _};
use image::{Rgb, RgbImage};
use paint_desktop::{Landing, state::Place};
use shapes::{box_with_belt, write};
use tempfile::TempDir;

const PHOTO: &str = "Drop the photo to measure its colours";
const COLOUR: &str = "Drop the picture to choose a colour in it";
const PICTURE: &str = "Drop to add the picture";
const PICTURES: &str = "Drop to add 2 pictures";
const NEW: &str = "Drop to start a new project";
const MODEL: &str = "Drop to open the 3D model";
const NOTHING: &str = "Files cannot be used here";

/// Renders and a model, as they come from a shop.
struct Files {
    folder: TempDir,
}

impl Files {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let files = Self { folder };
        for (name, grey) in [("one.png", 10), ("two.png", 90)] {
            let picture = RgbImage::from_pixel(64, 64, Rgb([grey, 120, 90]));
            picture.save(files.at(name)).unwrap();
        }
        fs::create_dir_all(files.at("Dragon/STL")).unwrap();
        write(&files.at("Dragon/STL"), &box_with_belt());
        files
    }

    fn at(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn pictures(&self) -> [PathBuf; 2] {
        [self.at("one.png"), self.at("two.png")]
    }

    fn model(&self) -> PathBuf {
        self.at("Dragon/STL")
    }
}

fn place(screen: &Screen, cx: &TestAppContext) -> Place {
    cx.read(|cx| screen.desk.read(cx).state.place)
}

fn names(knight: &Knight) -> Vec<String> {
    let mut list = knight.store.list().unwrap().projects;
    list.sort_by_key(|s| s.project.name.clone());
    list.into_iter().map(|s| s.project.name).collect()
}

fn labels(knight: &Knight) -> Vec<String> {
    let pictures = knight.store.find("Knight").unwrap().project.pictures;
    pictures.into_iter().map(|p| p.label).collect()
}

/// Drags the files over the window, checks what it says, and lets go of them.
#[track_caller]
fn land(cx: &mut TestAppContext, screen: &Screen, files: &[PathBuf], says: &str) {
    screen.drag_over(cx, files);
    screen.sees(cx, &[says]);
    screen.let_go(cx);
    screen.sees_not(cx, &["Drop ", NOTHING]);
}

/// Nothing happens with these files.
#[track_caller]
fn refuses(cx: &mut TestAppContext, screen: &Screen, files: &[PathBuf]) {
    let before = (place(screen, cx), screen.labels(cx));
    land(cx, screen, files, NOTHING);
    assert_eq!((place(screen, cx), screen.labels(cx)), before);
}

/// The list of projects, which has the knight.
fn projects(cx: &mut TestAppContext, knight: &Knight) -> Screen {
    // Without it, no project is opened.
    let _ = fs::remove_file(data(knight).join("desktop.json"));
    let screen = start(cx, &data(knight));
    screen.settle(cx);
    assert_eq!(place(&screen, cx), Place::Projects);
    screen
}

fn project(cx: &mut TestAppContext, knight: &Knight) -> Screen {
    let screen = open(cx, knight, &knight.save());
    screen.settle(cx);
    screen
}

/// Takes a picture of the model, which creates the project, and gives all names.
fn take(cx: &mut TestAppContext, screen: &Screen, knight: &Knight) -> Vec<String> {
    screen.click(cx, "take-picture");
    screen.settle(cx);
    names(knight)
}

/// The model of these files is shown.
#[track_caller]
fn shows_model(screen: &Screen, cx: &mut TestAppContext) {
    assert_eq!(place(screen, cx), Place::Model);
    screen.sees(cx, &["Parts: 3 of 3 shown"]);
}

#[gpui_kit::test]
fn pictures_start_a_project(cx: &mut TestAppContext) {
    let (knight, files) = (knight(), Files::new());
    let screen = projects(cx, &knight);
    land(cx, &screen, &files.pictures(), NEW);
    assert_eq!(place(&screen, cx), Place::Create);
    screen.sees(cx, &["one", "two"]);
    // The name can be typed at once.
    screen.input(cx, "Dragon");
    screen.click(cx, "create-project");
    screen.settle(cx);
    assert_eq!(names(&knight), ["Dragon"]);
    let made = knight.store.find("Dragon").unwrap().project;
    let made: Vec<_> = made.pictures.iter().map(|p| p.label.as_str()).collect();
    assert_eq!(made, ["one", "two"]);
}

#[gpui_kit::test]
fn a_new_project_takes_more_pictures(cx: &mut TestAppContext) {
    let (knight, files) = (knight(), Files::new());
    let screen = projects(cx, &knight);
    screen.click(cx, "new-project");
    screen.input(cx, "Dragon");
    land(cx, &screen, &files.pictures()[..1], PICTURE);
    land(cx, &screen, &files.pictures()[1..], PICTURE);
    screen.sees(cx, &["one", "two"]);
    screen.click(cx, "create-project");
    screen.settle(cx);
    assert_eq!(names(&knight), ["Dragon"]);
}

#[gpui_kit::test]
fn a_model_names_the_new_project(cx: &mut TestAppContext) {
    let (knight, files) = (knight(), Files::new());
    let screen = projects(cx, &knight);
    land(cx, &screen, &[files.model()], MODEL);
    shows_model(&screen, cx);
    // The folder is only called "STL", so the one above names the project.
    assert_eq!(take(cx, &screen, &knight), ["Dragon"]);
}

#[gpui_kit::test]
fn a_model_keeps_the_name_that_is_typed(cx: &mut TestAppContext) {
    let (knight, files) = (knight(), Files::new());
    let screen = projects(cx, &knight);
    screen.click(cx, "new-project");
    screen.input(cx, "Smaug");
    land(cx, &screen, &[files.model()], MODEL);
    shows_model(&screen, cx);
    assert_eq!(take(cx, &screen, &knight), ["Smaug"]);
}

#[gpui_kit::test]
fn a_used_or_long_name_is_changed(cx: &mut TestAppContext) {
    let (knight, files) = (knight(), Files::new());
    knight.save();
    fs::rename(files.at("Dragon"), files.at("Knight")).unwrap();
    let screen = projects(cx, &knight);
    land(cx, &screen, &[files.at("Knight/STL")], MODEL);
    shows_model(&screen, cx);
    assert_eq!(take(cx, &screen, &knight), ["Knight", "Knight 2"]);

    let long = "a very long name ".repeat(12);
    fs::rename(files.at("Knight/STL"), files.at(long.trim())).unwrap();
    let screen = projects(cx, &knight);
    land(cx, &screen, &[files.at(long.trim())], MODEL);
    shows_model(&screen, cx);
    let short = take(cx, &screen, &knight).remove(2);
    assert!(long.starts_with(&short) && short.len() > 20, "{short}");
}

#[gpui_kit::test]
fn one_file_names_the_project(cx: &mut TestAppContext) {
    let (knight, files) = (knight(), Files::new());
    let first = fs::read_dir(files.model()).unwrap().next().unwrap();
    let file = files.at("Red Wyvern.STL");
    fs::copy(first.unwrap().path(), &file).unwrap();
    let screen = projects(cx, &knight);
    land(cx, &screen, &[file], MODEL);
    assert_eq!(place(&screen, cx), Place::Model);
    assert_eq!(take(cx, &screen, &knight), ["Red Wyvern"]);
}

#[gpui_kit::test]
fn a_model_goes_before_pictures(cx: &mut TestAppContext) {
    let (knight, files) = (knight(), Files::new());
    let screen = projects(cx, &knight);
    let all = [files.at("one.png"), files.model()];
    land(cx, &screen, &all, MODEL);
    shows_model(&screen, cx);
}

#[gpui_kit::test]
fn an_open_project_takes_several_pictures_at_once(cx: &mut TestAppContext) {
    let (knight, files) = (knight(), Files::new());
    let screen = project(cx, &knight);
    land(cx, &screen, &files.pictures(), PICTURES);
    assert_eq!(labels(&knight), ["front", "back", "one", "two"]);
    assert_eq!(place(&screen, cx), Place::Project);
    // The same one again is named, as after choosing it.
    land(cx, &screen, &files.pictures()[..1], PICTURE);
    assert_eq!(labels(&knight).len(), 4);
    assert!(screen.mentions(cx, "one"));
}

#[gpui_kit::test]
fn an_open_project_shows_the_model(cx: &mut TestAppContext) {
    let (knight, files) = (knight(), Files::new());
    let screen = project(cx, &knight);
    land(cx, &screen, &[files.model()], MODEL);
    shows_model(&screen, cx);
    // Pictures go back to the project.
    land(cx, &screen, &files.pictures()[..1], PICTURE);
    assert_eq!(place(&screen, cx), Place::Project);
    assert_eq!(labels(&knight), ["front", "back", "one"]);
}

#[gpui_kit::test]
fn another_model_replaces_the_shown_one(cx: &mut TestAppContext) {
    let (knight, files) = (knight(), Files::new());
    fs::create_dir(files.at("Cube")).unwrap();
    write(&files.at("Cube"), &shapes::cube_on_plate());
    let screen = projects(cx, &knight);
    land(cx, &screen, &[files.model()], MODEL);
    land(cx, &screen, &[files.at("Cube")], MODEL);
    assert_eq!(place(&screen, cx), Place::Model);
    screen.sees_not(cx, &["of 3 shown"]);
}

#[gpui_kit::test]
fn a_step_and_the_settings_take_pictures_too(cx: &mut TestAppContext) {
    let (knight, files) = (knight(), Files::new());
    let screen = project(cx, &knight);
    screen.click(cx, "edit-project");
    land(cx, &screen, &files.pictures()[..1], PICTURE);
    assert_eq!(labels(&knight), ["front", "back", "one"]);
    screen.click(cx, "back");
    screen.settle(cx);
    screen.reach_and_press(cx, "step-base");
    assert_eq!(place(&screen, cx), Place::Step);
    land(cx, &screen, &files.pictures()[1..], PICTURE);
    assert_eq!(labels(&knight), ["front", "back", "one", "two"]);
}

#[gpui_kit::test]
fn texts_that_are_not_saved_stay(cx: &mut TestAppContext) {
    let (knight, files) = (knight(), Files::new());
    let screen = project(cx, &knight);
    screen.click(cx, "edit-project");
    screen.click(cx, "new-name");
    screen.replace(cx, "Dark knight");
    land(cx, &screen, &[files.model()], MODEL);
    shows_model(&screen, cx);
    screen.click(cx, "back");
    screen.settle(cx);
    let is_saved = |knight: &Knight| names(knight) == ["Dark knight"];
    if !is_saved(&knight) {
        screen.reach_and_press(cx, "save-name");
        screen.settle(cx);
    }
    assert!(is_saved(&knight));
}

#[gpui_kit::test]
fn an_area_that_is_painted_stays(cx: &mut TestAppContext) {
    let (knight, files) = (knight(), Files::new());
    let screen = project(cx, &knight);
    screen.click(cx, "add-area");
    screen.settle(cx);
    screen.brush(cx, [0.8, 0.8], [0.9, 0.9]);
    let marks = |screen: &Screen, cx: &TestAppContext| {
        cx.read(|cx| {
            let own = screen.desk.read(cx).state.outlining().unwrap();
            (own.name.clone(), own.sheet().map(|s| s.outlines.clone()))
        })
    };
    let before = marks(&screen, cx);
    land(cx, &screen, &[files.model()], MODEL);
    shows_model(&screen, cx);
    screen.click(cx, "back");
    screen.settle(cx);
    assert_eq!(place(&screen, cx), Place::Outline);
    assert_eq!(marks(&screen, cx), before);
    land(cx, &screen, &files.pictures()[..1], PICTURE);
    assert_eq!(place(&screen, cx), Place::Outline);
    assert_eq!(labels(&knight), ["front", "back", "one"]);
}

#[gpui_kit::test]
fn the_shelf_measures_a_photo(cx: &mut TestAppContext) {
    let (knight, files) = (knight(), Files::new());
    let card = Card::new().patch(cell(0, 0), [128; 3]);
    let card = card.save(files.folder.path(), "card.png");
    let screen = shelf(cx, &data(&knight));
    refuses(cx, &screen, &[files.model()]);
    land(cx, &screen, &[card], PHOTO);
    assert_eq!(place(&screen, cx), Place::Refine);
    screen.find(cx, "photo");
}

#[gpui_kit::test]
fn the_shelf_measures_a_printed_sheet(cx: &mut TestAppContext) {
    let (knight, files) = (knight(), Files::new());
    let sheet = photo_of_sheet(&[("72.021", Some([40, 60, 150]))], &Shot::plain(1));
    let sheet = photo_of::save(&sheet, files.folder.path(), "sheet.jpg");
    let screen = shelf(cx, &data(&knight));
    land(cx, &screen, &[sheet], PHOTO);
    screen.sees(cx, &["This is your swatch sheet.", "Save 1 colour"]);
}

#[gpui_kit::test]
fn measurements_that_are_not_saved_stay(cx: &mut TestAppContext) {
    let (knight, files) = (knight(), Files::new());
    let card = Card::new()
        .patch(cell(0, 0), [128; 3])
        .patch(cell(1, 0), [40, 60, 150]);
    let card = card.save(files.folder.path(), "card.png");
    let screen = shelf(cx, &data(&knight));
    land(cx, &screen, std::slice::from_ref(&card), PHOTO);
    // Nothing is measured yet, so another photo can take its place.
    land(cx, &screen, &[files.at("one.png")], PHOTO);
    land(cx, &screen, &[card], PHOTO);
    screen.click(cx, "neutral-grey");
    screen.click_photo(cx, cell(0, 0));
    screen.measure(cx, cell(1, 0), "72.021");
    assert!(!screen.close(cx), "nothing is unsaved");
    screen.press(cx, "escape");
    refuses(cx, &screen, &[files.at("one.png")]);
    refuses(cx, &screen, &[files.model()]);
}

#[gpui_kit::test]
fn a_colour_is_chosen_in_a_picture(cx: &mut TestAppContext) {
    let (knight, files) = (knight(), Files::new());
    let screen = shelf(cx, &data(&knight));
    screen.click(cx, "mix-colour");
    refuses(cx, &screen, &[files.model()]);
    land(cx, &screen, &files.pictures(), COLOUR);
    assert_eq!(place(&screen, cx), Place::Colour);
    assert!(screen.mentions(cx, "one.png. Click a colour"));
}

#[gpui_kit::test]
fn some_places_have_no_use_for_files(cx: &mut TestAppContext) {
    let (knight, files) = (knight(), Files::new());
    let screen = projects(cx, &knight);
    screen.click(cx, "shopping-list");
    screen.settle(cx);
    refuses(cx, &screen, &files.pictures());
    refuses(cx, &screen, &[files.model()]);
}

#[gpui_kit::test]
fn nothing_changes_if_the_files_leave(cx: &mut TestAppContext) {
    let (knight, files) = (knight(), Files::new());
    let screen = project(cx, &knight);
    let before = screen.labels(cx);
    screen.drag_over(cx, &files.pictures());
    screen.sees(cx, &[PICTURES]);
    screen.drag_away(cx);
    assert_eq!(screen.labels(cx), before);
    assert_eq!(labels(&knight), ["front", "back"]);
}

#[gpui_kit::test]
fn a_file_that_is_no_picture_is_explained_as_in_the_dialog(cx: &mut TestAppContext) {
    let (knight, files) = (knight(), Files::new());
    let text = files.at("notes.png");
    fs::write(&text, "no picture").unwrap();
    let gone = files.at("gone.png");
    let screen = project(cx, &knight);
    for file in [text, gone] {
        screen.choose_files(cx, "add-picture", std::slice::from_ref(&file));
        let told = screen.labels(cx);
        land(cx, &screen, &files.pictures()[..1], PICTURE);
        land(cx, &screen, &[file], PICTURE);
        let name = told.iter().find(|l| l.contains(".png")).unwrap();
        screen.sees(cx, &[name.as_str()]);
    }
}

#[gpui_kit::test]
fn files_are_only_read(cx: &mut TestAppContext) {
    let (knight, files) = (knight(), Files::new());
    let content = |folder: &Path| -> Vec<_> {
        let mut all: Vec<_> = fs::read_dir(folder).unwrap().map(|f| f.unwrap()).collect();
        all.sort_by_key(|f| f.path());
        let read = |f: fs::DirEntry| (f.path(), fs::read(f.path()).ok());
        all.into_iter().map(read).collect()
    };
    let before = (content(files.folder.path()), content(&files.model()));
    let screen = projects(cx, &knight);
    land(cx, &screen, &[files.model()], MODEL);
    screen.click(cx, "take-picture");
    screen.settle(cx);
    land(cx, &screen, &files.pictures(), PICTURES);
    let after = (content(files.folder.path()), content(&files.model()));
    assert!(before == after);
}

#[gpui_kit::test]
fn nothing_is_taken_while_a_project_is_created(cx: &mut TestAppContext) {
    let (knight, files) = (knight(), Files::new());
    let screen = projects(cx, &knight);
    land(cx, &screen, &files.pictures()[..1], NEW);
    screen.input(cx, "Dragon");
    let landing = |desk: &paint_desktop::Desk| desk.landing(&files.pictures());
    let landed = screen.update(cx, |window, cx| {
        screen.desk.update(cx, |desk, cx| {
            desk.create_project(window, cx);
            landing(desk)
        })
    });
    assert_eq!(landed, Landing::Nothing);
    screen.settle(cx);
    assert_eq!(names(&knight), ["Dragon"]);
}

#[gpui_kit::test]
fn mixing_has_no_use_for_files(cx: &mut TestAppContext) {
    let (knight, files) = (knight(), Files::new());
    let screen = project(cx, &knight);
    for paths in [files.pictures().to_vec(), vec![files.model()]] {
        let landed = screen.desk.update(cx, |desk, _| {
            desk.state.place = Place::Mixing;
            desk.landing(&paths)
        });
        assert_eq!(landed, Landing::Nothing);
    }
}

#[gpui_kit::test]
fn nothing_is_taken_while_a_picture_of_a_model_is_taken(cx: &mut TestAppContext) {
    let (knight, files) = (knight(), Files::new());
    let screen = projects(cx, &knight);
    land(cx, &screen, &[files.model()], MODEL);
    let landed = screen.update(cx, |window, cx| {
        window.click("take-picture", cx);
        screen.desk.read(cx).landing(&files.pictures())
    });
    assert_eq!(landed, Landing::Nothing);
    screen.settle(cx);
}
