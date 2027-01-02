//! The artificial test language shows texts that are not translated or do not fit.

mod common;
#[path = "../../core/tests/models/mod.rs"]
mod shapes;

use std::{
    fs,
    path::{Path, PathBuf},
};

use common::{
    FIND, Screen,
    core::{
        self, Card, cell,
        photo_of::{self, Shot, photo_of_sheet, photo_with_mixes, photo_with_primer},
        write_mixes,
    },
    data, knight, mark, own, save_areas, sold_out, start_in, take_off,
};
use gpui_kit::{OwnedMenuItem, Role, TestAppContext, px, test::ElementSnapshot};
use paint_core::{colour::Lab, plan::Step};
use paint_desktop::{NAME, chrome::Chrome, look::foundation::PREVIEW, state::Place};
use serde_json::json;

/// Names that are the same in every language.
const OWN: [&str; 5] = ["Vallejo", "The Army Painter", "WP3", "English", "Русский"];

#[track_caller]
fn check(cx: &mut TestAppContext, screen: &Screen, own: &[String], width: f32) {
    let elements = screen.elements(cx);
    assert!(!elements.is_empty());
    // The previews of a project scroll sideways.
    let is_row = |e: &&ElementSnapshot| e.role() == Some(Role::RadioGroup);
    let rows = elements
        .iter()
        .filter(is_row)
        .filter(|e| e.bounds().size.height > PREVIEW);
    let rows: Vec<_> = rows.map(|e| e.bounds()).collect();
    for element in elements {
        let bounds = element.bounds();
        let label = element.label().unwrap_or_default();
        let is_scrolled = rows.iter().any(|row| {
            let is_in = bounds.top() >= row.top() && bounds.bottom() <= row.bottom();
            is_in && *row != bounds
        });
        assert!(
            is_scrolled || bounds.left() >= px(0.0) && bounds.right() <= px(width),
            "{label} does not fit into {width}: {bounds:?}"
        );
        let is_own = own.iter().any(|o| o == label) || OWN.iter().any(|o| label.contains(o));
        let is_text = label.chars().any(char::is_alphabetic);
        assert!(
            label.contains('⟦') || is_own || !is_text,
            "{label} is not translated"
        );
    }
}

fn card(dir: &Path) -> PathBuf {
    let card = Card::new()
        .patch(cell(0, 0), [128; 3])
        .patch(cell(1, 1), [150, 40, 40])
        .patch(cell(4, 4), [3; 3]);
    card.save(dir, "photo.png")
}

/// Goes through the states of refining, saves, and removes it again.
fn refine(
    cx: &mut TestAppContext,
    screen: &Screen,
    photo: &Path,
    check: impl Fn(&Screen, &mut TestAppContext),
) {
    screen.click(cx, "refine-paint");
    check(screen, cx);
    let heic = photo.with_extension("heic");
    fs::write(&heic, "not a picture").unwrap();
    screen.choose_photo(cx, &heic);
    check(screen, cx);
    screen.choose_photo(cx, photo);
    check(screen, cx);
    screen.click(cx, "neutral-paint");
    screen.click_photo(cx, cell(0, 0));
    check(screen, cx);
    screen.click(cx, "neutral-grey");
    screen.click_photo(cx, cell(0, 0));
    check(screen, cx);
    screen.click_photo(cx, cell(4, 4));
    check(screen, cx);
    screen.press(cx, "escape");
    screen.settle(cx);
    screen.click_photo(cx, cell(1, 1));
    check(screen, cx);
    screen.click_photo(cx, cell(1, 1));
    for text in ["1", "010", "vallejo 72.021"] {
        screen.replace(cx, text);
        check(screen, cx);
    }
    screen.press(cx, "enter");
    screen.settle(cx);
    screen.click(cx, "back");
    check(screen, cx);
    screen.click(cx, "save-changes");
    screen.settle(cx);
    check(screen, cx);
    screen.wait_until(cx, "the measurement", |s, cx| s.shows(cx, "photo.png"));
    check(screen, cx);
    fs::remove_file(photo.with_file_name("swatches.json")).unwrap();
}

/// Starts a project, and outlines its first area.
#[gpui_kit::test]
fn starting_a_project_is_translated_and_fits(cx: &mut TestAppContext) {
    for width in [480.0, 700.0, 1100.0, 1440.0] {
        let knight = knight();
        let mut own: Vec<_> = knight.paints.iter().map(|p| p.name.clone()).collect();
        own.extend(["Knight", "front", "back", "cloak"].map(String::from));
        let heic = knight.file("photo.heic");
        fs::write(&heic, "not a picture").unwrap();
        let screen = start_in(cx, &data(&knight), "en-XA", (width, 900.0));
        let check = |cx: &mut TestAppContext| check(cx, &screen, &own, width);
        screen.settle(cx);
        screen.click(cx, "new-project");
        check(cx);
        screen.click(cx, "create-project");
        check(cx);
        screen.choose_files(cx, "add-picture", &[heic]);
        check(cx);
        let files = ["front.png", "front.png", "back.png"].map(|f| knight.file(f));
        for count in [1, 2, 3] {
            screen.choose_files(cx, "add-picture", &files[count - 1..count]);
            check(cx);
        }
        screen.click(cx, "project-name");
        screen.input(cx, "Knight");
        screen.press(cx, "enter");
        screen.settle(cx);
        check(cx);
        screen.reach(cx, "area-name");
        screen.press(cx, "enter");
        check(cx);
        screen.click_in(cx, "canvas", 0.2, 0.5);
        screen.settle(cx);
        check(cx);
        screen.reach_and_press(cx, "tool-take-away");
        check(cx);
        screen.reach_and_press(cx, "tool-draw");
        for x in [0.6, 0.7, 0.8] {
            screen.click_in(cx, "canvas", x, x);
            check(cx);
        }
        screen.click(cx, "larger");
        check(cx);
        screen.reach_and_press(cx, "colour-from-picture");
        check(cx);
        screen.press(cx, "escape");
        screen.reach_and_press(cx, "colour-from-paint");
        check(cx);
        for text in ["zzz", "72.021"] {
            screen.replace(cx, text);
            check(cx);
        }
        screen.press(cx, "enter");
        check(cx);
        screen.reach(cx, "area-name");
        screen.input(cx, "cloak");
        screen.press(cx, "enter");
        check(cx);
        screen.settle(cx);
        check(cx);
        screen.click(cx, "back");
        check(cx);
    }
}

/// Opens a model, takes pictures, and shows in the settings what they show.
#[gpui_kit::test]
fn a_model_is_translated_and_fits(cx: &mut TestAppContext) {
    let folder = shapes::folder_with(&shapes::box_with_belt());
    fs::write(folder.path().join("broken.stl"), "nothing").unwrap();
    let above = tempfile::tempdir().unwrap();
    fs::create_dir(above.path().join("parts")).unwrap();
    shapes::write(&above.path().join("parts"), &shapes::for_printing());
    for width in [480.0, 700.0, 1100.0, 1440.0] {
        let knight = knight();
        let mut own: Vec<_> = knight.paints.iter().map(|p| p.name.clone()).collect();
        own.extend(["body", "belt-1", "belt-2", "arm", "head", "Vader"].map(String::from));
        own.extend([folder.path(), above.path()].map(|p| p.display().to_string()));
        own.push(above.path().join("parts").display().to_string());
        // The reason for a lost file comes from the system.
        own.push(fs::read(above.path().join("no")).unwrap_err().to_string());
        let screen = start_in(cx, &data(&knight), "en-XA", (width, 900.0));
        let check = |cx: &mut TestAppContext| check(cx, &screen, &own, width);
        screen.settle(cx);
        screen.click(cx, "new-project");
        screen.input(cx, "Vader");
        screen.reach_and_press(cx, "from-model");
        check(cx);
        screen.choose_files(cx, "choose-folder", &[above.path().to_owned()]);
        check(cx);
        screen.click(cx, "below-parts");
        screen.settle(cx);
        check(cx);
        screen.reach_and_press(cx, "other-files");
        screen.choose_files(cx, "choose-folder", &[folder.path().to_owned()]);
        check(cx);
        screen.reach_and_press(cx, "hide-part-body");
        screen.reach_and_press(cx, "part-colours");
        screen.reach_and_press(cx, "larger");
        screen.settle(cx);
        check(cx);
        for _ in 0..2 {
            screen.reach_and_press(cx, "take-picture");
            screen.settle(cx);
            check(cx);
        }
        screen.reach_and_press(cx, "model-done");
        screen.settle(cx);
        check(cx);
        screen.reach_and_press(cx, "colour-from-picture");
        check(cx);
        screen.press(cx, "escape");
        screen.settle(cx);
        // The next one has lost its shape.
        let projects = fs::read_dir(data(&knight).join("projects")).unwrap();
        let mut projects = projects.map(|f| f.unwrap().path());
        let project = projects.find(|p| p.is_dir()).unwrap();
        for file in fs::read_dir(project.join("pictures"))
            .unwrap()
            .map(|f| f.unwrap().path())
        {
            if file.to_string_lossy().ends_with("-shape.png") {
                fs::remove_file(file).unwrap();
            }
        }
        screen.press(cx, "escape");
        screen.settle(cx);
        let name = project.file_name().unwrap().to_string_lossy();
        screen.reach_and_press(cx, &format!("project-{name}"));
        screen.settle(cx);
        assert!(screen.is_current(cx, "tool-draw"));
        check(cx);
    }
}

#[gpui_kit::test]
fn correcting_is_translated_and_fits(cx: &mut TestAppContext) {
    for width in [480.0, 700.0, 1100.0, 1440.0] {
        let knight = knight();
        let mut own: Vec<_> = knight.paints.iter().map(|p| p.name.clone()).collect();
        let names = [
            "Knight", "front", "back", "cloak", "armour", "belt", "pack", "Thin",
        ];
        own.extend(names.map(String::from));
        let stored = knight.save();
        mark(&knight, &stored, "cloak");
        let memory = json!({ "version": 1, "language": "en-XA", "project": stored.folder() });
        fs::write(data(&knight).join("desktop.json"), memory.to_string()).unwrap();
        let screen = start_in(cx, &data(&knight), "en-XA", (width, 900.0));
        let check = |cx: &mut TestAppContext| check(cx, &screen, &own, width);
        screen.settle(cx);
        screen.reach_and_press(cx, "write-note");
        check(cx);
        screen.input(cx, "Thin");
        screen.press(cx, "tab");
        screen.press(cx, "enter");
        screen.settle(cx);
        check(cx);
        screen.reach_and_press(cx, "edit-area");
        screen.settle(cx);
        check(cx);
        for card in ["layers", "dry-brush", "edges"] {
            screen.reach_and_press(cx, card);
            screen.settle(cx);
            check(cx);
        }
        let chosen = screen.desk.read_with(cx, |desk, _| {
            desk.chosen_steps(desk.state.outlining().unwrap())
        });
        for (step, places) in [
            (Step::Highlight, "layers-places"),
            (Step::DryBrush, "dry-brush-places"),
            (Step::Edges, "edges-places"),
        ] {
            if chosen.contains(&step) {
                screen.reach_and_press(cx, places);
                screen.settle(cx);
                check(cx);
            }
        }
        screen.reach_and_press(cx, "save-area");
        screen.settle(cx);
        check(cx);
        // The belt is too small for highlights.
        screen.click(cx, "area-2");
        screen.reach_and_press(cx, "edit-area");
        screen.settle(cx);
        check(cx);
        screen.reach_and_press(cx, "show-highlights");
        check(cx);
        screen.press(cx, "escape");
        screen.settle(cx);
        screen.click(cx, "area-0");
        screen.reach_and_press(cx, "edit-project");
        check(cx);
        screen.reach(cx, "new-name");
        screen.replace(cx, " ");
        screen.press(cx, "enter");
        check(cx);
        screen.reach_and_press(cx, "later-cloak");
        screen.settle(cx);
        check(cx);
        screen.reach_and_press(cx, "remove-picture-front");
        check(cx);
        screen.reach_and_press(cx, "rename-back");
        check(cx);
        screen.press(cx, "escape");
        screen.reach_and_press(cx, "finish-project");
        screen.settle(cx);
        check(cx);
        screen.reach_and_press(cx, "delete-project");
        check(cx);
        screen.press(cx, "escape");
        screen.press(cx, "escape");
        screen.reach_and_press(cx, "grey-plan");
        screen.settle(cx);
        check(cx);
        screen.reach_and_press(cx, "edit-project");
        screen.reach_and_press(cx, "delete-project");
        screen.reach_and_press(cx, "delete-anyway");
        screen.settle(cx);
        check(cx);
    }
}

/// Another recipe and colour, and an own mix.
#[gpui_kit::test]
fn effects_are_translated_and_fit(cx: &mut TestAppContext) {
    for width in [480.0, 700.0, 1100.0, 1440.0] {
        let knight = knight();
        let mut own: Vec<_> = knight.paints.iter().map(|p| p.name.clone()).collect();
        own.extend(
            ["Knight", "front", "back", "cloak", "armour", "belt", "pack"].map(String::from),
        );
        let stored = knight.save();
        let memory = json!({ "version": 1, "language": "en-XA", "project": stored.folder() });
        fs::write(data(&knight).join("desktop.json"), memory.to_string()).unwrap();
        let screen = start_in(cx, &data(&knight), "en-XA", (width, 900.0));
        let check = |cx: &mut TestAppContext| check(cx, &screen, &own, width);
        screen.settle(cx);
        for effect in ["glaze", "chips", "rust", "mud", "blood"] {
            screen.reach_and_press(cx, "add-effect");
            screen.settle(cx);
            check(cx);
            screen.reach_and_press(cx, &format!("add-{effect}"));
            screen.settle(cx);
            check(cx);
            // Over two areas, one of which can be unsuited.
            screen.desk.update(cx, |desk, cx| {
                let own = desk.state.brushing_mut().unwrap();
                own.stroke(&[[0.2, 0.5], [0.8, 0.5]], 0.15);
                cx.notify();
            });
            screen.refresh(cx);
            screen.settle(cx);
            screen.reach_and_press(cx, "made-of-cloak");
            check(cx);
            screen.reach_and_press(cx, "material-cloth");
            screen.settle(cx);
            check(cx);
            if effect != "glaze" {
                let has_two = ["chips", "rust"].contains(&effect);
                let step = if has_two { "dark" } else { "main" };
                screen.reach_and_press(cx, &format!("effect-{effect}-{step}"));
                check(cx);
                screen.reach_and_press(cx, "colour-from-paint");
                check(cx);
                screen.press(cx, "escape");
            }
            screen.reach_and_press(cx, "save-effect");
            screen.settle(cx);
            check(cx);
        }
        screen.reach_and_press(cx, "clean");
        screen.settle(cx);
        check(cx);
    }
}

#[gpui_kit::test]
fn mixing_is_translated_and_fits(cx: &mut TestAppContext) {
    for width in [480.0, 700.0, 1100.0, 1440.0] {
        let knight = knight();
        let mut own: Vec<_> = knight.paints.iter().map(|p| p.name.clone()).collect();
        let names = ["Knight", "front", "back", "cloak", "armour", "belt", "pack"];
        own.extend(names.map(String::from));
        let stored = knight.save();
        let memory = json!({ "version": 1, "language": "en-XA", "project": stored.folder() });
        fs::write(data(&knight).join("desktop.json"), memory.to_string()).unwrap();
        let screen = start_in(cx, &data(&knight), "en-XA", (width, 900.0));
        let check = |cx: &mut TestAppContext| check(cx, &screen, &own, width);
        screen.settle(cx);
        screen.reach_and_press(cx, "step-base");
        screen.settle(cx);
        check(cx);
        screen.reach_and_press(cx, "step-point");
        screen.settle(cx);
        check(cx);
        screen.press(cx, "escape");
        screen.reach_and_press(cx, "step-paint");
        check(cx);
        screen.input(cx, "72.056");
        screen.press(cx, "enter");
        check(cx);
        screen.press(cx, "escape");
        screen.reach_and_press(cx, "mix-own");
        check(cx);
        let code = screen.desk.read_with(cx, |desk, _| {
            let mixing = desk.state.step.as_ref().unwrap().mixing.as_ref();
            mixing.unwrap().parts[0].paint.code.clone()
        });
        screen.reach(cx, &format!("plus-Vallejo-{code}"));
        for _ in 0..6 {
            screen.press(cx, "enter");
        }
        check(cx);
        screen.reach_and_press(cx, &format!("minus-Vallejo-{code}"));
        screen.reach_and_press(cx, "add-to-mix");
        check(cx);
        screen.press(cx, "escape");
        screen.reach_and_press(cx, "use-mix");
        screen.settle(cx);
        check(cx);
        screen.click(cx, "back");
        screen.reach_and_press(cx, "step-base");
        check(cx);
    }
}

/// A changed shelf and the shopping list.
#[gpui_kit::test]
fn any_colour_is_translated_and_fits(cx: &mut TestAppContext) {
    let knight = knight();
    let mut own: Vec<_> = knight.paints.iter().map(|p| p.name.clone()).collect();
    own.push("front.png".into());
    for width in [480.0, 700.0, 1100.0, 1440.0] {
        let screen = start_in(cx, &data(&knight), "en-XA", (width, 900.0));
        screen.settle(cx);
        screen.press(cx, FIND);
        screen.settle(cx);
        screen.click(cx, "mix-colour");
        check(cx, &screen, &own, width);
        screen.click(cx, "colour-code");
        for (code, is_code) in [("blue", false), ("#ff00ff", true), ("#1c3557", true)] {
            screen.replace(cx, code);
            screen.press(cx, "enter");
            screen.settle(cx);
            check(cx, &screen, &own, width);
            assert_eq!(screen.mentions(cx, "#2F6F73"), !is_code);
        }
        screen.click(cx, "colour-paint");
        check(cx, &screen, &own, width);
        screen.input(cx, "73.201");
        screen.press(cx, "enter");
        screen.settle(cx);
        check(cx, &screen, &own, width);
        screen.choose_files(cx, "colour-picture", &[knight.file("front.png")]);
        screen.click_in(cx, "canvas", 0.25, 0.5);
        screen.settle(cx);
        check(cx, &screen, &own, width);
        screen.reach_and_press(cx, "mix-own");
        check(cx, &screen, &own, width);
    }
}

#[gpui_kit::test]
fn buying_is_translated_and_fits(cx: &mut TestAppContext) {
    for width in [480.0, 700.0, 1100.0, 1440.0] {
        let knight = knight();
        let mut own: Vec<_> = knight.paints.iter().map(|p| p.name.clone()).collect();
        let names = ["Knight", "front", "back", "cloak", "armour", "belt", "pack"];
        own.extend(names.map(String::from));
        let stored = knight.save();
        take_off(&knight, "72.001");
        let memory = json!({ "version": 1, "language": "en-XA", "project": stored.folder() });
        fs::write(data(&knight).join("desktop.json"), memory.to_string()).unwrap();
        let screen = start_in(cx, &data(&knight), "en-XA", (width, 900.0));
        let check = |cx: &mut TestAppContext| check(cx, &screen, &own, width);
        screen.settle(cx);
        assert!(screen.mentions(cx, "Your shelf has changed"));
        check(cx);
        screen.reach_and_press(cx, "keep-offers");
        screen.settle(cx);
        check(cx);
        screen.click(cx, "shopping-list");
        screen.settle(cx);
        check(cx);
        screen.click(cx, "list-all");
        screen.settle(cx);
        screen.reach_and_press(cx, "copy-list");
        check(cx);
    }
}

#[gpui_kit::test]
fn a_colour_that_nothing_is_close_to_is_translated_and_fits(cx: &mut TestAppContext) {
    for width in [480.0, 700.0, 1100.0, 1440.0] {
        let mut knight = knight();
        own(&knight, &core::PAINTER);
        knight.paints = core::store_in(&data(&knight)).paints().unwrap();
        let mut names: Vec<_> = knight.paints.iter().map(|p| p.name.clone()).collect();
        names.extend(["Orc", "front", "ring", "gem"].map(String::from));
        let area = |name: &str, colour: &str| json!({ "name": name, "steps": ["base"], "colours": { "base": colour } });
        let areas = json!([area("ring", "#130747"), area("gem", "#00FF40")]);
        let stored = save_areas(&knight, "Orc", areas);
        let memory = json!({ "version": 1, "language": "en-XA", "project": stored.folder() });
        fs::write(data(&knight).join("desktop.json"), memory.to_string()).unwrap();
        let screen = start_in(cx, &data(&knight), "en-XA", (width, 900.0));
        let check = |cx: &mut TestAppContext| check(cx, &screen, &names, width);
        screen.settle(cx);
        check(cx);
        for area in [0, 1] {
            screen.update(cx, |window, cx| {
                let desk = screen.desk.clone();
                desk.update(cx, |desk, cx| desk.choose_area(area, window, cx));
            });
            screen.reach_and_press(cx, "step-base");
            screen.settle(cx);
            check(cx);
            screen.reach_and_press(cx, "closer-0");
            screen.settle(cx);
            check(cx);
            screen.click(cx, "back");
            check(cx);
        }
        screen.press(cx, FIND);
        screen.settle(cx);
        check(cx);
        screen.click(cx, "mix-colour");
        screen.click(cx, "colour-code");
        screen.replace(cx, "#130747");
        screen.press(cx, "enter");
        screen.settle(cx);
        check(cx);
    }
}

#[gpui_kit::test]
fn a_sold_out_paint_is_translated_and_fits(cx: &mut TestAppContext) {
    for width in [480.0, 700.0, 1100.0, 1440.0] {
        let mut knight = knight();
        let (paint, _) = sold_out(&mut knight);
        let mut own: Vec<_> = knight.paints.iter().map(|p| p.name.clone()).collect();
        own.extend(["Orc", "front", "ring"].map(String::from));
        let screen = start_in(cx, &data(&knight), "en-XA", (width, 900.0));
        let check = |cx: &mut TestAppContext| check(cx, &screen, &own, width);
        screen.settle(cx);
        screen.click(cx, "shopping-list");
        screen.settle(cx);
        check(cx);
        screen.click(cx, &format!("cannot-get-{}-{}", paint.vendor, paint.code));
        screen.settle(cx);
        check(cx);
        for way in ["way-mix", "way-same-series", "way-other-series"] {
            screen.reach_and_press(cx, way);
            screen.settle(cx);
            check(cx);
            screen.reach_and_press(cx, "take-back");
            screen.settle(cx);
            screen.wait_until(cx, "the list as it was", |s, cx| s.shows(cx, &paint.code));
            check(cx);
        }
        screen.press(cx, FIND);
        screen.settle(cx);
        screen.input(cx, "air");
        check(cx);
        screen.reach_and_press(cx, "all-kinds");
        check(cx);
        screen.press(cx, FIND);
        screen.replace(cx, &paint.code);
        screen.settle(cx);
        screen.reach_and_press(cx, &format!("paint-{}-{}", paint.vendor, paint.code));
        screen.settle(cx);
        check(cx);
    }
}

#[gpui_kit::test]
fn everything_is_translated_and_fits(cx: &mut TestAppContext) {
    let mut knight = knight();
    common::own(&knight, &["72.056", "72.059"]);
    let store = common::core::store_in(&data(&knight));
    let copper = paint_core::catalogue::PaintRef {
        code: Some("72.059".into()),
        ..Default::default()
    };
    let measured = paint_core::shelf::PaintChange {
        measured_colour: Some(Some(paint_core::colour::Colour::Hex("#8A4A2C".into()))),
        ..Default::default()
    };
    store.update(&copper, measured).unwrap();
    knight.paints = store.paints().unwrap();
    let stored = knight.save();
    mark(&knight, &stored, "cloak");
    let project = &stored.project;
    let mut own = vec![project.name.clone()];
    own.extend(project.areas.iter().map(|a| a.name().to_owned()));
    own.extend(project.pictures.iter().map(|p| p.label.clone()));
    own.extend(knight.paints.iter().map(|p| p.name.clone()));

    let photo = card(&data(&knight));
    own.push("photo.png".into());

    for width in [480.0, 700.0, 1100.0, 1440.0] {
        for place in [None, Some(stored.folder())] {
            let memory = json!({ "version": 1, "language": "en-XA", "project": place });
            fs::write(data(&knight).join("desktop.json"), memory.to_string()).unwrap();
            let screen = start_in(cx, &data(&knight), "en-XA", (width, 900.0));
            screen.wait_until(cx, "loading", |s, cx| {
                s.desk.read_with(cx, |desk, _| !desk.is_waiting())
            });
            // Otherwise this window can still replace the file that the next one starts with.
            screen.wait_until(cx, "remembering", |_, _| {
                let text = fs::read_to_string(data(&knight).join("desktop.json"));
                text.is_ok_and(|text| text.contains("recent"))
            });
            check(cx, &screen, &own, width);
            if place.is_some() {
                let shelf = |screen: &Screen, cx: &mut TestAppContext| {
                    screen.press(cx, FIND);
                    screen.wait_until(cx, "the shelf", |s, cx| {
                        s.desk.read_with(cx, |desk, _| !desk.is_waiting())
                    });
                };
                for area in 1..project.areas.len() {
                    screen.click(cx, &format!("area-{area}"));
                    check(cx, &screen, &own, width);
                }
                shelf(&screen, cx);
                check(cx, &screen, &own, width);
                screen.input(cx, "zzz");
                check(cx, &screen, &own, width);
                screen.click(cx, "add-other");
                screen.reach_and_press(cx, "add-new");
                screen.wait_until(cx, "asking", |s, cx| {
                    s.desk.read_with(cx, |desk, _| !desk.is_waiting())
                });
                check(cx, &screen, &own, width);
                screen.press(cx, "escape");
                screen.press(cx, "escape");
                screen.reach_and_press(cx, "paint-Vallejo-72.056");
                check(cx, &screen, &own, width);
                screen.click(cx, "close-side");
                screen.reach_and_press(cx, "paint-Vallejo-72.059");
                check(cx, &screen, &own, width);
                screen.click(cx, "close-side");
                screen.reach_and_press(cx, "paint-Vallejo-72.021");
                check(cx, &screen, &own, width);
                screen.click(cx, "correct");
                check(cx, &screen, &own, width);
                screen.desk_input(cx, "colour", "2a5fb");
                screen.press(cx, "enter");
                check(cx, &screen, &own, width);
                screen.replace(cx, "2a5fb0");
                screen.press(cx, "enter");
                screen.settle(cx);
                check(cx, &screen, &own, width);
                screen.click(cx, "undo");
                screen.settle(cx);
                check(cx, &screen, &own, width);
                screen.click(cx, "remove");
                screen.wait_until(cx, "removing", |s, cx| {
                    s.desk.read_with(cx, |desk, _| !desk.is_waiting())
                });
                check(cx, &screen, &own, width);
                screen.click(cx, "undo");
                screen.settle(cx);
                refine(cx, &screen, &photo, |screen, cx| {
                    check(cx, screen, &own, width);
                });
            }
        }
    }
}

#[gpui_kit::test]
fn the_parts_for_the_system_are_translated_and_fit(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let own = ["Knight".to_owned()];
    let files: Vec<PathBuf> = ["a.png", "b.png", "c.png"].map(PathBuf::from).into();
    for width in [480.0, 1440.0] {
        let size = (width, 900.0);
        let mut screen = start_in(cx, &data(&knight), "en-XA", size);
        screen.settle(cx);
        screen
            .desk
            .update(cx, |desk, _| desk.state.go(Place::Projects));
        for chrome in [Chrome::Mac, Chrome::Windows] {
            screen = screen.with_chrome(cx, chrome);
            check(cx, &screen, &own, width);
            for files in [&files[..], &files[..1], &["notes.txt".into()]] {
                screen.drag_over(cx, files);
                check(cx, &screen, &own, width);
                screen.drag_away(cx);
            }
        }
        screen.click(cx, &format!("project-{}", stored.folder()));
        screen.settle(cx);
        screen.click(cx, "edit-project");
        screen.reach(cx, "show-in-folder");
        let button = screen.find(cx, "show-in-folder");
        assert!(button.label().unwrap().contains('⟦'));
        screen.click(cx, "back");
        screen.click(cx, "back");
    }
    let mut menus = cx.update(|cx| cx.get_menus()).unwrap();
    assert_eq!(menus.remove(0).name, NAME);
    for menu in menus {
        assert!(menu.name.contains('⟦'), "{}", menu.name);
        for item in menu.items {
            if let OwnedMenuItem::Action { name, .. } = item {
                assert!(name.contains('⟦'), "{name}");
            }
        }
    }
}

#[gpui_kit::test]
fn a_printed_sheet_is_translated_and_fits(cx: &mut TestAppContext) {
    let boxes = [
        ("72.021", Some([40, 60, 150])),
        ("72.051", None),
        ("72.001", None),
    ];
    let plain = Shot::plain(1);
    let photos = [
        photo_of_sheet(&boxes, &plain),
        photo_with_primer(None, &boxes, &plain),
        photo_of_sheet(
            &boxes,
            &Shot {
                covered: Some(([176.0, 30.0], 12.0)),
                ..Shot::plain(1)
            },
        ),
    ];
    for width in [480.0, 700.0, 1100.0, 1440.0] {
        let knight = knight();
        own(&knight, &["72.021", "72.051", "72.001", "74.601"]);
        let names: Vec<_> = knight.paints.iter().map(|p| p.name.clone()).collect();
        let mut names: Vec<_> = names.into_iter().chain(["Grey".into()]).collect();
        names.extend(["Magic Blue", "Black", "Dead White"].map(String::from));
        let data = data(&knight);
        let screen = start_in(cx, &data, "en-XA", (width, 900.0));
        let check = |cx: &mut TestAppContext| check(cx, &screen, &names, width);
        screen.click(cx, "shelf");
        screen.settle(cx);
        screen.reach_and_press(cx, "swatch-sheet");
        screen.settle(cx);
        check(cx);
        screen.reach_and_press(cx, "box-Vallejo-72.021");
        screen.settle(cx);
        screen.reach_and_press(cx, "save-sheet");
        screen.settle(cx);
        check(cx);
        screen.press(cx, "escape");
        screen.reach_and_press(cx, "refine");
        for photo in &photos {
            let file = photo_of::save(photo, &data, "sheet.jpg");
            screen.update(cx, |_, cx| {
                screen.desk.update(cx, |desk, cx| desk.open_photo(file, cx));
            });
            screen.refresh(cx);
            screen.settle(cx);
            check(cx);
        }
    }
}

/// Ultramarine Blue, Camouflage Green and Scrofulous Brown.
const LONG: [&str; 3] = ["72.022", "72.031", "72.038"];

/// A painter with long names on the shelf and in projects.
fn long_names() -> (core::knight::Knight, Vec<String>) {
    let knight = knight();
    knight.save();
    own(&knight, &LONG);
    own(&knight, &["74.601"]);
    let paints = core::store_in(&data(&knight)).paints().unwrap();
    let mut names: Vec<_> = paints
        .into_iter()
        .filter(|p| p.owned)
        .map(|p| p.name)
        .collect();
    names.extend(["photo.png".into(), "mixes.jpg".into()]);
    (knight, names)
}

#[gpui_kit::test]
fn measuring_a_mix_is_translated_and_fits(cx: &mut TestAppContext) {
    for width in [480.0, 700.0, 1100.0, 1440.0] {
        let (knight, names) = long_names();
        let data = data(&knight);
        let photo = card(&data);
        let screen = start_in(cx, &data, "en-XA", (width, 900.0));
        let check = |cx: &mut TestAppContext| check(cx, &screen, &names, width);
        screen.click(cx, "shelf");
        screen.settle(cx);
        screen.reach_and_press(cx, "refine");
        screen.choose_photo(cx, &photo);
        screen.click(cx, "neutral-grey");
        screen.click_photo(cx, cell(0, 0));
        screen.click_photo(cx, cell(1, 1));
        check(cx);
        screen.reach_and_press(cx, "is-mix");
        check(cx);
        screen.reach_and_press(cx, "other-mix");
        check(cx);
        for code in LONG {
            if code != LONG[0] {
                screen.reach_and_press(cx, "add-to-mix");
            }
            screen.input(cx, code);
            check(cx);
            screen.press(cx, "enter");
            check(cx);
        }
        screen.reach_and_press(cx, "add-to-mix");
        check(cx);
        screen.reach_and_press(cx, "take-mix");
        screen.settle(cx);
        check(cx);
        screen.reach_and_press(cx, "save-photo");
        screen.settle(cx);
        check(cx);
    }
}

#[gpui_kit::test]
fn what_mixes_taught_is_translated_and_fits(cx: &mut TestAppContext) {
    let blue = Lab::new(35.0, 5.0, -40.0);
    let green = Lab::new(60.0, -50.0, 40.0);
    let [first, second, third] = LONG;
    let parts = |drops: [u8; 3]| vec![(first, drops[0]), (second, drops[1]), (third, drops[2])];
    let mixes = [
        (parts([4, 1, 1]), blue),
        (parts([1, 1, 4]), green),
        (vec![(first, 1), (second, 2)], blue),
        (vec![(first, 2), (third, 1)], Lab::new(40.0, 10.0, 10.0)),
    ];
    for width in [480.0, 700.0, 1100.0, 1440.0] {
        let (knight, names) = long_names();
        let data = data(&knight);
        write_mixes(&data, &mixes);
        let screen = start_in(cx, &data, "en-XA", (width, 900.0));
        let check = |cx: &mut TestAppContext| check(cx, &screen, &names, width);
        let mixes_are_loaded = |cx: &mut TestAppContext| {
            screen.wait_until(cx, "the mixes", |s, cx| {
                s.desk
                    .read_with(cx, |desk, _| !desk.state.mixes_of_paint().is_empty())
            });
        };
        screen.click(cx, "shelf");
        screen.settle(cx);
        for code in LONG {
            screen.reach_and_press(cx, &format!("paint-Vallejo-{code}"));
            mixes_are_loaded(cx);
            for mix in 0..3 {
                screen.reach(cx, &format!("remove-mix-{mix}"));
                check(cx);
            }
            screen.reach_and_press(cx, "close-side");
        }
        screen.reach_and_press(cx, &format!("paint-Vallejo-{first}"));
        mixes_are_loaded(cx);
        screen.reach_and_press(cx, "remove-mix-0");
        screen.settle(cx);
        check(cx);
        screen.reach_and_press(cx, "correct-mix-0");
        check(cx);
    }
}

#[gpui_kit::test]
fn a_sheet_with_mixes_is_translated_and_fits(cx: &mut TestAppContext) {
    let [first, second, third] = LONG;
    let photo = photo_with_mixes(
        &[(first, Some([40, 60, 150]))],
        &[
            (&[(first, 2), (second, 1), (third, 1)], Some([60, 70, 90])),
            (&[(first, 1), (second, 2), (third, 2)], None),
        ],
        &Shot::plain(1),
    );
    for width in [480.0, 700.0, 1100.0, 1440.0] {
        let (knight, names) = long_names();
        let data = data(&knight);
        let screen = start_in(cx, &data, "en-XA", (width, 900.0));
        let check = |cx: &mut TestAppContext| check(cx, &screen, &names, width);
        screen.click(cx, "shelf");
        screen.settle(cx);
        screen.reach_and_press(cx, "swatch-sheet");
        screen.settle(cx);
        for mix in [0, 1] {
            screen.reach_and_press(cx, &format!("box-mix-{mix}"));
            screen.settle(cx);
            check(cx);
        }
        screen.press(cx, "escape");
        screen.reach_and_press(cx, "refine");
        screen.choose_photo(cx, &photo_of::save(&photo, &data, "sheet.jpg"));
        screen.settle(cx);
        check(cx);
        screen.reach_and_press(cx, "change-1");
        check(cx);
    }
}
