//! Recipes and mixes for any colour, without a project.

mod common;

use std::{fs, path::Path};

use common::{
    core::knight::{CLOAK, Knight},
    *,
};
use gpui_kit::TestAppContext;
use paint_core::{
    colour::{Colour, Lab, screen_hex},
    photo::Picture,
    point::read_colour,
};
use paint_desktop::state::Place;
use serde_json::json;

const NAVY: &str = "#1c3557";

fn place(screen: &Screen, cx: &TestAppContext) -> Place {
    cx.read(|cx| screen.desk.read(cx).state.place)
}

/// The shelf of the knight, with "Mix a colour" opened.
fn mix_a_colour(cx: &mut TestAppContext, knight: &Knight) -> Screen {
    let screen = shelf(cx, &data(knight));
    screen.click(cx, "mix-colour");
    assert_eq!(place(&screen, cx), Place::Colour);
    screen.sees(cx, &["Mix a colour", "Which colour?"]);
    screen
}

/// The wanted colour that is worked with.
fn wanted(screen: &Screen, cx: &TestAppContext) -> Option<Lab> {
    cx.read(|cx| {
        let any = screen.desk.read(cx).state.any.as_ref()?;
        any.result()?.target.lab()
    })
}

/// Codes and drops of the mix on the screen.
fn mix(screen: &Screen, cx: &TestAppContext) -> Vec<(String, u8)> {
    cx.read(|cx| {
        let any = screen.desk.read(cx).state.any.as_ref().unwrap();
        let parts = any.mixing.as_ref().unwrap().parts.iter();
        parts.map(|p| (p.paint.code.clone(), p.drops)).collect()
    })
}

/// All files of the data folder with their content.
/// Without what the app remembers about itself, which is written in the background.
fn files(folder: &Path) -> Vec<(String, Vec<u8>)> {
    let mut all = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            all.extend(files(&path));
        } else if path.extension().is_some_and(|e| e != "lock")
            && path.file_name().is_some_and(|n| n != "desktop.json")
        {
            all.push((path.display().to_string(), fs::read(&path).unwrap()));
        }
    }
    all.sort();
    all
}

#[gpui_kit::test]
fn a_code_gives_recipes(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = mix_a_colour(cx, &knight);
    // Also without the first character, as it is often copied.
    screen.click(cx, "colour-code");
    screen.input(cx, &NAVY[1..]);
    screen.click(cx, "show-recipes");
    screen.settle(cx);
    let expected = Colour::parse(&json!(NAVY)).unwrap().lab();
    assert_eq!(wanted(&screen, cx), Some(expected));
    screen.sees(cx, &["Wanted", "Recipes from your paints"]);
    assert!(screen.mentions(cx, "Mix 1 drop") || screen.mentions(cx, "Mix 2 drops"));
}

#[gpui_kit::test]
fn a_code_that_is_none_is_told(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = mix_a_colour(cx, &knight);
    screen.click(cx, "colour-code");
    for text in ["blue", ""] {
        screen.replace(cx, text);
        screen.press(cx, "enter");
        screen.sees(
            cx,
            &["This is not a colour code. It looks like this: #2F6F73."],
        );
        assert_eq!(wanted(&screen, cx), None);
    }
    screen.replace(cx, NAVY);
    screen.sees_not(cx, &["not a colour code"]);
    screen.press(cx, "enter");
    screen.settle(cx);
    assert!(wanted(&screen, cx).is_some());
}

#[gpui_kit::test]
fn a_place_in_a_picture_gives_recipes(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = mix_a_colour(cx, &knight);
    let front = knight.file("front.png");
    screen.choose_files(cx, "colour-picture", std::slice::from_ref(&front));
    let picture = Picture::open(&front).unwrap();
    for at in [[CLOAK[0] + 0.25, 0.5], [0.75, 0.5]] {
        screen.click_in(cx, "canvas", at[0], at[1]);
        screen.settle(cx);
        let expected = read_colour(&picture, at).unwrap();
        let own = wanted(&screen, cx).unwrap();
        assert_eq!(screen_hex(own), screen_hex(expected));
        screen.sees(cx, &["Recipes from your paints"]);
    }
}

#[gpui_kit::test]
fn a_file_that_is_no_picture_is_told(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = mix_a_colour(cx, &knight);
    let text = knight.file("notes.png");
    fs::write(&text, "not a picture").unwrap();
    screen.choose_files(cx, "colour-picture", &[text]);
    assert!(screen.mentions(cx, "notes.png"));
    // The next try is not disturbed by it.
    screen.choose_files(cx, "colour-picture", &[knight.file("front.png")]);
    assert!(!screen.mentions(cx, "notes.png"));
}

#[gpui_kit::test]
fn a_paint_gives_recipes(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = mix_a_colour(cx, &knight);
    screen.click(cx, "colour-paint");
    screen.press(cx, "escape");
    assert_eq!(place(&screen, cx), Place::Colour);
    screen.sees(cx, &["Which colour?", "Or its code"]);

    screen.click(cx, "colour-paint");
    screen.input(cx, "72.022");
    screen.press(cx, "enter");
    screen.settle(cx);
    assert!(wanted(&screen, cx).is_some());
    screen.sees(cx, &["Recipes from your paints"]);

    // A wash has no mix.
    screen.click(cx, "colour-paint");
    screen.input(cx, "73.201");
    screen.press(cx, "enter");
    screen.settle(cx);
    screen.sees(cx, &["Paints of this kind cannot be mixed from others."]);
    screen.sees_not(cx, &["Recipes from your paints"]);
}

#[gpui_kit::test]
fn mixing_starts_with_a_recipe_and_changes_nothing(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    screen.settle(cx);
    screen.click(cx, "shelf");
    let before = files(&data(&knight));
    screen.click(cx, "mix-colour");
    screen.click(cx, "colour-code");
    screen.input(cx, "#505a66");
    screen.press(cx, "enter");
    screen.settle(cx);

    screen.reach_and_press(cx, "recipe-1");
    assert_eq!(place(&screen, cx), Place::Mixing);
    let start = mix(&screen, cx);
    let second = cx.read(|cx| {
        let state = &screen.desk.read(cx).state;
        let result = state.any.as_ref().unwrap().result().unwrap();
        let recipes = paint_desktop::state::recipes_of(result);
        let parts = recipes[1].0.ingredients.iter();
        let parts = parts.map(|i| (i.paint.code.clone(), i.drops));
        parts.collect::<Vec<_>>()
    });
    assert_eq!(start, second);
    screen.sees(cx, &["Mix it yourself", "Your mix", "Wanted"]);
    screen.sees_not(cx, &["Use this mix"]);
    screen.click(cx, &format!("plus-Vallejo-{}", start[0].0));
    assert_eq!(mix(&screen, cx)[0].1, start[0].1 + 1);

    screen.press(cx, "escape");
    assert_eq!(place(&screen, cx), Place::Colour);
    screen.sees(cx, &["Wanted"]);
    screen.reach_and_press(cx, "mix-own");
    assert_eq!(place(&screen, cx), Place::Mixing);
    screen.click(cx, "back");
    screen.click(cx, "back");
    assert_eq!(place(&screen, cx), Place::Shelf);
    screen.click(cx, "back");
    assert_eq!(place(&screen, cx), Place::Project);
    assert_eq!(files(&data(&knight)), before);
}

#[gpui_kit::test]
fn recipes_follow_the_shelf_and_the_colour_is_kept(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = mix_a_colour(cx, &knight);
    screen.click(cx, "colour-code");
    screen.input(cx, NAVY);
    screen.press(cx, "enter");
    screen.settle(cx);
    let used = cx.read(|cx| {
        let state = &screen.desk.read(cx).state;
        let result = state.any.as_ref().unwrap().result().unwrap();
        let recipe = result.recommended.as_ref().unwrap();
        recipe.ingredients[0].paint.code.clone()
    });
    let uses = |screen: &Screen, cx: &TestAppContext| {
        cx.read(|cx| {
            let state = &screen.desk.read(cx).state;
            let result = state.any.as_ref().unwrap().result().unwrap();
            let recipe = result.recommended.iter().flat_map(|r| &r.ingredients);
            recipe.into_iter().any(|i| i.paint.code == used)
        })
    };
    take_off(&knight, &used);
    screen.wait_until(cx, "another recipe", |s, cx| !uses(s, cx));

    screen.click(cx, "back");
    own(&knight, &[&used]);
    screen.click(cx, "mix-colour");
    screen.wait_until(cx, "the recipe again", |s, cx| uses(s, cx));
    screen.sees(cx, &["Wanted"]);
}

#[gpui_kit::test]
fn without_paints_it_leads_to_the_shelf(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let screen = shelf(cx, dir.path());
    screen.click(cx, "mix-colour");
    screen.click(cx, "to-shelf");
    assert_eq!(place(&screen, cx), Place::Shelf);
}
