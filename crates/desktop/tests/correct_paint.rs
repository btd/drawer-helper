//! Name, range, type and colour of a paint are corrected.

mod common;

use common::{core::knight::Knight, *};
use gpui_kit::TestAppContext;
use paint_core::{
    catalogue::{ColourUsed, PaintRef, ProductType, ResolvedPaint},
    colour::Colour,
    shelf::{Details, PaintChange},
};
use serde_json::json;

const BLUE: &str = "72.021";
const PAGE: &str = "paint-Vallejo-72.021";

fn paint(knight: &Knight) -> ResolvedPaint {
    let paints = core::store_in(&data(knight)).paints().unwrap();
    paints.into_iter().find(|p| p.code == BLUE).unwrap()
}

/// As the agent would.
fn update(knight: &Knight, change: PaintChange) {
    let wanted = PaintRef {
        code: Some(BLUE.into()),
        ..Default::default()
    };
    let store = core::store_in(&data(knight));
    store.update(&wanted, change).unwrap();
}

fn hex(text: &str) -> Colour {
    Colour::parse(&json!(text)).unwrap()
}

fn correct(cx: &mut TestAppContext, knight: &Knight) -> Screen {
    let screen = shelf(cx, &data(knight));
    screen.click(cx, PAGE);
    screen.settle(cx);
    screen.click(cx, "correct");
    screen
}

#[gpui_kit::test]
fn corrects_name_range_and_type_and_takes_it_back(cx: &mut TestAppContext) {
    let knight = knight();
    let before = paint(&knight);
    let screen = correct(cx, &knight);
    screen.sees(cx, &["Correct a paint", "Name", "Range", "Type"]);
    assert!(screen.is_current(cx, "type-matte"));
    screen.desk_input(cx, "name", "Magic Blue New");
    screen.desk_input(cx, "range", "Game Color New");
    screen.click(cx, "type-satin");
    screen.reach_and_press(cx, "save-paint");
    screen.settle(cx);
    let after = paint(&knight);
    assert_eq!(after.name, "Magic Blue New");
    assert_eq!(after.range.as_deref(), Some("Game Color New"));
    assert_eq!(after.product_type, ProductType::Satin);
    assert_eq!(after.colour_used, before.colour_used);
    screen.sees(
        cx,
        &[
            "Vallejo 72.021 Magic Blue New is corrected.",
            "Vallejo Game Color New, satin",
        ],
    );
    // The page of the paint is shown again.
    screen.sees_not(cx, &["Correct a paint"]);

    screen.click(cx, "undo");
    screen.settle(cx);
    assert_eq!(paint(&knight), before);
    screen.sees(cx, &["Vallejo 72.021 Magic Blue is as it was before."]);
}

#[gpui_kit::test]
fn a_colour_by_hand_is_marked_and_can_be_removed(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = correct(cx, &knight);
    screen.desk_input(cx, "colour", "2a5fb0");
    screen.press(cx, "enter");
    screen.settle(cx);
    let own = paint(&knight);
    assert_eq!(own.measured_colour, Some(hex("#2a5fb0")));
    assert_eq!(own.colour_used, Some(ColourUsed::Measured));
    screen.sees(cx, &["This colour was given by hand.", "Chart", "Yours"]);

    screen.click(cx, "correct");
    screen.desk_input(cx, "colour", "");
    screen.press(cx, "backspace");
    screen.press(cx, "enter");
    screen.settle(cx);
    assert_eq!(paint(&knight).colour_used, Some(ColourUsed::Chart));
    screen.sees(
        cx,
        &["This colour comes from the chart of the manufacturer."],
    );

    screen.click(cx, "undo");
    screen.settle(cx);
    assert_eq!(paint(&knight).measured_colour, Some(hex("#2a5fb0")));
}

#[gpui_kit::test]
fn what_is_not_valid_is_told_and_saves_nothing(cx: &mut TestAppContext) {
    let knight = knight();
    let before = paint(&knight);
    let screen = correct(cx, &knight);
    screen.desk_input(cx, "colour", "blue");
    screen.reach_and_press(cx, "save-paint");
    screen.sees(
        cx,
        &["This is not a colour code. It looks like this: #2F6F73."],
    );
    screen.press(cx, "escape");
    screen.sees_not(cx, &["Correct a paint"]);

    screen.click(cx, "correct");
    screen.click(cx, "field-name");
    screen.replace(cx, " ");
    screen.press(cx, "enter");
    screen.sees(cx, &["Correct a paint", "Name is missing."]);
    assert_eq!(paint(&knight), before);
}

#[gpui_kit::test]
fn without_a_change_nothing_is_saved(cx: &mut TestAppContext) {
    let knight = knight();
    let file = data(&knight).join("shelf.json");
    let before = std::fs::read(&file).unwrap();
    let screen = correct(cx, &knight);
    screen.reach_and_press(cx, "save-paint");
    screen.sees_not(cx, &["Correct a paint", "corrected"]);
    assert_eq!(std::fs::read(&file).unwrap(), before);
}

#[gpui_kit::test]
fn a_change_by_someone_else_is_not_overwritten_unseen(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = correct(cx, &knight);
    screen.desk_input(cx, "name", "Mine");
    let name = |name: &str| PaintChange {
        details: Details {
            name: Some(name.into()),
            ..Default::default()
        },
        ..Default::default()
    };
    update(&knight, name("Theirs"));
    screen.press(cx, "enter");
    screen.settle(cx);
    assert_eq!(paint(&knight).name, "Theirs");
    screen.sees(
        cx,
        &[
            "Vallejo 72.021 Theirs was changed elsewhere in the meantime. \
           Save again to keep what you entered.",
        ],
    );
    screen.press(cx, "enter");
    screen.settle(cx);
    assert_eq!(paint(&knight).name, "Mine");

    // Another part does not disturb, and stays.
    screen.click(cx, "correct");
    screen.desk_input(cx, "range", "Old");
    update(&knight, name("Theirs again"));
    screen.press(cx, "enter");
    screen.settle(cx);
    let now = paint(&knight);
    assert_eq!(now.name, "Theirs again");
    assert_eq!(now.range.as_deref(), Some("Old"));

    // A correction that was changed since is not taken back.
    let range = Details {
        range: Some("New".into()),
        ..Default::default()
    };
    update(
        &knight,
        PaintChange {
            details: range,
            ..Default::default()
        },
    );
    screen.click(cx, "undo");
    screen.settle(cx);
    assert_eq!(paint(&knight).range.as_deref(), Some("New"));
    assert!(screen.mentions(cx, "was changed elsewhere in the meantime"));
}

#[gpui_kit::test]
fn a_warpaints_paint_is_corrected_and_keeps_its_series(cx: &mut TestAppContext) {
    let knight = knight();
    own(&knight, &["WP3003"]);
    let screen = shelf(cx, &data(&knight));
    screen.reach_and_press(cx, "paint-The Army Painter-WP3003");
    screen.settle(cx);
    screen.click(cx, "correct");
    screen.desk_input(cx, "name", "Uniform Gray");
    screen.desk_input(cx, "colour", "70757d");
    screen.reach_and_press(cx, "save-paint");
    screen.settle(cx);
    screen.sees(
        cx,
        &[
            "The Army Painter WP3003 Uniform Gray is corrected.",
            "The Army Painter Warpaints Fanatic, matte",
            "This colour was given by hand.",
        ],
    );
    let paints = core::store_in(&data(&knight)).paints().unwrap();
    let paint = paints.into_iter().find(|p| p.code == "WP3003").unwrap();
    assert_eq!(paint.measured_colour, Some(hex("#70757d")));
    assert_eq!(paint.range.as_deref(), Some("Warpaints Fanatic"));
}
