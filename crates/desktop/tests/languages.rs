//! The artificial test language shows texts that are not translated or do not fit.

mod common;

use std::fs;

use common::{FIND, Screen, data, knight, mark, start_in};
use gpui_kit::{TestAppContext, px};
use serde_json::json;

/// Names that are the same in every language.
const OWN: [&str; 3] = ["Vallejo", "English", "Русский"];

#[track_caller]
fn check(cx: &mut TestAppContext, screen: &Screen, own: &[String], width: f32) {
    let elements = screen.elements(cx);
    assert!(!elements.is_empty());
    for element in elements {
        let bounds = element.bounds();
        let label = element.label().unwrap_or_default();
        assert!(
            bounds.left() >= px(0.0) && bounds.right() <= px(width),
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

#[gpui_kit::test]
fn everything_is_translated_and_fits(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    mark(&knight, &stored, "cloak");
    let project = &stored.project;
    let mut own = vec![project.name.clone()];
    own.extend(project.areas.iter().map(|a| a.name().to_owned()));
    own.extend(project.pictures.iter().map(|p| p.label.clone()));
    own.extend(knight.paints.iter().map(|p| p.name.clone()));

    for width in [480.0, 700.0, 1100.0, 1440.0] {
        for place in [None, Some(stored.folder())] {
            let memory = json!({ "version": 1, "language": "en-XA", "project": place });
            fs::write(data(&knight).join("desktop.json"), memory.to_string()).unwrap();
            let screen = start_in(cx, &data(&knight), "en-XA", (width, 900.0));
            screen.wait_until(cx, "loading", |s, cx| {
                s.desk.read_with(cx, |desk, _| !desk.is_waiting())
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
                screen.click(cx, "add-new");
                screen.wait_until(cx, "asking", |s, cx| {
                    s.desk.read_with(cx, |desk, _| !desk.is_waiting())
                });
                check(cx, &screen, &own, width);
                screen.press(cx, "escape");
                screen.press(cx, "escape");
                screen.click(cx, "paint-Vallejo-72.021");
                check(cx, &screen, &own, width);
                screen.click(cx, "remove");
                screen.wait_until(cx, "removing", |s, cx| {
                    s.desk.read_with(cx, |desk, _| !desk.is_waiting())
                });
                check(cx, &screen, &own, width);
                screen.click(cx, "undo");
            }
        }
    }
}
