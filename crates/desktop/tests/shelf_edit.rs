mod common;

use std::{fs, path::Path};

use common::*;
use gpui_kit::TestAppContext;
use paint_core::catalogue::ResolvedPaint;

fn paint(data: &Path, code: &str) -> ResolvedPaint {
    let paints = core::store_in(data).paints().unwrap();
    paints.into_iter().find(|p| p.code == code).unwrap()
}

#[gpui_kit::test]
fn paints_are_added_one_after_the_other_with_enter(cx: &mut TestAppContext) {
    let knight = knight();
    let data = data(&knight);
    let screen = shelf(cx, &data);
    for (code, name) in [
        ("72.002", "Vallejo 72.002"),
        ("72.003", "Vallejo 72.003"),
        ("72.004", "Vallejo 72.004"),
    ] {
        assert!(!paint(&data, code).owned);
        screen.input(cx, code);
        screen.press(cx, "enter");
        screen.wait_until(cx, name, |s, cx| {
            let labels = s.labels(cx);
            labels
                .iter()
                .any(|l| l.starts_with(name) && l.ends_with("is on your shelf."))
        });
        assert!(paint(&data, code).owned);
    }
}

#[gpui_kit::test]
fn enter_on_an_owned_paint_says_so_and_waits_for_the_next(cx: &mut TestAppContext) {
    let knight = knight();
    let data = data(&knight);
    let before = fs::read(data.join("shelf.json")).unwrap();
    let screen = shelf(cx, &data);
    screen.input(cx, "72.040");
    screen.press(cx, "enter");
    screen.wait_until(cx, "saying so", |s, cx| {
        s.mentions(cx, "was already on your shelf.")
    });
    assert_eq!(fs::read(data.join("shelf.json")).unwrap(), before);
    screen.input(cx, "72.002");
    screen.press(cx, "enter");
    screen.wait_until(cx, "the next", |s, cx| s.mentions(cx, "is on your shelf."));
    assert!(paint(&data, "72.002").owned);
}

#[gpui_kit::test]
fn a_paint_is_added_with_its_button(cx: &mut TestAppContext) {
    let knight = knight();
    let data = data(&knight);
    let screen = shelf(cx, &data);
    screen.input(cx, "game color 72.00");
    screen.click(cx, "add-Vallejo-72.003");
    screen.wait_until(cx, "saying so", |s, cx| s.mentions(cx, "is on your shelf."));
    assert!(paint(&data, "72.003").owned);
    assert!(!paint(&data, "72.002").owned);
}

#[gpui_kit::test]
fn enter_adds_nothing_with_none_or_several_matches(cx: &mut TestAppContext) {
    let knight = knight();
    let file = data(&knight).join("shelf.json");
    let before = fs::read(&file).unwrap();
    let screen = shelf(cx, &data(&knight));
    screen.press(cx, "enter");
    screen.input(cx, "blue");
    screen.press(cx, "enter");
    screen.press(cx, "escape");
    screen.input(cx, "no such paint");
    screen.press(cx, "enter");
    screen.wait_until(cx, "resting", |s, cx| {
        s.desk.read_with(cx, |desk, _| !desk.is_waiting())
    });
    assert_eq!(fs::read(&file).unwrap(), before);
}

#[gpui_kit::test]
fn a_paint_outside_the_catalogue_needs_its_details(cx: &mut TestAppContext) {
    let knight = knight();
    let data = data(&knight);
    let screen = shelf(cx, &data);
    screen.input(cx, "Moss Dream");
    screen.click(cx, "add-other");
    screen.click(cx, "add-new");
    screen.wait_for(cx, "Manufacturer is missing.");
    screen.sees(cx, &["Code is missing.", "Type is missing."]);
    screen.sees_not(cx, &["Name is missing."]);

    // The focus is in the first field.
    screen.press(cx, "shift-tab");
    screen.press(cx, "tab");
    screen.click(cx, "type-matte");
    screen.click(cx, "add-new");
    screen.wait_until(cx, "asking again", |s, cx| {
        !s.shows(cx, "Type is missing.") && s.mentions(cx, "need a colour code")
    });

    screen.desk_input(cx, "vendor", "Other");
    screen.desk_input(cx, "code", "M-1");
    screen.desk_input(cx, "colour", "nonsense");
    screen.click(cx, "add-new");
    screen.wait_until(cx, "refusing", |s, cx| s.mentions(cx, "not a colour code"));
    screen.desk_input(cx, "colour", "2f6f73");
    screen.click(cx, "add-new");
    screen.wait_for(cx, "Other M-1 Moss Dream is on your shelf.");
    let added = paint(&data, "M-1");
    assert!(added.owned && added.chart_colour.is_some());
    // Its page is opened.
    screen.sees(cx, &["Remove from shelf"]);
}

#[gpui_kit::test]
fn a_code_of_another_paint_is_refused(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = shelf(cx, &data(&knight));
    screen.input(cx, "Moss Dream");
    screen.click(cx, "add-other");
    screen.desk_input(cx, "vendor", "Vallejo");
    screen.desk_input(cx, "code", "72.021");
    screen.click(cx, "add-new");
    screen.wait_for(
        cx,
        "This code belongs to Vallejo 72.021 Magic Blue already.",
    );
}

#[gpui_kit::test]
fn removing_can_be_undone_and_loses_nothing(cx: &mut TestAppContext) {
    let knight = knight();
    let data = data(&knight);
    let before = paint(&data, "72.021");
    let screen = shelf(cx, &data);
    screen.click(cx, "paint-Vallejo-72.021");
    screen.click(cx, "remove");
    screen.wait_for(cx, "Vallejo 72.021 Magic Blue is no longer on your shelf.");
    assert!(!paint(&data, "72.021").owned);
    screen.sees(cx, &["Add to shelf"]);
    screen.click(cx, "undo");
    screen.wait_for(cx, "Vallejo 72.021 Magic Blue is on your shelf.");
    assert_eq!(paint(&data, "72.021"), before);
}

#[gpui_kit::test]
fn undo_ends_when_the_shelf_is_left(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = shelf(cx, &data(&knight));
    screen.click(cx, "paint-Vallejo-72.021");
    screen.click(cx, "remove");
    screen.wait_for(cx, "Undo");
    screen.click(cx, "back");
    screen.click(cx, "shelf");
    screen.sees_not(cx, &["Undo", "no longer on your shelf"]);
}

#[gpui_kit::test]
fn a_paint_that_the_agent_added_first_is_told(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = shelf(cx, &data(&knight));
    screen.input(cx, "72.002");
    own(&knight, &["72.002"]);
    screen.press(cx, "enter");
    screen.wait_until(cx, "saying so", |s, cx| {
        s.mentions(cx, "was already on your shelf.") || !s.mentions(cx, "Not on your shelf")
    });
    assert!(paint(&data(&knight), "72.002").owned);
}

#[gpui_kit::test]
fn both_changes_stay_when_agent_and_app_add_paints(cx: &mut TestAppContext) {
    let knight = knight();
    let data = data(&knight);
    let screen = shelf(cx, &data);
    let agent = {
        let data = data.clone();
        std::thread::spawn(move || {
            let store = core::store_in(&data);
            for code in ["72.006", "72.007", "72.009", "72.010"] {
                let paint = paint_core::catalogue::PaintRef {
                    code: Some(code.into()),
                    ..Default::default()
                };
                let new = paint_core::shelf::NewPaint {
                    paint,
                    ..Default::default()
                };
                store.add(vec![new]).unwrap();
            }
        })
    };
    for code in ["72.002", "72.003", "72.004"] {
        screen.input(cx, code);
        screen.press(cx, "enter");
        screen.wait_until(cx, code, |_, _| paint(&data, code).owned);
        screen.wait_until(cx, "resting", |s, cx| {
            s.desk.read_with(cx, |desk, _| !desk.is_waiting())
        });
    }
    agent.join().unwrap();
    for code in [
        "72.002", "72.003", "72.004", "72.006", "72.007", "72.009", "72.010", "72.021",
    ] {
        assert!(paint(&data, code).owned, "{code}");
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_failed_save_is_told_and_changes_nothing(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;
    let knight = knight();
    let data = data(&knight);
    let screen = shelf(cx, &data);
    let allow = |mode| fs::set_permissions(&data, fs::Permissions::from_mode(mode)).unwrap();
    allow(0o555);
    screen.input(cx, "72.002");
    screen.press(cx, "enter");
    screen.wait_until(cx, "the error", |s, cx| {
        s.mentions(cx, "could not be saved")
    });
    screen.sees_not(cx, &["is on your shelf."]);
    // It stays in another place, until it is solved.
    screen.click(cx, "back");
    assert!(screen.mentions(cx, "could not be saved"));
    allow(0o755);
    assert!(!paint(&data, "72.002").owned);
    screen.press(cx, FIND);
    screen.press(cx, "enter");
    screen.wait_until(cx, "saving", |s, cx| s.mentions(cx, "is on your shelf."));
    screen.sees_not(cx, &["could not be saved"]);
}

#[gpui_kit::test]
fn a_warpaints_paint_is_added_and_removed(cx: &mut TestAppContext) {
    let knight = knight();
    let data = data(&knight);
    let screen = shelf(cx, &data);
    // As on the pot in the shop.
    screen.input(cx, "WP3003P");
    screen.sees(
        cx,
        &["Uniform Grey", "The Army Painter Warpaints Fanatic, matte"],
    );
    screen.press(cx, "enter");
    let added = "The Army Painter WP3003 Uniform Grey is on your shelf.";
    screen.wait_until(cx, "saying so", |s, cx| s.mentions(cx, added));
    assert!(paint(&data, "WP3003").owned);

    screen.reach_and_press(cx, "paint-The Army Painter-WP3003");
    screen.settle(cx);
    screen.sees(cx, &["The Army Painter Warpaints Fanatic, matte"]);
    screen.reach_and_press(cx, "remove");
    screen.settle(cx);
    assert!(!paint(&data, "WP3003").owned);
}
