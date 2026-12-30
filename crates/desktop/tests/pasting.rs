//! Copied pictures and files are used like dropped ones.

mod common;
#[path = "../../core/tests/models/mod.rs"]
mod shapes;

use std::{fs, io::Cursor, path::PathBuf};

use common::{core::knight::Knight, *};
use gpui_kit::{ClipboardEntry, ClipboardItem, ExternalPaths, Image, ImageFormat, TestAppContext};
use image::{Rgb, RgbImage};
use paint_desktop::state::Place;

const PASTE: &str = if cfg!(target_os = "macos") {
    "cmd-v"
} else {
    "ctrl-v"
};

fn picture(grey: u8, format: image::ImageFormat) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    let picture = RgbImage::from_pixel(64, 64, Rgb([grey, 120, 90]));
    picture.write_to(&mut bytes, format).unwrap();
    bytes.into_inner()
}

fn png(grey: u8) -> ClipboardEntry {
    let bytes = picture(grey, image::ImageFormat::Png);
    ClipboardEntry::Image(Image::from_bytes(ImageFormat::Png, bytes))
}

fn text(text: &str) -> ClipboardEntry {
    let item = ClipboardItem::new_string(text.into());
    item.into_entries().next().unwrap()
}

fn copy(cx: &mut TestAppContext, entries: Vec<ClipboardEntry>) {
    cx.write_to_clipboard(ClipboardItem { entries });
}

fn paste(cx: &mut TestAppContext, screen: &Screen) {
    screen.press(cx, PASTE);
    screen.settle(cx);
}

fn place(screen: &Screen, cx: &TestAppContext) -> Place {
    cx.read(|cx| screen.desk.read(cx).state.place)
}

fn labels(knight: &Knight, name: &str) -> Vec<String> {
    let pictures = knight.store.find(name).unwrap().project.pictures;
    pictures.into_iter().map(|p| p.label).collect()
}

fn projects(cx: &mut TestAppContext, knight: &Knight) -> Screen {
    let screen = start(cx, &data(knight));
    screen.settle(cx);
    screen
}

fn project(cx: &mut TestAppContext, knight: &Knight) -> Screen {
    let screen = open(cx, knight, &knight.save());
    screen.settle(cx);
    screen
}

#[gpui_kit::test]
fn a_picture_starts_a_project(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = projects(cx, &knight);
    copy(cx, vec![png(10)]);
    paste(cx, &screen);
    assert_eq!(place(&screen, cx), Place::Create);
    screen.sees(cx, &["Pasted picture"]);
    // The cursor is in the name now. Only a picture was copied, so it is used.
    copy(cx, vec![png(90)]);
    paste(cx, &screen);
    screen.sees(cx, &["Pasted picture", "Pasted picture 2"]);
    copy(cx, vec![text("Dragon")]);
    paste(cx, &screen);
    screen.click(cx, "create-project");
    screen.settle(cx);
    let made = labels(&knight, "Dragon");
    assert_eq!(made, ["Pasted picture", "Pasted picture 2"]);
}

#[gpui_kit::test]
fn an_open_project_takes_each_picture_once(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = project(cx, &knight);
    copy(cx, vec![png(10)]);
    paste(cx, &screen);
    assert_eq!(
        labels(&knight, "Knight"),
        ["front", "back", "Pasted picture"]
    );
    assert!(screen.is_current(cx, "picture-Pasted picture"));
    paste(cx, &screen);
    assert_eq!(labels(&knight, "Knight").len(), 3);
    assert!(screen.mentions(cx, "already"));
}

#[gpui_kit::test]
fn an_address_beside_the_picture_is_only_for_text_fields(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = projects(cx, &knight);
    // As browsers copy it.
    copy(cx, vec![text("Dragon"), png(10)]);
    paste(cx, &screen);
    screen.sees(cx, &["Pasted picture"]);
    paste(cx, &screen);
    screen.sees_not(cx, &["Pasted picture 2"]);
    screen.click(cx, "create-project");
    screen.settle(cx);
    assert_eq!(labels(&knight, "Dragon"), ["Pasted picture"]);
}

#[gpui_kit::test]
fn copied_files_are_used_like_dropped_ones(cx: &mut TestAppContext) {
    let knight = knight();
    let files = tempfile::tempdir().unwrap();
    let file = files.path().join("render.png");
    fs::write(&file, picture(10, image::ImageFormat::Png)).unwrap();
    let paths = |paths: Vec<PathBuf>| {
        ClipboardEntry::ExternalPaths(ExternalPaths(paths.into_iter().collect()))
    };
    let screen = project(cx, &knight);
    copy(cx, vec![paths(vec![file])]);
    paste(cx, &screen);
    assert_eq!(labels(&knight, "Knight"), ["front", "back", "render"]);
    let model = shapes::folder_with(&shapes::box_with_belt());
    copy(cx, vec![paths(vec![model.path().to_owned()])]);
    paste(cx, &screen);
    assert_eq!(place(&screen, cx), Place::Model);
    screen.sees(cx, &["Parts: 3 of 3 shown"]);
}

#[gpui_kit::test]
fn a_photo_is_measured_and_a_colour_is_chosen(cx: &mut TestAppContext) {
    let knight = knight();
    copy(cx, vec![png(10)]);
    // The cursor is in the search.
    let screen = shelf(cx, &data(&knight));
    paste(cx, &screen);
    assert_eq!(place(&screen, cx), Place::Refine);
    screen.find(cx, "photo");
    let screen = shelf(cx, &data(&knight));
    screen.click(cx, "mix-colour");
    paste(cx, &screen);
    assert!(screen.mentions(cx, "Pasted picture.png. Click a colour"));
}

#[gpui_kit::test]
fn nothing_usable_changes_nothing(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = project(cx, &knight);
    let before = screen.labels(cx);
    copy(cx, vec![text("a text")]);
    paste(cx, &screen);
    assert_eq!(screen.labels(cx), before);
    screen.click(cx, "shopping-list");
    screen.settle(cx);
    let before = screen.labels(cx);
    copy(cx, vec![png(10)]);
    paste(cx, &screen);
    assert_eq!(screen.labels(cx), before);
    assert_eq!(place(&screen, cx), Place::Shopping);
}

#[gpui_kit::test]
fn a_damaged_picture_is_explained(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = project(cx, &knight);
    let mut bytes = picture(10, image::ImageFormat::Png);
    bytes.truncate(60);
    let damaged = Image::from_bytes(ImageFormat::Png, bytes);
    copy(cx, vec![ClipboardEntry::Image(damaged)]);
    paste(cx, &screen);
    let says = screen.labels(cx);
    assert!(
        screen.mentions(cx, "The picture Pasted picture.png is damaged"),
        "{says:?}"
    );
    assert_eq!(labels(&knight, "Knight").len(), 2);
}

#[gpui_kit::test]
fn it_says_that_the_picture_is_being_read(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = projects(cx, &knight);
    screen.click(cx, "new-project");
    copy(cx, vec![png(10)]);
    screen.update(cx, |window, cx| {
        use gpui_kit::test::TestWindowExt as _;
        window.press(PASTE, cx);
    });
    let labels = screen.update(cx, |window, cx| {
        use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
        window.render_frame(cx);
        let labels = window.elements().into_iter();
        labels
            .filter_map(|e| Some(e.label()?.to_owned()))
            .collect::<Vec<_>>()
    });
    assert!(labels.iter().any(|l| l == "Loading…"), "{labels:?}");
    screen.settle(cx);
}
