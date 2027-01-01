//! Effects are brushed onto the pictures of a project.

mod common;

use common::{
    core::knight::{ARMOUR, CLOAK, Knight, on},
    *,
};
use gpui_kit::TestAppContext;
use paint_core::{
    effects::{Effect, HowMuch, Material},
    plan::Step,
    project::{ProjectEffect, StepAt},
    projects::Stored,
};
use paint_desktop::state::{Brushing, Place};
use serde_json::{Value, json};

const HOW: &str = "Brush over the picture where you want it.";

fn place(screen: &Screen, cx: &TestAppContext) -> Place {
    cx.read(|cx| screen.desk.read(cx).state.place)
}

fn saved(knight: &Knight) -> Stored {
    knight.store.list().unwrap().projects.remove(0)
}

fn effects(knight: &Knight) -> Vec<ProjectEffect> {
    saved(knight).project.effects
}

fn draft<T>(screen: &Screen, cx: &TestAppContext, read: impl FnOnce(&Brushing) -> T) -> T {
    cx.read(|cx| read(screen.desk.read(cx).state.brushing().unwrap()))
}

fn strokes(screen: &Screen, cx: &TestAppContext) -> usize {
    draft(screen, cx, |own| own.strokes().len())
}

/// A cloak of cloth and armour of metal.
fn made_of(cloak: &str, armour: &str) -> Value {
    let mut areas = [on("front", "cloak", CLOAK), on("front", "armour", ARMOUR)];
    areas[0]["material"] = cloak.into();
    areas[1]["material"] = armour.into();
    areas.into()
}

fn painted(cx: &mut TestAppContext, knight: &Knight) -> Screen {
    let stored = save_areas(knight, "Knight", made_of("cloth", "metal"));
    let screen = open(cx, knight, &stored);
    screen.settle(cx);
    screen
}

fn add(cx: &mut TestAppContext, screen: &Screen, effect: &str) {
    screen.reach_and_press(cx, "add-effect");
    screen.settle(cx);
    screen.reach_and_press(cx, &format!("add-{effect}"));
    screen.settle(cx);
    assert_eq!(place(screen, cx), Place::Effect);
}

fn done(cx: &mut TestAppContext, screen: &Screen) {
    screen.reach_and_press(cx, "save-effect");
    screen.wait_until(cx, "the project", |s, cx| place(s, cx) == Place::Project);
    screen.settle(cx);
}

fn on_armour(cx: &mut TestAppContext, screen: &Screen) {
    screen.brush(cx, [0.6, 0.2], [0.9, 0.7]);
}

#[gpui_kit::test]
fn two_presses_and_a_stroke_show_the_first_effect(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = painted(cx, &knight);
    screen.click(cx, "add-effect");
    screen.settle(cx);
    screen.sees(cx, &["Glaze. Bright colours", "Rust. Metal"]);
    screen.click(cx, "add-rust");
    screen.settle(cx);
    screen.sees(cx, &[HOW, "How much", "Made of"]);
    assert!(draft(&screen, cx, |own| own.layers.is_empty()));
    on_armour(cx, &screen);
    assert_eq!(strokes(&screen, cx), 1);
    assert_eq!(draft(&screen, cx, |own| own.layers.len()), 1);
    screen.sees_not(cx, &[HOW]);
    done(cx, &screen);
    let own = effects(&knight);
    assert_eq!(own.len(), 1);
    assert_eq!(
        (own[0].effect, own[0].how_much),
        (Effect::Rust, HowMuch::Some)
    );
    assert_eq!(own[0].steps.len(), 2);
    screen.sees(cx, &["Effect Rust is added.", "With effects", "Clean"]);
}

#[gpui_kit::test]
fn an_effect_is_changed_erased_and_taken_back(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = painted(cx, &knight);
    add(cx, &screen, "mud");
    on_armour(cx, &screen);
    screen.brush(cx, [0.1, 0.5], [0.4, 0.5]);
    assert_eq!(strokes(&screen, cx), 2);
    screen.click(cx, "undo-stroke");
    screen.settle(cx);
    assert_eq!(strokes(&screen, cx), 1);
    screen.reach_and_press(cx, "a-lot");
    screen.settle(cx);
    done(cx, &screen);
    assert_eq!(effects(&knight)[0].how_much, HowMuch::Lot);

    screen.reach_and_press(cx, "effect-mud");
    screen.settle(cx);
    assert!(draft(&screen, cx, |own| !own.can_undo()));
    screen.click(cx, "erase");
    for row in 0..14 {
        let y = 0.02 + 0.074 * f64::from(row);
        screen.brush(cx, [0.02, y], [0.98, y]);
    }
    done(cx, &screen);
    assert!(effects(&knight).is_empty());
    screen.reach_and_press(cx, "undo");
    screen.settle(cx);
    assert_eq!(effects(&knight)[0].places[0].strokes.len(), 1);
}

#[gpui_kit::test]
fn nothing_is_saved_without_a_stroke_and_a_visit_is_kept(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = painted(cx, &knight);
    add(cx, &screen, "blood");
    done(cx, &screen);
    assert!(effects(&knight).is_empty());

    add(cx, &screen, "blood");
    on_armour(cx, &screen);
    screen.click(cx, "back");
    screen.settle(cx);
    assert!(effects(&knight).is_empty());
    add(cx, &screen, "blood");
    assert_eq!(strokes(&screen, cx), 1);
    done(cx, &screen);
    screen.reach_and_press(cx, "effect-blood");
    screen.settle(cx);
    screen.reach_and_press(cx, "remove-effect");
    screen.wait_until(cx, "the project", |s, cx| place(s, cx) == Place::Project);
    assert!(effects(&knight).is_empty());
}

#[gpui_kit::test]
fn a_material_decides_where_an_effect_lies(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = painted(cx, &knight);
    add(cx, &screen, "rust");
    screen.brush(cx, [0.2, 0.5], [0.8, 0.5]);
    screen.sees(cx, &["Skipped: cloak (cloth).", "cloak. Not here: cloth"]);
    screen.sees(cx, &["armour. Metal"]);
    screen.reach_and_press(cx, "made-of-cloak");
    screen.settle(cx);
    screen.reach_and_press(cx, "material-metal");
    screen.settle(cx);
    screen.sees_not(cx, &["Skipped: cloak (cloth)."]);
    screen.sees(cx, &["cloak. Metal"]);
    done(cx, &screen);
    let now = saved(&knight).project;
    assert_eq!(now.areas[0].input.material, Some(Material::Metal));
}

#[gpui_kit::test]
fn what_suits_nothing_can_still_be_opened(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = save_areas(&knight, "Knight", made_of("cloth", "fur"));
    let screen = open(cx, &knight, &stored);
    screen.settle(cx);
    screen.click(cx, "add-effect");
    screen.settle(cx);
    screen.sees(
        cx,
        &["Rust. Nothing here suits", "Mud. All but light and glass"],
    );
    screen.click(cx, "add-rust");
    screen.settle(cx);
    assert_eq!(place(&screen, cx), Place::Effect);
}

#[gpui_kit::test]
fn a_glaze_gets_its_colour_with_the_first_stroke(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = painted(cx, &knight);
    add(cx, &screen, "glaze");
    screen.sees(cx, &["It comes from the area you brush over."]);
    assert!(draft(&screen, cx, |own| own.planned.is_none()));
    screen.brush(cx, [0.1, 0.5], [0.4, 0.5]);
    assert!(draft(&screen, cx, |own| own.planned.is_some()));
    screen.sees_not(cx, &["It comes from the area you brush over."]);
}

#[gpui_kit::test]
fn a_colour_of_an_effect_is_changed_on_both_pages(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = painted(cx, &knight);
    add(cx, &screen, "mud");
    on_armour(cx, &screen);
    screen.reach_and_press(cx, "effect-mud-main");
    screen.reach_and_press(cx, "colour-from-paint");
    screen.input(cx, "72.021");
    screen.press(cx, "enter");
    screen.settle(cx);
    assert_eq!(place(&screen, cx), Place::Effect);
    let has_own = |own: &Brushing| own.colours.contains_key(&Step::Main);
    assert!(draft(&screen, cx, has_own));
    done(cx, &screen);
    let first = format!("{:?}", effects(&knight)[0].steps);

    screen.reach_and_press(cx, "effect-mud-main");
    screen.settle(cx);
    assert_eq!(place(&screen, cx), Place::Step);
    screen.reach_and_press(cx, "step-paint");
    screen.input(cx, "72.001");
    screen.press(cx, "enter");
    screen.settle(cx);
    assert_ne!(format!("{:?}", effects(&knight)[0].steps), first);
    let at = cx.read(|cx| {
        screen
            .desk
            .read(cx)
            .state
            .step
            .as_ref()
            .map(|s| s.at.clone())
    });
    let of = paint_core::project::Owner::Effect(Effect::Mud);
    assert_eq!(
        at,
        Some(StepAt {
            of,
            step: Step::Main
        })
    );
}

#[gpui_kit::test]
fn the_keyboard_brushes_and_erases(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = painted(cx, &knight);
    add(cx, &screen, "mud");
    screen.press(cx, "space");
    screen.settle(cx);
    assert_eq!(strokes(&screen, cx), 1);
    screen.press(cx, "e");
    assert!(draft(&screen, cx, |own| own.erases));
    screen.press(cx, "b");
    assert!(draft(&screen, cx, |own| !own.erases));
    screen.press(cx, "escape");
    screen.settle(cx);
    assert_eq!(place(&screen, cx), Place::Project);
}

#[gpui_kit::test]
fn effects_wait_for_an_area_with_a_colour(cx: &mut TestAppContext) {
    let knight = knight();
    let area = json!({ "name": "cloak", "colours": { "base": "#203050" } });
    let stored = save_areas(&knight, "Plain", json!([area]));
    let screen = open(cx, &knight, &stored);
    screen.settle(cx);
    screen.sees_not(cx, &["Effects", "Add effect", "Clean"]);
}

#[gpui_kit::test]
fn the_picture_is_shown_with_effects_or_clean(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = painted(cx, &knight);
    screen.sees_not(cx, &["Clean"]);
    add(cx, &screen, "mud");
    on_armour(cx, &screen);
    done(cx, &screen);
    assert!(screen.is_current(cx, "with-effects"));
    screen.sees(
        cx,
        &["Dab thick paint on with an old brush, more in hollows."],
    );
    screen.click(cx, "clean");
    screen.settle(cx);
    assert!(screen.is_current(cx, "clean"));
    screen.click(cx, "overview");
    screen.settle(cx);
    screen.sees(cx, &["With effects", "Clean"]);
}

/// Width and height of these tiles, which have to be the same.
#[track_caller]
fn are_even(cx: &mut TestAppContext, screen: &Screen, tiles: &[&str]) {
    let sizes = tiles
        .iter()
        .map(|id| screen.find(cx, id).bounds().size)
        .collect::<Vec<_>>();
    let first = sizes[0];
    for (id, size) in tiles.iter().zip(&sizes) {
        let differs =
            |a: gpui_kit::Pixels, b: gpui_kit::Pixels| (f32::from(a) - f32::from(b)).abs() > 0.5;
        let is_even = !differs(size.width, first.width) && !differs(size.height, first.height);
        assert!(is_even, "{id} is {size:?}, {} is {first:?}", tiles[0]);
    }
}

/// Also with texts of different lengths, in several lines, and in the long words of another language.
#[gpui_kit::test]
fn tiles_that_stand_together_have_one_size(cx: &mut TestAppContext) {
    for language in ["en", "ru"] {
        let knight = knight();
        let dragon = save_areas(&knight, "Dragon", made_of("cloth", "metal"));
        change(&knight, &dragon, |p| p.finished = true);
        let stored = save_areas(&knight, "Knight", made_of("cloth", "metal"));
        let screen = start_in(cx, &data(&knight), language, (1100.0, 900.0));
        screen.settle(cx);
        let projects: Vec<_> = knight.store.list().unwrap().projects;
        let projects = projects.iter().map(|p| format!("project-{}", p.folder()));
        let projects: Vec<_> = projects.collect();
        let projects: Vec<_> = projects.iter().map(String::as_str).collect();
        are_even(cx, &screen, &projects);

        screen.click(cx, &format!("project-{}", stored.folder()));
        screen.settle(cx);
        screen.reach_and_press(cx, "add-effect");
        screen.settle(cx);
        let effects = Effect::ALL.map(|e| format!("add-{}", e.name()));
        are_even(cx, &screen, &effects.each_ref().map(String::as_str));
        screen.reach_and_press(cx, "add-mud");
        screen.settle(cx);
        are_even(cx, &screen, &["a-little", "some", "a-lot"]);
        screen.press(cx, "escape");
        screen.settle(cx);
        screen.press(cx, "escape");
        screen.settle(cx);
        screen.reach_and_press(cx, "edit-area");
        screen.settle(cx);
        let highlights = ["shadow", "layers", "dry-brush", "edges"];
        if screen.shows(cx, "Show the others") || screen.shows(cx, "Показать остальные")
        {
            screen.reach_and_press(cx, "show-highlights");
        }
        are_even(cx, &screen, &highlights);
        for id in ["layers", "edges"] {
            screen.reach_and_press(cx, id);
            screen.settle(cx);
            are_even(cx, &screen, &highlights);
        }
    }
}
