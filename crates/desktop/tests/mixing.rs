//! Another recipe, another colour, and own mixes.

mod common;

use std::path::{Path, PathBuf};

use common::{
    core::{
        Card, cell,
        knight::{Knight, step},
        photo_of::{self, Shot},
        store_in,
    },
    *,
};
use gpui_kit::{TestAppContext, px};
use paint_core::{
    advice::Advice,
    catalogue::{PaintRef, ProductType},
    colour::{Colour, delta_e, screen_hex},
    plan::Step,
    project::ProjectStep,
    projects::Stored,
    shelf::{Details, NewPaint, PaintChange},
};
use paint_desktop::{
    state::{Place, recipes_of},
    work::PaintId,
};
use serde_json::json;

const FIRST: &str = "72.021";
const ORANGE: &str = "72.008";

fn place(screen: &Screen, cx: &TestAppContext) -> Place {
    cx.read(|cx| screen.desk.read(cx).state.place)
}

fn saved(knight: &Knight) -> Stored {
    knight.store.list().unwrap().projects.remove(0)
}

fn base_of(knight: &Knight, area: &str) -> ProjectStep {
    step(&saved(knight).project, area, Step::Base).clone()
}

fn base(knight: &Knight) -> ProjectStep {
    base_of(knight, "cloak")
}

fn keeps(step: &ProjectStep, former: &ProjectStep) -> bool {
    let former = &former.recipe.as_ref().unwrap().ingredients;
    step.alternatives.iter().any(|r| r.ingredients == *former)
}

/// Codes and drops of the recipe of a step.
fn recipe(step: &ProjectStep) -> Vec<(String, u8)> {
    let parts = step.recipe.iter().flat_map(|r| &r.ingredients);
    parts.map(|i| (i.paint.code.clone(), i.drops)).collect()
}

/// Codes and drops of the mix on the screen.
fn mix(screen: &Screen, cx: &TestAppContext) -> Vec<(String, u8)> {
    cx.read(|cx| {
        let step = screen.desk.read(cx).state.step.as_ref().unwrap();
        let parts = step.mixing.as_ref().unwrap().parts.iter();
        parts.map(|p| (p.paint.code.clone(), p.drops)).collect()
    })
}

/// The project with the base of its cloak opened.
fn open_base(cx: &mut TestAppContext, knight: &Knight) -> Screen {
    let stored = knight.save();
    let screen = open(cx, knight, &stored);
    screen.reach_and_press(cx, "step-base");
    screen.settle(cx);
    assert_eq!(place(&screen, cx), Place::Step);
    screen
}

/// The base of the armour, which owned paints mix well.
fn open_armour(cx: &mut TestAppContext, knight: &Knight) -> Screen {
    let stored = knight.save();
    let screen = open(cx, knight, &stored);
    screen.click(cx, "area-1");
    screen.reach_and_press(cx, "step-base");
    screen.settle(cx);
    screen
}

fn has_read_the_shelf(cx: &mut TestAppContext, screen: &Screen) {
    screen.wait_until(cx, "reading the shelf", |screen, cx| {
        let desk = &screen.desk;
        desk.read_with(cx, |desk, _| matches!(desk.state.shelf.paints, Some(Ok(_))))
    });
}

/// An own mix that starts with one drop of this paint.
fn start_with(cx: &mut TestAppContext, screen: &Screen, code: &str) {
    has_read_the_shelf(cx, screen);
    screen.update(cx, |window, cx| {
        screen.desk.update(cx, |desk, cx| {
            desk.start_mixing(window, cx);
            let id = |code: &str| PaintId {
                vendor: "Vallejo".into(),
                code: code.into(),
            };
            let mixing = desk.state.step.as_mut().unwrap().mixing.as_mut().unwrap();
            mixing.parts.clear();
            mixing.is_choosing = true;
            desk.more_of(&id(code), window, cx);
        });
    });
    screen.refresh(cx);
    assert_eq!(mix(screen, cx), [(code.to_owned(), 1)]);
}

#[track_caller]
fn is_large(cx: &mut TestAppContext, screen: &Screen, id: &str, side: f32) {
    let size = screen.find(cx, id).bounds().size;
    assert!(
        size.width >= px(side) && size.height >= px(side),
        "{id}: {size:?}"
    );
}

#[gpui_kit::test]
fn a_ready_recipe_is_chosen_and_the_former_stays(cx: &mut TestAppContext) {
    let mut knight = knight();
    own(&knight, &core::PAINTER);
    knight.paints = core::painter();
    let screen = open_base(cx, &knight);
    screen.sees(cx, &["cloak", "Base", "From your paints", "In use"]);
    let before = base(&knight);
    let (used, others) = cx.read(|cx| {
        let state = &screen.desk.read(cx).state;
        let recipes = recipes_of(&state.plan_step().unwrap().result);
        let used = recipes.iter().position(|r| r.is_recommended).unwrap();
        (used, recipes.len())
    });
    assert!(others > 1, "the test needs another recipe");
    let mut first = None;
    for index in 0..others {
        let id = format!("recipe-{index}");
        screen.reach(cx, &id);
        assert_eq!(screen.is_current(cx, &id), index == used);
        is_large(cx, &screen, &id, 120.0);
        let size = screen.find(cx, &id).bounds().size;
        assert_eq!(*first.get_or_insert(size), size, "cards of one size");
    }
    // The one in use changes nothing.
    screen.reach_and_press(cx, &format!("recipe-{used}"));
    screen.settle(cx);
    assert_eq!(base(&knight), before);

    let other = (used + 1) % others;
    screen.reach_and_press(cx, &format!("recipe-{other}"));
    screen.settle(cx);
    assert_eq!(place(&screen, cx), Place::Step);
    screen.sees(cx, &["cloak – Base has another recipe.", "Undo"]);
    assert!(screen.is_current(cx, &format!("recipe-{other}")));
    assert!(
        !screen.is_current(cx, &format!("recipe-{used}")),
        "it stays in its place"
    );
    let after = base(&knight);
    assert_ne!(recipe(&after), recipe(&before));
    assert!(keeps(&after, &before));

    screen.click(cx, "undo");
    screen.settle(cx);
    assert_eq!(recipe(&base(&knight)), recipe(&before));
    assert!(screen.is_current(cx, &format!("recipe-{used}")));
    screen.click(cx, "back");
    assert_eq!(place(&screen, cx), Place::Project);
}

#[gpui_kit::test]
fn another_colour_comes_from_a_picture(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open_base(cx, &knight);
    let before = saved(&knight).project;
    screen.reach_and_press(cx, "step-point");
    screen.sees(cx, &["Point at the colour"]);
    screen.press(cx, "escape");
    assert_eq!(place(&screen, cx), Place::Step);
    screen.sees(cx, &["From your paints"]);

    // The armour is grey, the cloak is blue.
    screen.reach_and_press(cx, "step-point");
    screen.settle(cx);
    screen.click_in(cx, "canvas", 0.75, 0.5);
    screen.settle(cx);
    screen.sees(cx, &["From your paints", "Undo"]);
    let after = saved(&knight).project;
    let new = step(&after, "cloak", Step::Base);
    let colour = new.original_colour.as_ref().unwrap().lab();
    assert!(colour.b.abs() < 8.0, "{colour:?}");
    for own in [Step::Shadow, Step::Highlight] {
        let of = |project| step(project, "cloak", own).original_colour.clone().unwrap();
        let distance = delta_e(of(&after).lab(), of(&before).lab());
        assert!(distance < 0.1, "{own:?} moved by {distance}");
    }
}

#[gpui_kit::test]
fn a_picture_is_added_to_point_in(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open_base(cx, &knight);
    let file = knight.file("red.png");
    let red = image::RgbImage::from_pixel(60, 60, image::Rgb([170, 30, 30]));
    red.save(&file).unwrap();
    screen.reach_and_press(cx, "step-point");
    screen.settle(cx);
    screen.choose_files(cx, "add-picture", &[file]);
    screen.wait_until(cx, "the picture", |s, cx| {
        let elements = s.elements(cx);
        let mut elements = elements.iter().filter(|e| e.label() == Some("red"));
        elements.any(|e| e.selected() == Some(true))
    });
    screen.settle(cx);
    screen.sees(cx, &["Point at the colour"]);
    assert_eq!(saved(&knight).project.pictures.len(), 3);
    screen.click_in(cx, "canvas", 0.5, 0.5);
    screen.settle(cx);
    let colour = base(&knight).original_colour.unwrap();
    assert_eq!(screen_hex(colour.lab()), "#AA1E1E");
    screen.sees(cx, &["Another colour"]);
}

#[gpui_kit::test]
fn a_paint_gives_its_colour(cx: &mut TestAppContext) {
    let knight = knight();
    own(&knight, &["72.056"]);
    let screen = open_base(cx, &knight);
    let before = base(&knight);
    screen.reach_and_press(cx, "step-paint");
    // Glorious Gold is owned, but cannot be mixed.
    screen.sees_not(cx, &["Glorious Gold"]);
    screen.input(cx, "72.056");
    screen.press(cx, "enter");
    assert!(screen.mentions(cx, "it can only be used for a whole area"));
    assert_eq!(base(&knight), before);
    screen.replace(cx, ORANGE);
    screen.press(cx, "enter");
    screen.settle(cx);
    let after = base(&knight);
    assert_eq!(recipe(&after), [(ORANGE.to_owned(), 1)]);
    assert_eq!(place(&screen, cx), Place::Step);
}

#[gpui_kit::test]
fn a_colour_out_of_reach_names_a_paint(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = save_areas(
        &knight,
        "One",
        json!([{ "name": "cloak", "colours": { "base": "#2F6F73" } }]),
    );
    let screen = open(cx, &knight, &stored);
    screen.reach_and_press(cx, "step-base");
    screen.reach_and_press(cx, "step-paint");
    screen.input(cx, "72.013");
    screen.press(cx, "enter");
    screen.settle(cx);
    let after = saved(&knight).project.areas.remove(0).steps.remove(0);
    assert_ne!(
        after.advice,
        Advice::Mix,
        "the test needs a colour that is missing"
    );
    screen.sees(
        cx,
        &["Nothing you own is close to this.", "To buy", "Not owned"],
    );
}

#[gpui_kit::test]
fn a_mix_is_put_together_and_used(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open_armour(cx, &knight);
    let before = base_of(&knight, "armour");
    screen.reach_and_press(cx, "mix-own");
    assert_eq!(place(&screen, cx), Place::Mixing);
    screen.sees(cx, &["Base", "Mix it yourself: Base", "Your mix", "Wanted"]);
    assert_eq!(
        mix(&screen, cx),
        recipe(&before),
        "it starts with the recipe"
    );
    screen.sees_not(cx, &["Start again"]);

    start_with(cx, &screen, FIRST);
    let plus = format!("plus-Vallejo-{FIRST}");
    let minus = format!("minus-Vallejo-{FIRST}");
    for id in [&plus, &minus] {
        is_large(cx, &screen, id, 44.0);
    }
    is_large(cx, &screen, &format!("one-more-Vallejo-{FIRST}"), 80.0);
    screen.reach_and_press(cx, &minus);
    screen.sees(cx, &["At least one drop stays."]);
    screen.reach_and_press(cx, &plus);
    assert_eq!(mix(&screen, cx), [(FIRST.to_owned(), 2)]);
    screen.sees_not(cx, &["At least one drop stays."]);

    for code in ["72.001", "72.051"] {
        screen.reach_and_press(cx, "add-to-mix");
        screen.input(cx, code);
        screen.press(cx, "enter");
    }
    assert_eq!(mix(&screen, cx).len(), 3);
    screen.reach_and_press(cx, "add-to-mix");
    screen.sees(cx, &["A mix has at most 3 paints. Take one away first."]);
    screen.reach_and_press(cx, &format!("one-more-Vallejo-{FIRST}"));
    screen.reach_and_press(cx, &plus);
    screen.sees_not(cx, &["One more drop would give"]);
    screen.reach_and_press(cx, &plus);
    screen.sees(cx, &["A mix has at most 6 drops. Take one away first."]);
    assert_eq!(mix(&screen, cx)[0].1, 4);
    screen.reach_and_press(cx, "minus-Vallejo-72.051");
    let own = [(FIRST.to_owned(), 4), ("72.001".to_owned(), 1)];
    assert_eq!(mix(&screen, cx), own);
    assert_eq!(base_of(&knight, "armour"), before, "nothing is saved yet");

    screen.reach_and_press(cx, "use-mix");
    screen.settle(cx);
    assert_eq!(place(&screen, cx), Place::Step);
    screen.sees(cx, &["armour – Base has another recipe."]);
    let after = base_of(&knight, "armour");
    assert_eq!(recipe(&after), own);
    assert!(keeps(&after, &before));
}

#[gpui_kit::test]
fn an_unused_mix_is_not_saved(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open_armour(cx, &knight);
    let before = base_of(&knight, "armour");
    screen.reach_and_press(cx, "mix-own");
    let start = mix(&screen, cx);
    let (code, _) = &start[0];
    screen.reach_and_press(cx, &format!("minus-Vallejo-{code}"));
    screen.click(cx, "start-again");
    assert_eq!(mix(&screen, cx), start);

    // The mix waits while the user looks at the shelf.
    screen.reach_and_press(cx, &format!("minus-Vallejo-{code}"));
    let changed = mix(&screen, cx);
    screen.click(cx, "shelf");
    screen.click(cx, "back");
    assert_eq!(place(&screen, cx), Place::Mixing);
    assert_eq!(mix(&screen, cx), changed);
    screen.press(cx, "escape");
    assert_eq!(place(&screen, cx), Place::Step);
    screen.press(cx, "escape");
    assert_eq!(place(&screen, cx), Place::Project);
    assert_eq!(base_of(&knight, "armour"), before);
}

#[gpui_kit::test]
fn a_done_step_records_what_was_used(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    mark(&knight, &stored, "cloak");
    let screen = open(cx, &knight, &saved(&knight));
    screen.reach_and_press(cx, "step-base");
    start_with(cx, &screen, FIRST);
    screen.reach_and_press(cx, "use-mix");
    screen.settle(cx);
    let after = base(&knight);
    assert_eq!(recipe(&after), [(FIRST.to_owned(), 1)]);
    assert!(after.done);
}

#[gpui_kit::test]
fn a_paint_that_left_the_shelf_can_only_be_taken_away(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open_base(cx, &knight);
    start_with(cx, &screen, FIRST);
    let store = common::core::store_in(&data(&knight));
    let paint = PaintRef {
        code: Some(FIRST.into()),
        ..Default::default()
    };
    let gone = PaintChange {
        owned: Some(false),
        ..Default::default()
    };
    store.update(&paint, gone).unwrap();
    screen.wait_until(cx, "the news", |s, cx| {
        s.mentions(cx, "is not on your shelf")
    });
    screen.sees(cx, &["Take it away to go on with this mix."]);
    screen.sees_not(cx, &["Use this mix"]);
    screen.reach_and_press(cx, &format!("minus-Vallejo-{FIRST}"));
    assert!(mix(&screen, cx).is_empty());
    screen.sees(cx, &["Add a paint from your shelf"]);
}

#[gpui_kit::test]
fn a_step_that_is_gone_is_left(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    screen.reach_and_press(cx, "step-base");
    screen.reach_and_press(cx, "mix-own");
    change(&knight, &stored, |p| {
        p.areas.remove(0);
    });
    screen.wait_until(cx, "the project", |s, cx| place(s, cx) == Place::Project);
    screen.sees(cx, &["cloak is no longer in this project."]);
}

#[gpui_kit::test]
fn the_keyboard_is_enough_to_mix(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    screen.reach_and_press(cx, "step-base");
    assert_eq!(place(&screen, cx), Place::Step);
    screen.reach_and_press(cx, "step-point");
    screen.settle(cx);
    screen.press(cx, "right");
    screen.press(cx, "enter");
    screen.settle(cx);
    let colour = base(&knight).original_colour;
    assert_ne!(
        colour,
        step(&stored.project, "cloak", Step::Base).original_colour
    );
    screen.reach_and_press(cx, "mix-own");
    let (code, drops) = mix(&screen, cx).remove(0);
    let button = if drops < 6 && mix(&screen, cx).iter().map(|p| p.1).sum::<u8>() < 6 {
        "plus"
    } else {
        "minus"
    };
    screen.reach_and_press(cx, &format!("{button}-Vallejo-{code}"));
    let own = mix(&screen, cx);
    screen.reach_and_press(cx, "use-mix");
    screen.settle(cx);
    assert_eq!(place(&screen, cx), Place::Step);
    assert_eq!(recipe(&base(&knight)).len(), own.len());
    assert_eq!(screen.find(cx, "mix-own").try_focused(), Ok(Some(true)));
}

#[gpui_kit::test]
fn both_colours_stay_in_view_in_a_narrow_window(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let memory = json!({ "version": 1, "project": stored.folder() });
    std::fs::write(data(&knight).join("desktop.json"), memory.to_string()).unwrap();
    let screen = start_in(cx, &data(&knight), "en", (700.0, 700.0));
    screen.wait_until(cx, "the project", |s, cx| s.shows(cx, "Base"));
    screen.settle(cx);
    screen.reach_and_press(cx, "step-base");
    screen.reach_and_press(cx, "mix-own");
    screen.reach_and_press(cx, "add-to-mix");
    let top = |screen: &Screen, cx: &mut TestAppContext| {
        let elements = screen.elements(cx);
        let own = elements.iter().find(|e| e.label() == Some("Your mix"));
        own.unwrap().bounds().origin.y
    };
    let before = top(&screen, cx);
    for _ in 0..12 {
        screen.press(cx, "tab");
    }
    assert_eq!(top(&screen, cx), before);
}

#[gpui_kit::test]
fn mix_and_wanted_colour_are_heard_with_their_names(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open_armour(cx, &knight);
    screen.reach_and_press(cx, "mix-own");
    start_with(cx, &screen, FIRST);
    let labels = screen.labels(cx);
    let both = |l: &String| l.starts_with("Your mix: Colour #") && l.contains(". Wanted: Colour #");
    assert_eq!(labels.iter().filter(|l| both(l)).count(), 1, "{labels:#?}");
}

/// Own paints of another range, and one without a range.
fn own_others(knight: &Knight) {
    own(knight, &["70.951"]);
    let paint = |code: &str| PaintRef {
        vendor: Some("Mine".into()),
        code: Some(code.into()),
        name: Some("Plain".into()),
    };
    let details = Details {
        product_type: Some(ProductType::Matte),
        chart_colour: Some(Colour::parse(&json!("#777777")).unwrap()),
        ..Default::default()
    };
    let plain = NewPaint {
        paint: paint("P1"),
        details,
    };
    common::core::store_in(&data(knight))
        .add(vec![plain])
        .unwrap();
}

#[gpui_kit::test]
fn only_paints_of_one_series_can_be_added(cx: &mut TestAppContext) {
    let knight = knight();
    own_others(&knight);
    let screen = open_armour(cx, &knight);
    start_with(cx, &screen, FIRST);
    screen.reach_and_press(cx, "add-to-mix");
    let only = "Only Game Color, because series are not mixed.";
    screen.sees(cx, &[only, "Dead White"]);
    screen.sees_not(cx, &["Plain", "70.951"]);
    for code in ["70.951", "P1"] {
        screen.replace(cx, code);
        screen.press(cx, "enter");
        assert_eq!(mix(&screen, cx), [(FIRST.to_owned(), 1)]);
    }
    screen.replace(cx, "72.001");
    screen.press(cx, "enter");
    assert_eq!(mix(&screen, cx).len(), 2);
}

#[gpui_kit::test]
fn nothing_is_added_to_a_paint_without_a_range(cx: &mut TestAppContext) {
    let knight = knight();
    own_others(&knight);
    let screen = open_armour(cx, &knight);
    screen.reach_and_press(cx, "mix-own");
    has_read_the_shelf(cx, &screen);
    screen.update(cx, |window, cx| {
        screen.desk.update(cx, |desk, cx| {
            let mixing = desk.state.step.as_mut().unwrap().mixing.as_mut().unwrap();
            mixing.parts.clear();
            mixing.is_choosing = true;
            let plain = PaintId {
                vendor: "Mine".into(),
                code: "P1".into(),
            };
            desk.more_of(&plain, window, cx);
        });
    });
    screen.refresh(cx);
    assert_eq!(mix(&screen, cx), [("P1".to_owned(), 1)]);
    screen.sees(cx, &["Set its range to mix it.", "Use this mix"]);
    screen.sees_not(cx, &["Add a paint from your shelf"]);
}

#[gpui_kit::test]
fn the_choice_of_a_paint_leaves_out_unused_types(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open_base(cx, &knight);
    screen.reach_and_press(cx, "step-paint");
    screen.input(cx, "blue");
    let labels = screen.labels(cx);
    assert!(
        labels.iter().any(|l| l.ends_with("in kinds you don't use")),
        "{labels:#?}"
    );
    screen.reach_and_press(cx, "naming-kinds");
    let labels = screen.labels(cx);
    assert!(!labels.iter().any(|l| l.ends_with("in kinds you don't use")));
}

// A painted mix is measured

/// A grey and a painted patch.
fn painted(dir: &Path, name: &str, paint: [u8; 3]) -> PathBuf {
    let card = Card::new().patch(cell(0, 0), [128; 3]);
    card.patch(cell(2, 1), paint).save(dir, name)
}

/// The light is corrected with the same kind of place from now on.
fn measured_before(cx: &mut TestAppContext, screen: &Screen, dir: &Path) {
    screen.press(cx, FIND);
    screen.click(cx, "refine");
    screen.choose_photo(cx, &painted(dir, "before.png", [150, 40, 40]));
    screen.click(cx, "neutral-grey");
    screen.click_photo(cx, cell(0, 0));
    screen.measure(cx, cell(2, 1), "72.010");
    screen.click(cx, "save-photo");
    screen.wait_for(cx, "1 colour is saved.");
}

#[gpui_kit::test]
fn the_recipe_of_a_step_is_measured_with_five_presses(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open_armour(cx, &knight);
    let dir = data(&knight);
    measured_before(cx, &screen, &dir);
    screen.click(cx, "back");
    screen.settle(cx);
    assert_eq!(place(&screen, cx), Place::Step);
    has_read_the_shelf(cx, &screen);
    let file = dir.join("swatches.json");
    let before = std::fs::read(&file).unwrap();
    let parts = recipe(&base_of(&knight, "armour"));
    assert!(parts.len() > 1, "the test needs a mix");

    let photo = painted(&dir, "mix.png", [90, 90, 110]);
    screen.reach_and_press(cx, "measure-mix");
    assert!(screen.mentions(cx, " drop"), "the title is the mix");
    screen.choose_photo(cx, &photo);
    assert!(screen.mentions(cx, "1. Correct the light"));
    screen.click_photo(cx, cell(0, 0));
    assert!(screen.mentions(cx, "2. Click the mix: "));
    screen.click_photo(cx, cell(2, 1));
    screen.sees(cx, &["Expected", "Yours", "Save 1 colour"]);
    assert!(screen.mentions(cx, "xpected."));
    for hidden in ["delta", "ΔE", "strength:", "%"] {
        assert!(!screen.mentions(cx, hidden), "{hidden}");
    }
    screen.click(cx, "save-photo");
    screen.wait_for(cx, "Undo");
    assert!(screen.mentions(cx, "Saved. "));
    assert_eq!(place(&screen, cx), Place::Step);
    let saved = store_in(&dir).swatches().unwrap().photos;
    let mixes = saved.iter().flat_map(|p| &p.mixes);
    let mixes: Vec<_> = mixes.flat_map(|m| &m.paints).collect();
    let mixes: Vec<_> = mixes.iter().map(|p| (p.code.clone(), p.drops)).collect();
    assert_eq!(mixes, parts);

    screen.click(cx, "undo");
    screen.wait_for(cx, "The last change is taken back.");
    assert_eq!(std::fs::read(&file).unwrap(), before);
}

#[gpui_kit::test]
fn an_own_mix_is_measured_and_still_there_afterwards(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open_armour(cx, &knight);
    let dir = data(&knight);
    screen.reach_and_press(cx, "mix-own");
    has_read_the_shelf(cx, &screen);
    let parts = mix(&screen, cx);
    screen.reach_and_press(cx, "measure-mix");
    screen.press(cx, "escape");
    assert_eq!(place(&screen, cx), Place::Mixing);
    screen.reach_and_press(cx, "measure-mix");
    screen.choose_photo(cx, &painted(&dir, "mix.png", [90, 90, 110]));
    screen.click(cx, "neutral-grey");
    screen.click_photo(cx, cell(0, 0));
    screen.click_photo(cx, cell(2, 1));
    // Left without saving.
    screen.click(cx, "back");
    screen.click(cx, "discard");
    assert_eq!(place(&screen, cx), Place::Mixing);
    assert_eq!(mix(&screen, cx), parts);
    start_with(cx, &screen, FIRST);
    screen.sees_not(cx, &["Measure this mix"]);
}

#[gpui_kit::test]
fn only_the_box_of_this_mix_is_taken_from_a_sheet(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open_armour(cx, &knight);
    let dir = data(&knight);
    let parts = recipe(&base_of(&knight, "armour"));
    let drops: Vec<_> = parts.iter().map(|(c, d)| (c.as_str(), *d)).collect();
    let others = [[1, 1], [1, 5], [5, 1]].map(|[a, b]| [(drops[0].0, a), (drops[1].0, b)]);
    let others: Vec<_> = others.iter().filter(|o| o[..] != drops).collect();
    let sheet = photo_of::photo_with_mixes(
        &[(drops[0].0, Some([150, 40, 40]))],
        &[
            (others[0], Some([120, 60, 60])),
            (&drops, Some([90, 90, 110])),
            (others[1], None),
        ],
        &Shot::plain(1),
    );
    screen.reach_and_press(cx, "measure-mix");
    screen.choose_photo(cx, &photo_of::save(&sheet, &dir, "sheet.jpg"));
    screen.sees(cx, &["This is your swatch sheet.", "Save 1 colour"]);
    assert!(!screen.mentions(cx, "Not painted"));
    screen.click(cx, "save-photo");
    screen.wait_for(cx, "Undo");
    let photos = store_in(&dir).swatches().unwrap().photos;
    assert!(photos.iter().all(|p| p.readings.is_empty()));
    let mixes: Vec<Vec<_>> = photos
        .iter()
        .flat_map(|p| &p.mixes)
        .map(|m| m.paints.iter().map(|p| (p.code.clone(), p.drops)).collect())
        .collect();
    assert_eq!(mixes, [parts]);
}

#[gpui_kit::test]
fn a_colour_far_from_the_recipe_is_pointed_out(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open_armour(cx, &knight);
    let dir = data(&knight);
    screen.reach_and_press(cx, "measure-mix");
    screen.choose_photo(cx, &painted(&dir, "mix.png", [40, 170, 60]));
    screen.click(cx, "neutral-grey");
    screen.click_photo(cx, cell(0, 0));
    screen.click_photo(cx, cell(2, 1));
    screen.sees(
        cx,
        &["No strength of these paints explains this colour. Check the paints and the drops."],
    );
    assert!(screen.mentions(cx, " than expected."));
    screen.click(cx, "save-photo");
    screen.wait_for(cx, "Saved. Counts only for this recipe.");
}
