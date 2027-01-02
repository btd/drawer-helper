//! Squares of paints look like the paint, those of other colours are flat.

mod common;

use common::{
    core::{Card, cell, paint, store_in},
    *,
};
use gpui_kit::TestAppContext;
use paint_desktop::{look::paints, work::PaintId};
use serde_json::json;

const GOLD: &str = "Colour #C4905E, metal";

fn open_paint(cx: &mut TestAppContext, screen: &Screen, code: &str) {
    screen.input(cx, code);
    screen.settle(cx);
    screen.reach_and_press(cx, &format!("paint-Vallejo-{code}"));
    screen.settle(cx);
}

/// What is told of each square on the page.
fn squares(cx: &mut TestAppContext, screen: &Screen) -> Vec<String> {
    let labels = screen.labels(cx);
    let of_colour = |l: &String| l.contains("Colour #") || l.starts_with("No colour");
    labels.into_iter().filter(of_colour).collect()
}

#[gpui_kit::test]
fn a_metallic_shines_on_its_card_and_its_page(cx: &mut TestAppContext) {
    let knight = knight();
    own(&knight, &["72.056"]);
    let screen = shelf(cx, &data(&knight));
    let all = squares(cx, &screen);
    assert_eq!(all.iter().filter(|l| *l == GOLD).count(), 1, "{all:?}");
    assert!(all.iter().any(|l| !l.contains(',')), "{all:?}");
    open_paint(cx, &screen, "72.056");
    assert!(paints::kept() > 0);
    let all = squares(cx, &screen);
    // The card, the large field and the chart.
    assert_eq!(all.iter().filter(|l| *l == GOLD).count(), 2, "{all:?}");
    assert!(all.contains(&"Colour #F4E3C5, metal".to_owned()), "{all:?}");
}

#[gpui_kit::test]
fn an_effect_without_a_colour_is_crossed_out_on_its_look(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = shelf(cx, &data(&knight));
    screen.input(cx, "Dark Rust");
    screen.settle(cx);
    let all = squares(cx, &screen);
    assert!(all.contains(&"No colour, rough".to_owned()), "{all:?}");
}

#[gpui_kit::test]
fn in_a_project_only_paints_have_a_look(cx: &mut TestAppContext) {
    let knight = knight();
    let areas = json!([
        { "name": "axe", "paint": { "code": "72.056" } },
        { "name": "cloak", "colours": { "base": { "lab": [45, -2, -20] } } },
    ]);
    let stored = save_areas(&knight, "Orc", areas);
    let screen = open(cx, &knight, &stored);
    screen.settle(cx);
    let all = squares(cx, &screen);
    assert!(all.contains(&GOLD.to_owned()), "{all:?}");

    screen.click(cx, "step-base");
    screen.settle(cx);
    assert!(squares(cx, &screen).contains(&GOLD.to_owned()));

    screen.click(cx, "cannot-get-Vallejo-72.056");
    screen.settle(cx);
    let ways = squares(cx, &screen);
    // The colour that is wanted is no paint.
    let both = ways.iter().find(|l| l.starts_with("Wanted: ")).unwrap();
    let (wanted, instead) = both.split_once(". ").unwrap();
    assert!(!wanted.contains("metal"), "{both}");
    assert!(instead.ends_with(", metal"), "{both}");
}

#[gpui_kit::test]
fn a_mix_is_flat(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    screen.settle(cx);
    let all = squares(cx, &screen);
    assert!(
        !all.is_empty() && all.iter().all(|l| !l.contains(',')),
        "{all:?}"
    );
}

#[gpui_kit::test]
fn a_paint_to_buy_has_its_look(cx: &mut TestAppContext) {
    let knight = knight();
    let areas = json!([{ "name": "axe", "paint": { "code": "72.056" } }]);
    save_areas(&knight, "Orc", areas);
    let screen = start(cx, &data(&knight));
    screen.settle(cx);
    screen.click(cx, "shopping-list");
    screen.settle(cx);
    assert!(squares(cx, &screen).contains(&GOLD.to_owned()));
}

#[gpui_kit::test]
fn a_measured_metallic_is_shown_beside_its_estimate(cx: &mut TestAppContext) {
    let knight = knight();
    own(&knight, &["72.056"]);
    let folder = data(&knight);
    let card = Card::new()
        .patch(cell(0, 0), [128; 3])
        .patch(cell(1, 1), [150, 110, 70]);
    let photo = card.save(&folder, "card.png");
    let screen = shelf(cx, &folder);
    screen.click(cx, "refine");
    screen.choose_photo(cx, &photo);
    screen.click(cx, "neutral-grey");
    screen.click_photo(cx, cell(0, 0));
    screen.measure(cx, cell(1, 1), "72.056");
    screen.settle(cx);
    assert!(screen.mentions(cx, "Compared with the estimate: "));
    assert!(!screen.mentions(cx, "Compared with the chart: "));
    screen.sees(cx, &["Estimate", "Yours"]);
    let all = squares(cx, &screen);
    let both = all.iter().find(|l| l.starts_with("Estimate: ")).unwrap();
    assert_eq!(both.matches(", metal").count(), 2, "{both}");
    screen.click(cx, "save-photo");
    screen.settle(cx);
    let saved = paint(&store_in(&folder), "72.056");
    assert_eq!(saved.photos, 1);
    assert_eq!(PaintId::of(&saved).code, "72.056");
}

/// The window gets those back that were not seen for the longest time.
#[gpui_kit::test]
fn a_limited_number_of_pictures_is_kept(cx: &mut TestAppContext) {
    let knight = knight();
    let all = paint_core::catalogue::built_in().iter();
    let metallics = all.filter(|p| p.product_type.name() == "metallic");
    let codes: Vec<&str> = metallics.map(|p| p.code.as_str()).collect();
    assert!(codes.len() > paints::MOST_PICTURES);
    own(&knight, &codes);
    let screen = shelf(cx, &data(&knight));
    for _ in codes {
        screen.press(cx, "tab");
        assert!(paints::kept() <= paints::MOST_PICTURES);
    }
    assert!(paints::kept() > paints::MOST_PICTURES / 2);
}
