//! What to do without a paint, on its page.

mod common;

use common::{
    core::{knight::Knight, store_in},
    *,
};
use gpui_kit::TestAppContext;
use paint_core::{
    catalogue::ResolvedPaint,
    mixer::KubelkaMunk,
    replacements::{Instead, WayKind, replace},
};
use serde_json::json;

fn open_paint(cx: &mut TestAppContext, screen: &Screen, paint: &ResolvedPaint) {
    screen.input(cx, &format!("{} {}", paint.vendor, paint.code));
    screen.click(cx, &format!("paint-{}-{}", paint.vendor, paint.code));
    screen.settle(cx);
}

fn paint(knight: &Knight, code: &str) -> ResolvedPaint {
    let paints = store_in(&data(knight)).paints().unwrap();
    paints.into_iter().find(|p| p.code == code).unwrap()
}

#[gpui_kit::test]
fn answers_as_the_agent_does(cx: &mut TestAppContext) {
    let knight = knight();
    let paints = store_in(&data(&knight)).paints().unwrap();
    let all = paints.iter().filter(|p| !p.owned && p.mixable && p.in_use);
    let mut found = all.map(|p| replace(&KubelkaMunk, &paints, p, &[]));
    let all_ways = found.find(|f| f.ways.len() == 3).unwrap();
    let no_mix = found.find(|f| !f.ways.is_empty() && f.way(WayKind::Mix).is_none());
    let screen = shelf(cx, &data(&knight));
    for found in [all_ways, no_mix.unwrap()] {
        open_paint(cx, &screen, &found.paint);
        let has_mix = found.way(WayKind::Mix).is_some();
        assert_eq!(screen.shows(cx, "Mix it"), has_mix);
        screen.sees(cx, &["Can't get it", "Wanted"]);
        let labels = screen.labels(cx);
        for way in &found.ways {
            let code = match &way.instead {
                Instead::Mix(recipes) => &recipes[0].ingredients[0].paint.code,
                Instead::Paint(paint) => &paint.code,
            };
            assert!(labels.contains(code), "{code} not in {labels:#?}");
        }
        // No step needs it, so nothing can be taken.
        let ids = screen.elements(cx);
        assert!(!ids.iter().any(|e| format!("{e:?}").contains("way-mix")));
        screen.press(cx, "escape");
        screen.press(cx, FIND);
        screen.press(cx, "escape");
    }
}

#[gpui_kit::test]
fn a_paint_that_a_step_needs_is_replaced_from_its_page(cx: &mut TestAppContext) {
    let knight = knight();
    let axe = json!([{ "name": "axe", "paint": { "code": "72.056" } }]);
    save_areas(&knight, "Orc", axe);
    let screen = shelf(cx, &data(&knight));
    open_paint(cx, &screen, &paint(&knight, "72.056"));
    screen.click(cx, "cannot-get-Vallejo-72.056");
    screen.settle(cx);
    assert!(paint(&knight, "72.056").unavailable);
    screen.click(cx, "way-same-series");
    screen.settle(cx);
    assert!(screen.mentions(cx, "Instead of Glorious Gold: "));
    screen.click(cx, "take-back");
    screen.settle(cx);
    screen.sees(cx, &["Another Vallejo"]);
    screen.click(cx, "cannot-get-Vallejo-72.056");
    screen.settle(cx);
    assert!(!paint(&knight, "72.056").unavailable);
    screen.sees(cx, &["Another Vallejo"]);
}

#[gpui_kit::test]
fn an_owned_paint_has_no_ways_without_it(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let screen = shelf(cx, dir.path());
    screen.input(cx, "vallejo 72.012");
    screen.click(cx, "paint-Vallejo-72.012");
    screen.wait_for(cx, "Another Game Color");
    screen.click(cx, "add");
    screen.wait_until(cx, "adding", |s, cx| s.mentions(cx, "is on your shelf."));
    screen.sees_not(cx, &["Can't get it", "Another Game Color"]);
}

#[gpui_kit::test]
fn the_ways_follow_the_shelf(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let screen = shelf(cx, dir.path());
    screen.input(cx, "vallejo 72.012");
    screen.click(cx, "paint-Vallejo-72.012");
    screen.wait_for(cx, "Another Game Color");
    screen.sees_not(cx, &["Mix it"]);
    let new = ["72.011"].map(|code| paint_core::shelf::NewPaint {
        paint: paint_core::catalogue::PaintRef {
            code: Some(code.into()),
            ..Default::default()
        },
        ..Default::default()
    });
    store_in(dir.path()).add(new.to_vec()).unwrap();
    screen.wait_for(cx, "Mix it");
}
