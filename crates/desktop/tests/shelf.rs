mod common;

use std::fs;

use common::*;
use gpui_kit::TestAppContext;
use paint_core::{
    catalogue::{PaintRef, ProductType},
    colour::Colour,
    shelf::{Details, NewPaint, PaintChange},
};
use serde_json::json;

/// Position of a text on the page.
#[track_caller]
fn at(labels: &[String], text: &str) -> usize {
    let found = labels.iter().position(|l| l.starts_with(text));
    found.unwrap_or_else(|| panic!("{text} not in {labels:#?}"))
}

#[gpui_kit::test]
fn groups_owned_paints_by_type_in_the_order_of_their_codes(cx: &mut TestAppContext) {
    let knight = knight();
    own(&knight, &["73.201"]);
    let screen = shelf(cx, &data(&knight));
    let labels = screen.labels(cx);
    let (matte, wash) = (at(&labels, "Matte"), at(&labels, "Wash"));
    assert!(matte < wash);
    assert_eq!(labels[wash + 1], "1");
    let codes: Vec<_> = labels[matte..wash]
        .iter()
        .filter(|l| l.starts_with("72.0") && l.len() == 6)
        .collect();
    assert!(codes.len() > 5 && codes.is_sorted(), "{codes:?}");
    screen.sees_not(cx, &["Not on your shelf", "Not owned"]);
}

#[gpui_kit::test]
fn every_paint_has_manufacturer_range_and_type_once(cx: &mut TestAppContext) {
    let knight = knight();
    own(&knight, &["73.201"]);
    let screen = shelf(cx, &data(&knight));
    screen.sees(cx, &["Vallejo Game Color, matte"]);
    let labels = screen.labels(cx);
    let wash = labels
        .iter()
        .find(|l| l.starts_with("Vallejo") && l.to_lowercase().contains("wash"));
    let wash = wash.expect("the wash").to_lowercase();
    assert_eq!(wash.matches("wash").count(), 1, "{wash}");
}

#[gpui_kit::test]
fn a_search_shows_owned_paints_first_and_the_number_of_others(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = shelf(cx, &data(&knight));
    screen.input(cx, "blue");
    let labels = screen.labels(cx);
    let own = labels.iter().position(|l| l == "Magic Blue").unwrap();
    assert!(own < at(&labels, "Not on your shelf"));
    assert!(labels.iter().any(|l| l == "Not owned"));
    assert!(
        labels.iter().any(|l| l.starts_with("24 of ")),
        "{labels:#?}"
    );
}

#[gpui_kit::test]
fn finds_types_in_the_language_of_the_app(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = start_in(cx, &data(&knight), "ru", (1440.0, 900.0));
    screen.refresh(cx);
    screen.press(cx, FIND);
    screen.input(cx, "проливка");
    screen.wait_for(cx, "Нет на полке");
    screen.wait_until(cx, "washes", |s, cx| s.mentions(cx, "Wash"));
    screen.input(cx, " black");
    screen.wait_until(cx, "the black wash", |s, cx| s.mentions(cx, "Black"));
}

#[gpui_kit::test]
fn paints_with_the_same_name_are_told_apart(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = shelf(cx, &data(&knight));
    screen.input(cx, "black");
    let labels = screen.labels(cx);
    let same: Vec<_> = labels.iter().filter(|l| l.starts_with("Black 7")).collect();
    assert!(same.len() > 2, "{labels:#?}");
}

#[gpui_kit::test]
fn a_paint_without_a_colour_says_so(cx: &mut TestAppContext) {
    let knight = knight();
    let varnish = NewPaint {
        paint: PaintRef {
            vendor: Some("Other".into()),
            code: Some("V1".into()),
            name: Some("Clear".into()),
        },
        details: Details {
            product_type: Some(ProductType::Varnish),
            ..Default::default()
        },
    };
    let store = core::store_in(&data(&knight));
    store.add(vec![varnish]).unwrap();
    let screen = shelf(cx, &data(&knight));
    screen.sees(cx, &["Varnish", "No colour"]);
    screen.reach_and_press(cx, "paint-Other-V1");
    screen.sees(cx, &["The colour is not known."]);
}

#[gpui_kit::test]
fn the_page_of_a_paint_says_where_its_colour_comes_from(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = shelf(cx, &data(&knight));
    screen.click(cx, "paint-Vallejo-72.021");
    screen.sees(
        cx,
        &["This colour comes from the chart of the manufacturer."],
    );

    let wanted = PaintRef {
        code: Some("72.021".into()),
        ..Default::default()
    };
    let change = paint_core::shelf::PaintChange {
        measured_colour: Some(Some(Colour::parse(&json!("#2a5fb0")).unwrap())),
        ..Default::default()
    };
    core::store_in(&data(&knight))
        .update(&wanted, change)
        .unwrap();
    screen.wait_for(cx, "This colour was given by hand.");
    screen.sees(cx, &["Chart", "Yours"]);
    assert!(screen.mentions(cx, "Compared with the chart: "));
    screen.press(cx, "escape");
    screen.sees_not(cx, &["given by hand"]);
}

#[gpui_kit::test]
fn an_empty_and_a_damaged_shelf_say_what_to_do(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let screen = shelf(cx, dir.path());
    screen.sees(cx, &["Your shelf is empty"]);
    fs::write(dir.path().join("shelf.json"), "{ not json").unwrap();
    screen.wait_until(cx, "the problem", |s, cx| s.mentions(cx, "is damaged"));
    assert!(screen.mentions(cx, "shelf.json"));
    fs::write(
        dir.path().join("shelf.json"),
        "{\"version\": 1, \"paints\": []}",
    )
    .unwrap();
    screen.wait_for(cx, "Your shelf is empty");
}

#[gpui_kit::test]
fn without_projects_the_list_leads_to_the_shelf(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = start(cx, &data(&knight));
    screen.wait_for(cx, "No projects yet");
    screen.click(cx, "to-shelf");
    screen.wait_for(cx, "Magic Blue");
    screen.sees_not(cx, &["Only for"]);
    screen.click(cx, "back");
    screen.sees(cx, &["No projects yet"]);
}

#[gpui_kit::test]
fn from_a_project_and_back(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    screen.click(cx, "area-1");
    screen.click(cx, "shelf");
    screen.wait_for(cx, "Magic Blue");
    let all = screen.labels(cx).len();
    screen.click(cx, "only-for");
    assert!(screen.is_current(cx, "only-for"));
    let labels = screen.labels(cx);
    assert!(labels.len() < all);
    screen.click(cx, "back");
    assert!(screen.is_current(cx, "area-1"));
}

#[gpui_kit::test]
fn the_search_is_reached_from_every_place(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    screen.press(cx, FIND);
    screen.wait_for(cx, "Magic Blue");
    screen.input(cx, "nothing like this");
    screen.sees(cx, &["No matches"]);
    screen.press(cx, "escape");
    screen.sees(cx, &["Magic Blue"]);
    // Still ready for the next word.
    screen.input(cx, "magic");
    screen.sees_not(cx, &["Dead Flesh"]);
}

#[gpui_kit::test]
fn the_keyboard_brings_hidden_paints_into_view(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = start_in(cx, &data(&knight), "en", (700.0, 600.0));
    screen.refresh(cx);
    screen.press(cx, FIND);
    screen.wait_for(cx, "Magic Blue");
    let start = screen.find(cx, "paint-Vallejo-72.001").bounds();
    // Past the types of paint too.
    for _ in 0..20 {
        screen.press(cx, "tab");
    }
    screen.refresh(cx);
    let focused = screen
        .elements(cx)
        .into_iter()
        .find(|e| matches!(e.try_focused(), Ok(Some(true))))
        .expect("something has the focus");
    let bounds = focused.bounds();
    assert!(bounds.bottom() <= gpui_kit::px(600.0), "{bounds:?}");
    assert!(screen.find(cx, "paint-Vallejo-72.001").bounds().top() < start.top());
}

#[gpui_kit::test]
fn an_opened_paint_stays_in_view(cx: &mut TestAppContext) {
    let knight = knight();
    let codes: Vec<String> = (1..=24).map(|n| format!("72.{n:03}")).collect();
    own(
        &knight,
        &codes.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    let height = gpui_kit::px(600.0);
    let screen = start_in(cx, &data(&knight), "en", (1440.0, 600.0));
    screen.refresh(cx);
    screen.press(cx, FIND);
    screen.wait_for(cx, "Magic Blue");
    let places = codes.iter().map(|code| format!("paint-Vallejo-{code}"));
    let lowest = places
        .filter(|id| screen.find(cx, id).bounds().bottom() <= height)
        .last()
        .expect("a card is in view");
    let before = screen.find(cx, &lowest).bounds();
    screen.click(cx, &lowest);
    screen.settle(cx);
    screen.refresh(cx);
    let after = screen.find(cx, &lowest).bounds();
    assert!(
        after.size.width != before.size.width,
        "the list is as wide as before"
    );
    assert!(after.bottom() <= height, "{after:?}");
}

#[gpui_kit::test]
fn a_type_is_switched_off_and_on(cx: &mut TestAppContext) {
    let knight = knight();
    own(&knight, &["73.201"]);
    let screen = shelf(cx, &data(&knight));
    screen.sees(cx, &["Kinds I use"]);
    screen.sees_not(cx, &["Not used"]);
    assert!(screen.is_current(cx, "kind-wash"));
    for off in ["kind-speedpaint", "kind-airbrush"] {
        assert!(!screen.is_current(cx, off), "{off}");
    }
    screen.reach_and_press(cx, "kind-wash");
    screen.settle(cx);
    assert!(!screen.is_current(cx, "kind-wash"));
    // The owned one stays where it was.
    screen.sees(cx, &["Wash", "Not used"]);
    screen.find(cx, "paint-Vallejo-73.201");
    let store = core::store_in(&data(&knight));
    assert!(store.read().unwrap().kinds_off.contains(&ProductType::Wash));

    screen.reach_and_press(cx, "kind-wash");
    screen.settle(cx);
    assert!(screen.is_current(cx, "kind-wash"));
    screen.sees_not(cx, &["Not used"]);
}

#[gpui_kit::test]
fn a_search_says_what_it_leaves_out_and_shows_it_when_asked(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = shelf(cx, &data(&knight));
    screen.input(cx, "magic blue");
    screen.sees(cx, &["1 more in kinds you don't use"]);
    screen.sees_not(cx, &["76.021"]);
    screen.reach_and_press(cx, "all-kinds");
    screen.sees(cx, &["76.021"]);
    screen.sees_not(cx, &["1 more in kinds you don't use"]);
    // Only for this search.
    screen.press(cx, FIND);
    screen.replace(cx, "magic blue ");
    screen.sees_not(cx, &["76.021"]);
}

#[gpui_kit::test]
fn a_line_names_the_few_paints_that_are_worth_a_swatch(cx: &mut TestAppContext) {
    const WORTH: &str = "Worth a swatch for your projects: ";
    let knight = knight();
    let screen = shelf(cx, &data(&knight));
    assert!(!screen.mentions(cx, WORTH));
    screen.sees(cx, &["Catalogue colour"]);

    // Someone else saves a project meanwhile.
    knight.save();
    screen.wait_until(cx, "the line", |s, cx| s.mentions(cx, WORTH));
    let paints = core::store_in(&data(&knight)).paints().unwrap();
    let worth = knight.store.worth_a_swatch(&paints).unwrap();
    let names: Vec<_> = worth.iter().map(|w| w.paint.name.as_str()).collect();
    let shown = names[..names.len().min(6)].join(", ");
    assert!(screen.mentions(cx, &format!("{WORTH}{shown}")));
    if names.len() > 6 {
        let more = format!("{shown} and {} more", names.len() - 6);
        assert!(screen.mentions(cx, &more));
    }
}

#[gpui_kit::test]
fn a_measured_colour_has_no_mark(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let of = |code: &str| PaintRef {
        code: Some(code.into()),
        ..Default::default()
    };
    let add = |code: &str| NewPaint {
        paint: of(code),
        ..Default::default()
    };
    let store = core::store_in(dir.path());
    store.add(vec![add("72.021")]).unwrap();
    let measured = PaintChange {
        measured_colour: Some(Some(Colour::Rgb([20, 60, 120]))),
        ..Default::default()
    };
    store.update(&of("72.021"), measured).unwrap();
    let screen = shelf(cx, dir.path());
    screen.sees(cx, &["Magic Blue"]);
    screen.sees_not(cx, &["Catalogue colour"]);
    store.add(vec![add("72.051")]).unwrap();
    screen.wait_for(cx, "Catalogue colour");
}

/// Estimated, without a paint that it is from, and measured.
#[gpui_kit::test]
fn the_page_of_a_metallic_says_that_its_colour_is_estimated(cx: &mut TestAppContext) {
    let knight = knight();
    own(&knight, &["72.056", "72.060"]);
    let screen = shelf(cx, &data(&knight));
    screen.sees(cx, &["Estimated colour"]);
    screen.reach_and_press(cx, "paint-Vallejo-72.056");
    let from = "Estimated from Vallejo 72.756 Glorious Gold.";
    screen.sees(cx, &[from, "Chart"]);
    assert!(!["Yours", "Estimate"].iter().any(|t| screen.shows(cx, t)));
    screen.reach_and_press(cx, "paint-Vallejo-72.060");
    screen.sees(cx, &["Estimated.", "Chart"]);

    screen.reach_and_press(cx, "paint-Vallejo-72.056");
    let wanted = PaintRef {
        code: Some("72.056".into()),
        ..Default::default()
    };
    let change = paint_core::shelf::PaintChange {
        measured_colour: Some(Some(Colour::parse(&json!("#805020")).unwrap())),
        ..Default::default()
    };
    core::store_in(&data(&knight))
        .update(&wanted, change)
        .unwrap();
    screen.wait_for(cx, "This colour was given by hand.");
    screen.sees(cx, &["Estimate", "Yours"]);
    screen.sees_not(cx, &[from]);
    assert!(!screen.shows(cx, "Chart"));
    assert!(screen.mentions(cx, "Compared with the estimate: "));
    assert!(screen.mentions(cx, "darker"));
}
