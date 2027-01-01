//! The highlights of an area are chosen from small pictures of it.

mod common;
#[path = "../../core/tests/models/mod.rs"]
mod shapes;

use std::fs;

use common::{
    core::{
        knight::{ARMOUR, CLOAK, Knight, area, on},
        outline,
    },
    *,
};
use gpui_kit::TestAppContext;
use paint_core::{
    colour::Lab,
    plan::{Step, Surface, Tones},
    projects::Stored,
};
use paint_desktop::state::{Place, Shade};
use serde_json::json;
use shapes::{box_with_belt, folder_with};

/// A middle blue, white, and a silver that cannot be mixed.
const BLUE: &str = "72.021";
const WHITE: &str = "72.001";
const SILVER: &str = "72.052";

const CARDS: [(&str, Step); 3] = [
    ("layers", Step::Highlight),
    ("dry-brush", Step::DryBrush),
    ("edges", Step::Edges),
];
const SMALL: &str = "One colour is enough for such a small area.";
const COMBINE: &str = "You can combine them.";
const ONE_COLOUR: &str = "This area gets one colour.";

fn place(screen: &Screen, cx: &TestAppContext) -> Place {
    cx.read(|cx| screen.desk.read(cx).state.place)
}

fn saved(knight: &Knight) -> Stored {
    knight.store.list().unwrap().projects.remove(0)
}

/// The shadow and the highlights that are ticked.
fn chosen(screen: &Screen, cx: &TestAppContext) -> Vec<Step> {
    cx.read(|cx| {
        let desk = screen.desk.read(cx);
        desk.chosen_steps(desk.state.outlining().unwrap())
    })
}

/// The highlights that are ticked.
fn ticked(screen: &Screen, cx: &TestAppContext) -> Vec<Step> {
    let chosen = chosen(screen, cx).into_iter();
    chosen.filter(|s| s.is_highlight()).collect()
}

fn steps_of(knight: &Knight, name: &str) -> Vec<Step> {
    let project = saved(knight).project;
    let steps = area(&project, name).steps.iter();
    steps.map(|s| s.step).collect()
}

/// The cards that can be seen.
fn cards(screen: &Screen, cx: &mut TestAppContext) -> Vec<Step> {
    let labels = screen.labels(cx);
    let names = ["Layers", "Dry brush", "Edges"];
    let is_shown = |name: &str| labels.iter().any(|l| l == name);
    let cards = CARDS.iter().zip(names);
    let cards = cards.filter(|(_, name)| is_shown(name));
    cards.map(|((_, step), _)| *step).collect()
}

/// The colours on the picture of the area that was added last.
fn tones(screen: &Screen, cx: &TestAppContext) -> Tones {
    cx.read(|cx| screen.desk.read(cx).painted().pop().unwrap().tones)
}

fn used(tones: Tones) -> [bool; 3] {
    [tones.highlight, tones.dry_brush, tones.edges].map(|t: Option<Lab>| t.is_some())
}

fn choose_paint(cx: &mut TestAppContext, screen: &Screen, code: &str) {
    screen.reach_and_press(cx, "colour-from-paint");
    screen.input(cx, code);
    screen.press(cx, "enter");
    screen.settle(cx);
    assert_eq!(place(screen, cx), Place::Outline);
}

fn switch(cx: &mut TestAppContext, screen: &Screen, card: &str) {
    screen.reach(cx, card);
    screen.press(cx, "space");
    screen.settle(cx);
}

fn save(cx: &mut TestAppContext, screen: &Screen) {
    screen.reach_and_press(cx, "save-area");
    screen.wait_until(cx, "the recipes", |s, cx| place(s, cx) == Place::Project);
    screen.settle(cx);
}

/// A new area in a picture without a shape. The cloak is there already.
fn drawing(cx: &mut TestAppContext, knight: &Knight) -> Screen {
    let stored = save_areas(knight, "Knight", json!([on("front", "cloak", CLOAK)]));
    let screen = open(cx, knight, &stored);
    screen.settle(cx);
    screen.click(cx, "add-area");
    screen.settle(cx);
    screen
}

/// A new area in a picture of a box with a belt and a button.
fn on_a_model(cx: &mut TestAppContext, knight: &Knight, turns: usize) -> Screen {
    let folder = folder_with(&box_with_belt());
    let screen = start(cx, &data(knight));
    screen.settle(cx);
    screen.click(cx, "new-project");
    screen.input(cx, "Box");
    screen.click(cx, "from-model");
    screen.choose_files(cx, "choose-folder", &[folder.path().to_owned()]);
    for _ in 0..turns {
        screen.click(cx, "turn-left");
    }
    screen.click(cx, "take-picture");
    screen.settle(cx);
    screen.click(cx, "model-done");
    screen.wait_for(cx, "New area");
    screen.settle(cx);
    screen
}

fn edit(cx: &mut TestAppContext, screen: &Screen, index: usize) {
    screen.click(cx, &format!("area-{index}"));
    screen.click(cx, "edit-area");
    screen.settle(cx);
}

#[gpui_kit::test]
fn first_comes_the_part_then_the_colour_then_the_highlights(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = on_a_model(cx, &knight, 0);
    screen.sees(cx, &["Shadow and highlight", "Brush over the part first."]);
    assert!(cards(&screen, cx).is_empty());
    screen.click_in(cx, "canvas", 0.3, 0.3);
    screen.settle(cx);
    screen.sees(cx, &["Choose a colour first."]);
    assert!(cards(&screen, cx).is_empty());
    choose_paint(cx, &screen, BLUE);
    screen.sees(
        cx,
        &[
            ONE_COLOUR,
            "Show the others",
            "The picture shows a direction, not the exact brush strokes.",
        ],
    );
    screen.sees_not(cx, &["The shape is guessed from light and dark."]);
    assert!(!cards(&screen, cx).is_empty());
}

/// Highlights are put on and taken off alone and together, and the picture follows each press.
#[gpui_kit::test]
fn highlights_are_combined_and_seen_on_the_picture(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = drawing(cx, &knight);
    screen.brush(cx, [0.6, 0.2], [0.9, 0.8]);
    choose_paint(cx, &screen, BLUE);
    screen.sees(
        cx,
        &["Suggested", "The shape is guessed from light and dark."],
    );
    assert_eq!(ticked(&screen, cx), [Step::Highlight]);
    assert_eq!(used(tones(&screen, cx)), [true, false, false]);
    let drawn = |cx: &mut TestAppContext| cx.read(|cx| screen.desk.read(cx).painted().len());
    assert_eq!(drawn(cx), 2);

    switch(cx, &screen, "edges");
    assert_eq!(ticked(&screen, cx), [Step::Highlight, Step::Edges]);
    assert_eq!(used(tones(&screen, cx)), [true, false, true]);
    switch(cx, &screen, "dry-brush");
    assert_eq!(ticked(&screen, cx), Step::HIGHLIGHTS);
    assert_eq!(used(tones(&screen, cx)), [true, true, true]);
    let all = tones(&screen, cx);
    assert!(
        all.base.l < all.highlight.unwrap().l && all.dry_brush.unwrap().l < all.edges.unwrap().l
    );

    // The mouse does the same.
    screen.reach(cx, "layers");
    screen.click(cx, "layers");
    screen.settle(cx);
    assert_eq!(ticked(&screen, cx), [Step::DryBrush, Step::Edges]);
    switch(cx, &screen, "dry-brush");
    switch(cx, &screen, "edges");
    assert_eq!(chosen(&screen, cx), [Step::Shadow], "it is switched alone");
    switch(cx, &screen, "shadow");
    assert!(chosen(&screen, cx).is_empty());
    screen.sees(cx, &[ONE_COLOUR, "Suggested"]);
    screen.sees_not(cx, &[COMBINE]);
    assert_eq!(tones(&screen, cx), Tones::plain(all.base));

    screen.reach_and_press(cx, "grey-plan");
    screen.settle(cx);
    let shade = cx.read(|cx| screen.desk.read(cx).state.shade);
    assert_eq!(shade, Shade::Planned);
    switch(cx, &screen, "edges");
    assert!(tones(&screen, cx).edges.is_some(), "in black and white too");
}

#[gpui_kit::test]
fn what_is_ticked_becomes_the_recipe_and_is_taken_back(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = save_areas(&knight, "Knight", json!([on("front", "cloak", CLOAK)]));
    let screen = open(cx, &knight, &stored);
    screen.settle(cx);
    edit(cx, &screen, 0);
    let steps = |knight: &Knight| steps_of(knight, "cloak");
    let before = steps(&knight);
    switch(cx, &screen, "layers");
    switch(cx, &screen, "dry-brush");
    switch(cx, &screen, "edges");
    let shown = tones(&screen, cx);
    save(cx, &screen);
    assert_eq!(
        steps(&knight),
        [Step::Shadow, Step::Base, Step::DryBrush, Step::Edges]
    );
    let after = tones(&screen, cx);
    assert_eq!(used(after), used(shown));

    // It opens as it was left.
    edit(cx, &screen, 0);
    assert_eq!(ticked(&screen, cx), [Step::DryBrush, Step::Edges]);
    assert_eq!(used(tones(&screen, cx)), used(after));
    for card in ["shadow", "dry-brush", "edges"] {
        switch(cx, &screen, card);
    }
    save(cx, &screen);
    assert_eq!(steps(&knight), [Step::Base]);

    screen.click(cx, "undo");
    screen.settle(cx);
    assert_eq!(steps(&knight).len(), 4);
    assert_ne!(steps(&knight), before);
}

#[gpui_kit::test]
fn a_small_area_gets_one_colour_unless_the_user_wants_more(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = drawing(cx, &knight);
    screen.click(cx, "tool-draw");
    for (x, y) in [(0.7, 0.3), (0.85, 0.3), (0.85, 0.45)] {
        screen.click_in(cx, "canvas", x, y);
    }
    screen.click(cx, "close-shape");
    screen.settle(cx);
    choose_paint(cx, &screen, BLUE);
    screen.sees(cx, &[SMALL, "Show highlights"]);
    screen.sees_not(cx, &["Suggested", COMBINE]);
    assert!(cards(&screen, cx).is_empty());
    assert_eq!(used(tones(&screen, cx)), [false; 3]);

    screen.reach_and_press(cx, "show-highlights");
    screen.settle(cx);
    assert_eq!(cards(&screen, cx), Step::HIGHLIGHTS);
    screen.sees_not(cx, &["Show highlights", "Show the others"]);
    assert!(
        ticked(&screen, cx).is_empty(),
        "to see them changes nothing"
    );
    switch(cx, &screen, "edges");
    save(cx, &screen);
    let project = saved(&knight).project;
    let steps: Vec<_> = project.areas[1].steps.iter().map(|s| s.step).collect();
    assert_eq!(steps, [Step::Shadow, Step::Base, Step::Edges]);
}

#[gpui_kit::test]
fn a_paint_that_cannot_be_mixed_stays_as_it_is(cx: &mut TestAppContext) {
    let knight = knight();
    own(&knight, &[SILVER]);
    let screen = drawing(cx, &knight);
    screen.brush(cx, [0.6, 0.2], [0.9, 0.8]);
    choose_paint(cx, &screen, SILVER);
    screen.sees(cx, &["This paint shines by itself.", "Show highlights"]);
    assert!(cards(&screen, cx).is_empty() && ticked(&screen, cx).is_empty());
    choose_paint(cx, &screen, BLUE);
    screen.sees_not(cx, &["This paint shines by itself."]);
    assert_eq!(ticked(&screen, cx), [Step::Highlight]);
}

#[gpui_kit::test]
fn on_white_no_highlight_shows(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = drawing(cx, &knight);
    screen.brush(cx, [0.6, 0.2], [0.9, 0.8]);
    choose_paint(cx, &screen, WHITE);
    let labels = screen.labels(cx);
    let hidden = "Will not show on this colour";
    assert_eq!(labels.iter().filter(|l| *l == hidden).count(), 3);
    assert_eq!(used(tones(&screen, cx)), [false; 3]);
}

/// What suits a part follows its outline, until the user decides.
#[gpui_kit::test]
fn suggestions_follow_the_part_until_the_first_press(cx: &mut TestAppContext) {
    let knight = knight();
    // Two sides of the box can be seen.
    let screen = on_a_model(cx, &knight, 3);
    screen.click(cx, "tool-draw");
    let outline = |cx: &mut TestAppContext, corners: &[(f64, f64)]| {
        for (x, y) in corners {
            screen.click_in(cx, "canvas", *x, *y);
        }
        screen.click(cx, "close-shape");
        screen.settle(cx);
    };
    outline(cx, &[(0.45, 0.4), (0.5, 0.4), (0.5, 0.45)]);
    choose_paint(cx, &screen, BLUE);
    screen.sees(cx, &[SMALL]);
    assert!(ticked(&screen, cx).is_empty());

    let large = [(0.05, 0.05), (0.95, 0.05), (0.95, 0.95), (0.05, 0.95)];
    outline(cx, &large);
    assert_eq!(ticked(&screen, cx), [Step::Edges]);
    screen.sees(cx, &[COMBINE, "Suggested"]);
    screen.sees_not(cx, &[SMALL]);

    switch(cx, &screen, "layers");
    assert_eq!(ticked(&screen, cx), [Step::Highlight, Step::Edges]);
    screen.reach_and_press(cx, "undo-mark");
    screen.settle(cx);
    let chosen = [Step::Highlight, Step::Edges];
    assert_eq!(ticked(&screen, cx), chosen, "the user has chosen");
    assert_eq!(cards(&screen, cx), chosen);
}

/// A highlight that is on can always be seen, also if it does not suit the part.
#[gpui_kit::test]
fn what_the_agent_chose_is_shown_and_its_surface_stays(cx: &mut TestAppContext) {
    let knight = knight();
    let armour = json!({
        "name": "armour", "picture": "front", "outlines": [outline(ARMOUR)],
        "surface": "flat", "steps": ["shadow", "base", "dry_brush"],
    });
    let stored = save_areas(
        &knight,
        "Knight",
        json!([on("front", "cloak", CLOAK), armour]),
    );
    let screen = open(cx, &knight, &stored);
    screen.settle(cx);
    edit(cx, &screen, 1);
    assert_eq!(ticked(&screen, cx), [Step::DryBrush]);
    assert_eq!(cards(&screen, cx), Step::HIGHLIGHTS);
    switch(cx, &screen, "dry-brush");
    assert_eq!(cards(&screen, cx), [Step::Highlight, Step::Edges]);
    screen.reach_and_press(cx, "show-highlights");
    assert_eq!(cards(&screen, cx), Step::HIGHLIGHTS);
    switch(cx, &screen, "edges");
    save(cx, &screen);
    let project = saved(&knight).project;
    assert_eq!(area(&project, "armour").input.surface, Some(Surface::Flat));
}

/// The field for the name may be scrolled away when it needs another one.
#[gpui_kit::test]
fn a_name_that_is_used_is_shown(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = drawing(cx, &knight);
    screen.brush(cx, [0.6, 0.2], [0.9, 0.8]);
    screen.reach(cx, "area-name");
    screen.replace(cx, "cloak");
    screen.reach_and_press(cx, "save-area");
    screen.settle(cx);
    screen.sees(cx, &["This name is used already. Choose another one."]);
    let field = screen.find(cx, "area-name");
    assert_eq!(field.try_focused(), Ok(Some(true)));
    assert!(field.bounds().bottom() < screen.find(cx, "language-en").bounds().top());
}

/// Without its shape, a picture of a model is painted by its light and dark.
#[gpui_kit::test]
fn without_its_shape_the_highlights_are_guessed(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = on_a_model(cx, &knight, 3);
    let pictures = knight
        .projects()
        .join(saved(&knight).folder())
        .join("pictures");
    let files = fs::read_dir(pictures).unwrap().map(|f| f.unwrap().path());
    let mut shapes = files.filter(|f| f.to_string_lossy().ends_with("-shape.png"));
    fs::write(shapes.next().unwrap(), "damaged").unwrap();
    // It is read again.
    screen.click(cx, "back");
    screen.settle(cx);
    screen.reach_and_press(cx, &format!("project-{}", saved(&knight).folder()));
    screen.settle(cx);
    screen.click(cx, "tool-draw");
    for (x, y) in [(0.3, 0.3), (0.7, 0.3), (0.7, 0.7)] {
        screen.click_in(cx, "canvas", x, y);
    }
    screen.click(cx, "close-shape");
    choose_paint(cx, &screen, BLUE);
    screen.sees(cx, &["The shape is guessed from light and dark."]);
    assert_eq!(ticked(&screen, cx), [Step::Highlight]);
    assert_eq!(cards(&screen, cx), Step::HIGHLIGHTS);
}

// The shadow

#[gpui_kit::test]
fn the_shadow_is_switched_alone(cx: &mut TestAppContext) {
    let knight = knight();
    let flat = |steps: &[&str]| {
        let mut cloak = on("front", "cloak", CLOAK);
        cloak["steps"] = json!(steps);
        json!([cloak])
    };
    let stored = save_areas(&knight, "Knight", flat(&["base"]));
    let screen = open(cx, &knight, &stored);
    screen.settle(cx);
    edit(cx, &screen, 0);
    assert!(chosen(&screen, cx).is_empty());
    assert!(tones(&screen, cx).shadow.is_none());
    switch(cx, &screen, "shadow");
    assert!(tones(&screen, cx).shadow.is_some());
    save(cx, &screen);
    assert_eq!(steps_of(&knight, "cloak"), [Step::Shadow, Step::Base]);

    // Off again, and it stays off when a highlight comes.
    edit(cx, &screen, 0);
    switch(cx, &screen, "shadow");
    switch(cx, &screen, "edges");
    assert_eq!(chosen(&screen, cx), [Step::Edges]);
    save(cx, &screen);
    assert_eq!(steps_of(&knight, "cloak"), [Step::Base, Step::Edges]);
    edit(cx, &screen, 0);
    for card in ["edges", "dry-brush"] {
        switch(cx, &screen, card);
    }
    assert_eq!(chosen(&screen, cx), [Step::DryBrush], "saved without one");
}

#[gpui_kit::test]
fn the_first_highlight_brings_the_shadow(cx: &mut TestAppContext) {
    let knight = knight();
    let mut cloak = on("front", "cloak", CLOAK);
    cloak["steps"] = json!(["base"]);
    let stored = save_areas(&knight, "Knight", json!([cloak]));
    let screen = open(cx, &knight, &stored);
    screen.settle(cx);
    edit(cx, &screen, 0);
    switch(cx, &screen, "edges");
    assert_eq!(chosen(&screen, cx), [Step::Shadow, Step::Edges]);
    // The highlight stays without it.
    switch(cx, &screen, "shadow");
    assert_eq!(chosen(&screen, cx), [Step::Edges]);
    switch(cx, &screen, "dry-brush");
    assert_eq!(chosen(&screen, cx), [Step::DryBrush, Step::Edges]);
}

// Only in places

/// What is left out of the cloak on the shown picture.
fn left_out(screen: &Screen, cx: &TestAppContext, step: Step) -> usize {
    let coat = cx.read(|cx| screen.desk.read(cx).painted().remove(0));
    coat.leave_out.of(step).len()
}

/// The cloak with edges, and the brush on them.
fn over_the_edges(cx: &mut TestAppContext, knight: &Knight) -> Screen {
    let mut cloak = on("front", "cloak", CLOAK);
    cloak["steps"] = json!(["shadow", "base", "edges"]);
    let stored = save_areas(knight, "Knight", json!([cloak]));
    let screen = open(cx, knight, &stored);
    screen.settle(cx);
    edit(cx, &screen, 0);
    screen.sees(cx, &["Only in places"]);
    screen.reach_and_press(cx, "edges-places");
    screen.settle(cx);
    screen
}

#[gpui_kit::test]
fn a_highlight_is_erased_and_brushed_on_in_places(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = over_the_edges(cx, &knight);
    screen.sees(cx, &["Brush on", "Erase", "Back to the outline"]);
    screen.sees_not(cx, &["In places", "Undo"]);
    assert!(screen.is_current(cx, "erase"), "it is everywhere until now");
    let outlines =
        |cx: &TestAppContext| cx.read(|cx| screen.desk.read(cx).painted()[0].outlines.clone());
    let outline = outlines(cx);

    screen.brush(cx, [0.15, 0.2], [0.35, 0.2]);
    assert_eq!(left_out(&screen, cx, Step::Edges), 1);
    screen.sees(cx, &["In places"]);
    screen.click(cx, "brush-on");
    screen.brush(cx, [0.15, 0.2], [0.35, 0.2]);
    assert_eq!(left_out(&screen, cx, Step::Edges), 2);
    screen.reach_and_press(cx, "undo-stroke");
    screen.settle(cx);
    assert_eq!(left_out(&screen, cx, Step::Edges), 1);
    assert_eq!(outlines(cx), outline, "the outline stays");

    // Switched off and on, it has the same places.
    for _ in 0..2 {
        switch(cx, &screen, "edges");
    }
    assert_eq!(left_out(&screen, cx, Step::Edges), 1);
    screen.sees(cx, &["In places", "Add"]);
    let before = steps_of(&knight, "cloak");
    save(cx, &screen);
    let project = saved(&knight).project;
    assert_eq!(area(&project, "cloak").leave_out.edges.len(), 1);
    assert_eq!(steps_of(&knight, "cloak"), before);

    // It opens as it was left, and is taken back with the other changes.
    edit(cx, &screen, 0);
    assert_eq!(left_out(&screen, cx, Step::Edges), 1);
    screen.sees(cx, &["In places"]);
    screen.press(cx, "escape");
    screen.settle(cx);
    screen.click(cx, "undo");
    screen.settle(cx);
    let project = saved(&knight).project;
    assert!(area(&project, "cloak").leave_out.is_empty());
}

#[gpui_kit::test]
fn a_highlight_that_is_erased_everywhere_shows_nowhere(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = over_the_edges(cx, &knight);
    for row in 0..60 {
        let y = 0.005 + 0.99 * f64::from(row) / 59.0;
        screen.brush(cx, [0.6, y], [0.002, y]);
    }
    screen.settle(cx);
    screen.sees(cx, &["Shows nowhere"]);
    screen.sees_not(cx, &["In places"]);
    save(cx, &screen);
    assert!(
        steps_of(&knight, "cloak").contains(&Step::Edges),
        "the recipe stays"
    );
}

#[gpui_kit::test]
fn the_brush_goes_back_to_the_outline(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = over_the_edges(cx, &knight);
    // Nothing comes back where nothing was erased.
    screen.press(cx, "b");
    assert!(screen.is_current(cx, "brush-on"));
    screen.click_in(cx, "canvas", 0.2, 0.2);
    screen.settle(cx);
    assert_eq!(left_out(&screen, cx, Step::Edges), 0);
    screen.reach_and_press(cx, "back-to-outline");
    screen.settle(cx);
    screen.sees_not(cx, &["Brush on", "Back to the outline"]);
    screen.sees(cx, &["Brush over the part you want to paint."]);

    // Escape does the same.
    screen.reach_and_press(cx, "edges-places");
    screen.press(cx, "escape");
    screen.settle(cx);
    assert_eq!(place(&screen, cx), Place::Outline);
    screen.sees_not(cx, &["Back to the outline"]);
}

/// Only the picture with the outline can be brushed over.
#[gpui_kit::test]
fn the_brush_stays_with_the_picture_of_the_area(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open(cx, &knight, &knight.save());
    screen.settle(cx);
    edit(cx, &screen, 0);
    if !chosen(&screen, cx).contains(&Step::Edges) {
        switch(cx, &screen, "edges");
    }
    screen.reach_and_press(cx, "edges-places");
    screen.sees(cx, &["Back to the outline"]);
    screen.click(cx, "picture-back");
    screen.settle(cx);
    screen.sees_not(cx, &["Back to the outline"]);
    screen.reach_and_press(cx, "edges-places");
    screen.settle(cx);
    screen.sees(cx, &["Back to the outline"]);
    screen.brush(cx, [0.15, 0.2], [0.35, 0.2]);
    assert_eq!(left_out(&screen, cx, Step::Edges), 1);
}
