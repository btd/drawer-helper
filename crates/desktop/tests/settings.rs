//! Looking after a project: its name, pictures, end, and black and white.

mod common;

use common::{core::knight::Knight, *};
use gpui_kit::TestAppContext;
use paint_core::{plan::PictureKind, projects::Stored};
use paint_desktop::state::Place;
use serde_json::json;

fn saved(knight: &Knight) -> Stored {
    knight.store.find("Knight").unwrap()
}

fn place(screen: &Screen, cx: &TestAppContext) -> Place {
    screen.desk.read_with(cx, |desk, _| desk.state.place)
}

/// The settings of the knight.
fn settings(cx: &mut TestAppContext, knight: &Knight) -> Screen {
    let screen = open(cx, knight, &saved(knight));
    screen.settle(cx);
    screen.click(cx, "edit-project");
    screen.settle(cx);
    assert_eq!(place(&screen, cx), Place::Settings);
    screen
}

fn labels(knight: &Knight) -> Vec<String> {
    let pictures = saved(knight).project.pictures;
    pictures.into_iter().map(|p| p.label).collect()
}

/// A picture that is not in the project yet.
fn other(knight: &Knight, name: &str, grey: u8) -> std::path::PathBuf {
    let file = knight.file(name);
    let picture = image::RgbImage::from_pixel(64, 64, image::Rgb([grey, 120, 90]));
    picture.save(&file).unwrap();
    file
}

/// Presses the button that asks for a file, wherever it is, and answers with this one.
fn choose(cx: &mut TestAppContext, screen: &Screen, file: std::path::PathBuf) {
    screen.reach_and_press(cx, "add-picture");
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|_| Some(vec![file]));
    screen.refresh(cx);
    screen.settle(cx);
}

fn undo(cx: &mut TestAppContext, screen: &Screen) {
    screen.reach_and_press(cx, "undo");
    screen.settle(cx);
}

#[gpui_kit::test]
fn a_project_is_renamed_finished_and_reopened(cx: &mut TestAppContext) {
    let knight = knight();
    knight.save();
    let screen = settings(cx, &knight);
    screen.reach(cx, "new-name");
    screen.replace(cx, "Paladin");
    screen.press(cx, "enter");
    screen.settle(cx);
    screen.sees(cx, &["The project is called Paladin now."]);
    assert!(knight.store.find("Paladin").is_ok());
    undo(cx, &screen);
    let before = saved(&knight).project;

    screen.reach_and_press(cx, "finish-project");
    screen.settle(cx);
    assert!(saved(&knight).project.finished);
    assert!(screen.is_current(cx, "finish-project"));
    screen.sees(cx, &["✓ Finished", "The project is finished."]);
    undo(cx, &screen);
    assert_eq!(saved(&knight).project, before);
    for finished in [true, false] {
        screen.reach_and_press(cx, "finish-project");
        screen.settle(cx);
        assert_eq!(saved(&knight).project.finished, finished);
    }
    screen.sees(cx, &["Mark as finished", "The project is open again."]);
}

#[gpui_kit::test]
fn a_picture_is_added_named_and_removed(cx: &mut TestAppContext) {
    let knight = knight();
    knight.save();
    let screen = settings(cx, &knight);
    let file = other(&knight, "side.png", 10);
    choose(cx, &screen, file.clone());
    assert_eq!(labels(&knight), ["front", "back", "side"]);
    screen.sees(cx, &["side", "The picture side is added."]);
    undo(cx, &screen);
    assert_eq!(labels(&knight), ["front", "back"]);

    choose(cx, &screen, file.clone());
    screen.reach_and_press(cx, "kind-progress-side");
    screen.settle(cx);
    assert!(screen.is_current(cx, "kind-progress-side"));
    assert_eq!(
        saved(&knight).project.pictures[2].kind,
        PictureKind::Progress
    );
    undo(cx, &screen);
    assert_eq!(
        saved(&knight).project.pictures[2].kind,
        PictureKind::Reference
    );

    // The field is ready for the name, and afterwards the button has the focus again.
    screen.reach_and_press(cx, "rename-side");
    screen.replace(cx, "Front");
    screen.press(cx, "enter");
    screen.sees(cx, &["This name is used already. Choose another one."]);
    screen.replace(cx, &"x".repeat(61));
    screen.press(cx, "enter");
    screen.sees(cx, &["This name is too long. Use at most 60 characters."]);
    screen.replace(cx, "left side");
    screen.press(cx, "enter");
    screen.settle(cx);
    assert_eq!(labels(&knight), ["front", "back", "left side"]);
    let rename = screen.find(cx, "rename-left side");
    assert_eq!(rename.try_focused(), Ok(Some(true)));
    undo(cx, &screen);
    assert_eq!(labels(&knight), ["front", "back", "side"]);
    screen.reach_and_press(cx, "rename-side");
    screen.press(cx, "escape");
    assert_eq!(place(&screen, cx), Place::Settings);
    screen.sees_not(cx, &["Cancel"]);

    // The same picture is there once, whatever its file is called.
    let copy = knight.file("copy.png");
    std::fs::copy(&file, &copy).unwrap();
    choose(cx, &screen, copy);
    screen.sees(cx, &["This picture is there already. It is called side."]);
    assert_eq!(labels(&knight).len(), 3);

    screen.reach_and_press(cx, "remove-picture-side");
    screen.settle(cx);
    assert_eq!(labels(&knight), ["front", "back"]);
    screen.press(cx, "enter");
    screen.settle(cx);
    assert_eq!(labels(&knight), ["front", "back", "side"], "undone");
}

#[gpui_kit::test]
fn a_picture_with_areas_stays(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let areas = stored.project.areas_in("front");
    assert!(areas.len() > 1);
    let screen = settings(cx, &knight);
    screen.reach_and_press(cx, "remove-picture-front");
    screen.settle(cx);
    assert!(screen.mentions(cx, "front stays, because these areas are outlined in it"));
    let labels_shown = screen.labels(cx);
    let told = labels_shown.iter().find(|l| l.contains("stays")).unwrap();
    assert!(areas.iter().all(|a| told.contains(a)), "{told}");
    assert_eq!(saved(&knight).revision, stored.revision);
}

#[gpui_kit::test]
fn pictures_are_also_added_beside_the_others(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open(cx, &knight, &knight.save());
    screen.settle(cx);
    let file = other(&knight, "side.png", 10);
    screen.choose_files(cx, "add-picture", &[file]);
    assert_eq!(labels(&knight), ["front", "back", "side"]);
    assert_eq!(place(&screen, cx), Place::Project);
    assert!(screen.is_current(cx, "picture-side"));
    let text = knight.file("text.png");
    std::fs::write(&text, "no picture").unwrap();
    screen.choose_files(cx, "add-picture", &[text]);
    assert!(screen.mentions(cx, "text.png"));
    assert_eq!(labels(&knight).len(), 3);
}

#[gpui_kit::test]
fn a_lost_picture_is_given_again(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let copies = knight.projects().join(stored.folder()).join("pictures");
    let own = &stored.project.pictures[0];
    let lost = std::fs::read_dir(&copies).unwrap().map(|f| f.unwrap());
    let mut lost = lost.filter(|f| f.file_name().to_string_lossy().contains(&own.id[..8]));
    std::fs::remove_file(lost.next().unwrap().path()).unwrap();
    let screen = open(cx, &knight, &stored);
    screen.settle(cx);
    assert!(screen.mentions(cx, "Add the original picture to the project again."));
    screen.choose_files(cx, "add-picture", &[knight.file("front.png")]);
    screen.settle(cx);
    screen.sees_not(cx, &["Add the original picture"]);
    assert!(saved(&knight).open_picture(own).is_ok());
}

#[gpui_kit::test]
fn deleting_asks_once(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    mark(&knight, &stored, "belt");
    let done = saved(&knight).project;
    let steps = done.areas.iter().flat_map(|a| &a.steps);
    let done = steps.filter(|s| s.done).count();
    let screen = settings(cx, &knight);
    screen.reach_and_press(cx, "delete-project");
    let steps = if done == 1 { "step" } else { "steps" };
    let asked =
        format!("Knight, its recipes and notes are lost, with {done} done {steps} and 2 pictures");
    assert!(screen.mentions(cx, &asked), "{:#?}", screen.labels(cx));
    // The focus is on what loses nothing.
    screen.press(cx, "enter");
    screen.sees_not(cx, &["are lost"]);
    screen.press(cx, "enter");
    assert!(screen.mentions(cx, &asked));
    screen.press(cx, "escape");
    screen.sees_not(cx, &["are lost"]);
    assert_eq!(place(&screen, cx), Place::Settings);

    screen.press(cx, "enter");
    screen.reach_and_press(cx, "delete-anyway");
    screen.settle(cx);
    assert_eq!(place(&screen, cx), Place::Projects);
    assert!(knight.store.find("Knight").is_err());
    screen.wait_for(cx, "No projects yet");
    screen.sees(cx, &["Knight is deleted."]);
    screen.sees_not(cx, &["no longer exists", "Undo"]);
}

#[gpui_kit::test]
fn a_changed_project_is_not_deleted(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = settings(cx, &knight);
    screen.reach_and_press(cx, "delete-project");
    screen.reach(cx, "delete-anyway");
    mark(&knight, &stored, "belt");
    screen.press(cx, "enter");
    screen.settle(cx);
    assert!(knight.store.find("Knight").is_ok());
    assert!(screen.mentions(cx, "Knight was changed elsewhere, so nothing was saved."));
    // The question tells what is done now.
    screen.sees_not(cx, &["0 done steps"]);
    screen.reach_and_press(cx, "delete-anyway");
    screen.settle(cx);
    assert!(knight.store.find("Knight").is_err());
}

#[gpui_kit::test]
fn the_agent_deletes_the_project_meanwhile(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = settings(cx, &knight);
    knight.store.delete("Knight", &stored.revision).unwrap();
    screen.wait_for(cx, "The project Knight no longer exists.");
    assert_eq!(place(&screen, cx), Place::Projects);
}

#[gpui_kit::test]
fn black_and_white_names_what_is_too_alike(cx: &mut TestAppContext) {
    let knight = knight();
    // Two greys of the same lightness, and one that differs.
    let area = |name: &str, base: &str| json!({ "name": name, "colours": { "base": base } });
    let areas = json!([
        area("cloak", "#777777"),
        area("belt", "#777777"),
        area("axe", "#EEEEEE")
    ]);
    let stored = save_areas(&knight, "Knight", areas);
    let screen = open(cx, &knight, &stored);
    screen.settle(cx);
    screen.click(cx, "grey-picture");
    screen.settle(cx);
    assert!(screen.is_current(cx, "grey-picture"));
    screen.sees_not(cx, &["Hard to tell apart"]);
    screen.click(cx, "grey-plan");
    screen.settle(cx);
    assert!(screen.is_current(cx, "grey-plan") && !screen.is_current(cx, "grey-picture"));
    assert!(screen.mentions(cx, "Hard to tell apart in black and white"));
    let labels = screen.labels(cx);
    let told = labels.iter().find(|l| l.contains("Hard to")).unwrap();
    assert!(told.contains("cloak") && told.contains("belt") && !told.contains("axe"));

    // It is the same while outlining, but not while pointing at a colour.
    screen.click(cx, "edit-area");
    screen.settle(cx);
    assert!(screen.is_current(cx, "grey-plan"));
    screen.reach_and_press(cx, "colour-from-picture");
    screen.sees_not(cx, &["Hard to tell apart", "lack and white"]);
    screen.press(cx, "escape");
    screen.reach_and_press(cx, "grey-plan");
    screen.settle(cx);
    assert!(!screen.is_current(cx, "grey-plan"));
}
