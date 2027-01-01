//! A colour that no owned paint comes close to: what the own paints are good at, and what to buy.

mod common;

use common::{core::knight::Knight, *};
use gpui_kit::TestAppContext;
use paint_core::{advice::Advice, plan::PlanStep};
use paint_desktop::state::Place;
use serde_json::json;

const NOTHING: &str = "Nothing you own is close to this.";
const SHADOW: &str = "#130747";
const GREEN: &str = "#00FF40";

/// Everything of the painter, and the page of the only step of an area with this colour.
fn open_far(cx: &mut TestAppContext, knight: &Knight, colour: &str) -> Screen {
    let area = json!([{ "name": "cloak", "steps": ["base"], "colours": { "base": colour } }]);
    let stored = save_areas(knight, "Far", area);
    let screen = open(cx, knight, &stored);
    screen.settle(cx);
    screen.reach_and_press(cx, "step-base");
    screen.settle(cx);
    screen
}

fn painter() -> Knight {
    let mut knight = knight();
    own(&knight, &core::PAINTER);
    knight.paints = core::store_in(&data(&knight)).paints().unwrap();
    knight
}

fn step(screen: &Screen, cx: &TestAppContext) -> PlanStep {
    cx.read(|cx| screen.desk.read(cx).state.plan_step().unwrap().clone())
}

fn has(screen: &Screen, cx: &mut TestAppContext, id: &str) -> bool {
    let ids = screen.elements(cx);
    ids.iter().any(|e| format!("{e:?}").contains(id))
}

#[gpui_kit::test]
fn own_ways_are_named_and_stand_above_what_to_buy(cx: &mut TestAppContext) {
    let knight = painter();
    let screen = open_far(cx, &knight, SHADOW);
    let result = step(&screen, cx).result;
    assert_eq!(result.advice, Advice::NotReachable);
    assert_eq!((result.alternatives.len(), result.closer.len()), (2, 2));
    screen.sees(
        cx,
        &[
            NOTHING,
            "From your paints",
            "Closest overall",
            "Closest in darkness",
            "Most vivid",
            "To buy",
            "Not owned",
            "In use",
        ],
    );
    screen.sees_not(cx, &["On your list"]);
    let mut first = None;
    for id in ["recipe-0", "recipe-1", "recipe-2", "closer-0", "closer-1"] {
        screen.reach(cx, id);
        let size = screen.find(cx, id).bounds().size;
        assert_eq!(*first.get_or_insert(size), size, "{id}");
    }
}

#[gpui_kit::test]
fn a_step_waits_for_a_paint_until_an_own_way_is_chosen(cx: &mut TestAppContext) {
    let knight = painter();
    let screen = open_far(cx, &knight, SHADOW);
    let offered = step(&screen, cx).result.closer.remove(1);
    let paint = offered.ingredients[0].paint.clone();
    screen.reach_and_press(cx, "closer-1");
    screen.settle(cx);
    let now = step(&screen, cx).result;
    assert_eq!(now.advice, Advice::Buy);
    assert!(
        now.suggested
            .unwrap()
            .paint
            .is_same(&paint.vendor, &paint.code)
    );
    screen.sees(cx, &["On your list", "Undo", "Can't get it"]);
    screen.sees_not(cx, &["In use"]);
    assert!(screen.mentions(cx, &format!("cloak – Base waits for {}.", paint.label())));
    assert!(screen.is_current(cx, "closer-1"));

    // Pressing it again changes nothing.
    let stored = knight.store.find("Far").unwrap();
    screen.reach_and_press(cx, "closer-1");
    screen.settle(cx);
    assert_eq!(knight.store.find("Far").unwrap().revision, stored.revision);

    screen.click(cx, "back");
    screen.sees(cx, &[NOTHING, "On your list", &paint.name]);
    screen.reach_and_press(cx, "step-base");
    screen.reach_and_press(cx, "recipe-0");
    screen.settle(cx);
    assert_eq!(step(&screen, cx).result.advice, Advice::NotReachable);
    screen.sees(cx, &["In use", NOTHING]);
    screen.sees_not(cx, &["On your list"]);
    screen.click(cx, "undo");
    screen.settle(cx);
    assert_eq!(step(&screen, cx).result.advice, Advice::Buy);
    screen.sees(cx, &["On your list"]);
}

#[gpui_kit::test]
fn a_paint_to_buy_for_a_mix_shows_its_drops(cx: &mut TestAppContext) {
    let knight = painter();
    let screen = open_far(cx, &knight, GREEN);
    let mix = step(&screen, cx).result.closer.remove(0);
    let [new, own] = mix.ingredients.as_slice() else {
        panic!("{mix:?}")
    };
    assert!(!new.paint.owned && own.paint.owned);
    screen.sees(cx, &[&new.paint.name, &own.paint.name]);
    let not_owned = |cx: &mut TestAppContext| {
        let labels = screen.labels(cx).into_iter();
        labels.filter(|l| l == "Not owned").count()
    };
    assert_eq!(not_owned(cx), step(&screen, cx).result.closer.len());
    screen.reach_and_press(cx, "closer-0");
    screen.settle(cx);
    let saved = knight.store.find("Far").unwrap().project;
    assert_eq!(saved.areas[0].steps[0].suggested_mix.len(), 2);

    // Bought now, so it is mixed.
    common::own(&knight, &[&new.paint.code]);
    screen.wait_until(cx, "the purchase", |s, cx| !s.shows(cx, "On your list"));
    let used = step(&screen, cx).result.recommended.unwrap();
    assert_eq!(used.ingredients.len(), 2);
}

#[gpui_kit::test]
fn nothing_to_buy_is_told(cx: &mut TestAppContext) {
    let knight = painter();
    let screen = open_far(cx, &knight, "#190E33");
    screen.sees(
        cx,
        &[
            NOTHING,
            "From your paints",
            "No paint you can buy gets closer.",
        ],
    );
    screen.sees_not(cx, &["To buy"]);
}

#[gpui_kit::test]
fn outside_of_a_project_a_paint_to_buy_is_only_shown(cx: &mut TestAppContext) {
    let knight = painter();
    let screen = shelf(cx, &data(&knight));
    screen.click(cx, "mix-colour");
    screen.click(cx, "colour-code");
    screen.input(cx, GREEN);
    screen.press(cx, "enter");
    screen.settle(cx);
    screen.sees(
        cx,
        &[NOTHING, "From your paints", "To buy", "Closest overall"],
    );
    assert!(!screen.mentions(cx, "darkness"), "the colour is bright");
    assert!(has(&screen, cx, "recipe-0") && !has(&screen, cx, "closer-0"));
    screen.reach_and_press(cx, "mix-own");
    let place = cx.read(|cx| screen.desk.read(cx).state.place);
    assert_eq!(place, Place::Mixing);
    screen.sees(cx, &[NOTHING]);
}

#[gpui_kit::test]
fn a_step_that_is_done_gets_nothing_to_buy(cx: &mut TestAppContext) {
    let knight = painter();
    let area = json!([{ "name": "cloak", "steps": ["base"], "colours": { "base": SHADOW } }]);
    let stored = save_areas(&knight, "Far", area);
    let stored = mark(&knight, &stored, "cloak");
    let screen = open(cx, &knight, &stored);
    screen.settle(cx);
    screen.reach_and_press(cx, "step-base");
    screen.settle(cx);
    screen.sees(cx, &["From your paints"]);
    screen.sees_not(cx, &["To buy", "No paint you can buy gets closer."]);
}
