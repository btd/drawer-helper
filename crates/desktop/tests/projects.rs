mod common;

use std::fs;

use common::*;
use gpui_kit::TestAppContext;
use paint_desktop::{
    look::foundation::{CARD, CARD_PICTURE},
    state::{Place, State},
};
use serde_json::json;

#[gpui_kit::test]
fn without_projects_it_says_how_to_start(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = start(cx, &data(&knight));
    screen.wait_for(cx, "No projects yet");
    let labels = screen.labels(cx);
    assert!(labels.iter().any(|l| l.starts_with("Start with a picture")));
    screen.click(cx, "new-project");
    screen.sees(cx, &["New project"]);
}

#[gpui_kit::test]
fn lists_projects_and_finished_ones_last(cx: &mut TestAppContext) {
    let knight = knight();
    let done = knight.save_simple("Dragon");
    mark(&knight, &done, "cloak");
    let stored = change(&knight, &knight.store.find("Dragon").unwrap(), |p| {
        p.finished = true
    });
    assert!(stored.project.finished);
    let started = knight.save();
    mark(&knight, &started, "belt");
    let screen = start(cx, &data(&knight));
    // Both have the same picture.
    screen.wait_for_pictures(cx, 1);
    let labels = screen.labels(cx);
    let at = |text: String| labels.iter().position(|l| *l == text).expect(&text);
    assert!(at("Knight".into()) < at("Dragon. Finished".into()));
    assert!(!screen.mentions(cx, "done"), "the mini shows it");
}

#[gpui_kit::test]
fn opens_a_project_and_goes_back(cx: &mut TestAppContext) {
    let knight = knight();
    let folder = knight.save().folder();
    let screen = start(cx, &data(&knight));
    screen.wait_for_pictures(cx, 1);
    screen.click(cx, &format!("project-{folder}"));
    screen.wait_for(cx, "Shadow");
    screen.click(cx, "back");
    let place = cx.read(|cx| screen.desk.read(cx).state.place);
    assert_eq!(place, Place::Projects);
    screen.sees(cx, &["Knight"]);
}

#[gpui_kit::test]
fn a_damaged_project_does_not_hide_the_others(cx: &mut TestAppContext) {
    let knight = knight();
    knight.save();
    let broken = knight.projects().join("broken");
    fs::create_dir(&broken).unwrap();
    fs::write(broken.join("project.json"), "{ not json").unwrap();
    let screen = start(cx, &data(&knight));
    screen.wait_for_pictures(cx, 1);
    let labels = screen.labels(cx);
    let told = |l: &String| l.contains("broken") && l.contains("is damaged");
    assert!(labels.iter().any(told), "{labels:#?}");
}

#[gpui_kit::test]
fn starts_with_the_last_project(cx: &mut TestAppContext) {
    let knight = knight();
    let folder = knight.save().folder();
    let first = start(cx, &data(&knight));
    first.wait_for_pictures(cx, 1);
    first.click(cx, &format!("project-{folder}"));
    let file = data(&knight).join("desktop.json");
    first.wait_until(cx, "remembering", |_, _| {
        let project = format!("\"project\": \"{folder}\"");
        fs::read_to_string(&file).is_ok_and(|text| text.contains(&project))
    });
    let second = start(cx, &data(&knight));
    second.wait_for(cx, "Shadow");
    let place = cx.read(|cx| second.desk.read(cx).state.place);
    assert_eq!(place, Place::Project);
}

#[gpui_kit::test]
fn says_when_the_last_project_is_gone(cx: &mut TestAppContext) {
    let knight = knight();
    let text = r#"{ "version": 1, "project": "gone-2026-01-01" }"#;
    fs::write(data(&knight).join("desktop.json"), text).unwrap();
    let screen = start(cx, &data(&knight));
    screen.wait_for(cx, "The project you opened last no longer exists.");
    let place = cx.read(|cx| screen.desk.read(cx).state.place);
    assert_eq!(place, Place::Projects);
    screen.click(cx, "close-0");
    screen.sees_not(cx, &["no longer exists"]);
}

#[gpui_kit::test]
fn the_language_changes_at_once_and_is_remembered(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = start(cx, &data(&knight));
    screen.wait_for(cx, "No projects yet");
    screen.click(cx, "language-ru");
    screen.sees(cx, &["Проектов пока нет"]);
    let file = data(&knight).join("desktop.json");
    screen.wait_until(cx, "remembering", |_, _| {
        fs::read_to_string(&file).is_ok_and(|text| text.contains("\"ru\""))
    });
    let next = start(cx, &data(&knight));
    next.wait_for(cx, "Проектов пока нет");
    // The choice is on every page.
    next.click(cx, "shelf");
    next.sees(cx, &["Полка"]);
    next.reach_and_press(cx, "language-en");
    next.sees(cx, &["Shelf"]);
}

#[gpui_kit::test]
fn every_project_has_a_card_with_a_large_picture(cx: &mut TestAppContext) {
    let knight = knight();
    let whole = knight.save();
    let gem = json!([{ "name": "gem", "colours": { "base": "#2F6F73" } }]);
    let without = save_areas(&knight, "Without", gem);
    let without = change(&knight, &without, |p| p.pictures.clear());
    let damaged = knight.save_simple("Damaged");
    fs::write(picture_file(&knight, &damaged, 0), "no").unwrap();
    let screen = start(cx, &data(&knight));
    screen.settle(cx);
    for stored in [&whole, &without, &damaged] {
        let id = format!("project-{}", stored.folder());
        let card = screen.find(cx, &id).bounds().size;
        assert!(
            card.height >= CARD_PICTURE && card.width >= CARD,
            "{card:?}"
        );
        screen.click(cx, &id);
        let place = cx.read(|cx| screen.desk.read(cx).state.place);
        assert_eq!(place, Place::Project);
        screen.settle(cx);
        screen.click(cx, "back");
    }
}

#[test]
fn the_name_of_a_deleted_project_is_free_at_once() {
    let knight = knight();
    let stored = knight.save();
    let mut state = State::default();
    state.listed(Ok(knight.store.list().unwrap()));
    assert_eq!(state.project_names().collect::<Vec<_>>(), ["Knight"]);
    let deleted = knight.store.delete("Knight", &stored.revision).unwrap();
    state.deleted(1, Ok(deleted));
    assert_eq!(state.project_names().count(), 0);
}
