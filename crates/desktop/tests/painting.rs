//! Colours are brushed onto the picture and seen together.

mod common;

use common::{
    core::{
        knight::{ARMOUR, BELT, CLOAK, Knight, area, on, step},
        outline,
    },
    *,
};
use gpui_kit::{TestAppContext, point, px, test::TestWindowExt as _};
use paint_core::{
    colour::{Lab, delta_e},
    plan::{Step, Tones},
    projects::Stored,
    reference::Outline,
};
use paint_desktop::state::{Place, Shade};
use serde_json::{Value, json};

const MAGENTA: &str = "72.013";

fn place(screen: &Screen, cx: &TestAppContext) -> Place {
    cx.read(|cx| screen.desk.read(cx).state.place)
}

fn saved(knight: &Knight) -> Stored {
    let mut list = knight.store.list().unwrap();
    assert_eq!(list.projects.len(), 1);
    list.projects.remove(0)
}

fn painted(screen: &Screen, cx: &TestAppContext) -> Vec<(Tones, Vec<Outline>)> {
    cx.read(|cx| screen.desk.read(cx).painted())
}

/// The base colours on the picture.
fn colours(screen: &Screen, cx: &TestAppContext) -> Vec<Lab> {
    painted(screen, cx).iter().map(|(t, _)| t.base).collect()
}

fn of_paint(knight: &Knight, code: &str) -> Lab {
    let mut paints = knight.paints.iter();
    paints.find(|p| p.code == code).unwrap().lab().unwrap()
}

fn choose_paint(cx: &mut TestAppContext, screen: &Screen, code: &str) {
    screen.reach_and_press(cx, "colour-from-paint");
    screen.input(cx, code);
    screen.press(cx, "enter");
    screen.settle(cx);
    assert_eq!(place(screen, cx), Place::Outline);
}

fn save(cx: &mut TestAppContext, screen: &Screen) {
    screen.reach_and_press(cx, "save-area");
    screen.wait_until(cx, "the recipes", |s, cx| place(s, cx) == Place::Project);
    screen.settle(cx);
}

fn coloured(name: &str, at: [f64; 4], colour: &str) -> Value {
    json!({
        "name": name, "picture": "front", "outlines": [outline(at)],
        "colours": { "base": colour },
    })
}

/// The cloak and the belt are of the same colour, the armour is not.
fn two_alike(knight: &Knight) -> Stored {
    let areas = json!([
        coloured("cloak", CLOAK, "#7A3B2E"),
        coloured("armour", ARMOUR, "#777777"),
        coloured("belt", BELT, "#7A3B2E"),
    ]);
    save_areas(knight, "Knight", areas)
}

/// Only the picture from the back has a painted part.
fn unpainted(knight: &Knight) -> Stored {
    change(knight, &knight.save(), |p| {
        p.areas.retain(|a| a.name() == "pack");
    })
}

fn edit(cx: &mut TestAppContext, screen: &Screen, index: usize) {
    screen.click(cx, &format!("area-{index}"));
    screen.click(cx, "edit-area");
    screen.settle(cx);
}

#[gpui_kit::test]
fn a_part_takes_its_colour_while_it_is_brushed(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open(cx, &knight, &unpainted(&knight));
    screen.settle(cx);
    screen.click(cx, "add-area");
    screen.click(cx, "picture-front");
    screen.settle(cx);
    assert!(screen.is_current(cx, "painted-picture"));
    assert!(painted(&screen, cx).is_empty());

    choose_paint(cx, &screen, "72.021");
    assert!(painted(&screen, cx).is_empty(), "nothing is brushed yet");
    screen.brush(cx, [0.25, 0.2], [0.25, 0.8]);
    screen.settle(cx);
    let first = painted(&screen, cx);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].0, Tones::plain(of_paint(&knight, "72.021")));

    // The part keeps its shape when it gets another colour.
    choose_paint(cx, &screen, MAGENTA);
    let second = painted(&screen, cx);
    assert_eq!(second[0].0, Tones::plain(of_paint(&knight, MAGENTA)));
    assert_eq!(second[0].1, first[0].1);

    // Without a name it is called like its paint.
    save(cx, &screen);
    let project = saved(&knight).project;
    let paint = knight.paints.iter().find(|p| p.code == MAGENTA).unwrap();
    assert_eq!(project.areas[1].name(), paint.name);
    assert_eq!(project.areas[1].input.outlines, first[0].1);
    assert_eq!(painted(&screen, cx).len(), 1);

    screen.click(cx, "original-picture");
    screen.settle(cx);
    assert!(painted(&screen, cx).is_empty());
}

#[gpui_kit::test]
fn a_second_part_without_a_name_gets_another_one(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open(cx, &knight, &unpainted(&knight));
    screen.settle(cx);
    for x in [0.25, 0.75] {
        screen.click(cx, "add-area");
        screen.click(cx, "picture-front");
        screen.settle(cx);
        choose_paint(cx, &screen, MAGENTA);
        screen.brush(cx, [x, 0.2], [x, 0.7]);
        save(cx, &screen);
    }
    let project = saved(&knight).project;
    let names: Vec<_> = project.areas.iter().map(|a| a.name()).collect();
    assert_eq!(names.len(), 3);
    assert_ne!(names[1], names[2]);
    assert_eq!(painted(&screen, cx).len(), 2);
}

#[gpui_kit::test]
fn a_new_colour_reaches_all_parts_that_had_the_old_one(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = mark(&knight, &two_alike(&knight), "belt");
    let screen = open(cx, &knight, &stored);
    screen.settle(cx);
    let before = colours(&screen, cx);
    edit(cx, &screen, 0);
    choose_paint(cx, &screen, MAGENTA);
    assert!(screen.is_current(cx, "recolour-all"));
    let new = of_paint(&knight, MAGENTA);
    assert_eq!(colours(&screen, cx), [new, before[1], new]);

    save(cx, &screen);
    let after = saved(&knight).project;
    for name in ["cloak", "belt"] {
        let paint = area(&after, name).input.paint.as_ref().unwrap();
        assert_eq!(paint.code.as_deref(), Some(MAGENTA), "{name}");
        assert!(area(&after, name).steps.iter().all(|s| !s.done), "{name}");
    }
    assert_eq!(area(&after, "armour"), area(&stored.project, "armour"));

    screen.click(cx, "undo");
    screen.settle(cx);
    assert_eq!(saved(&knight).project.areas, stored.project.areas);
}

#[gpui_kit::test]
fn one_part_can_get_a_new_colour_alone(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = two_alike(&knight);
    let screen = open(cx, &knight, &stored);
    screen.settle(cx);
    let before = colours(&screen, cx);
    edit(cx, &screen, 0);
    choose_paint(cx, &screen, MAGENTA);
    screen.reach_and_press(cx, "recolour-one");
    let new = of_paint(&knight, MAGENTA);
    assert_eq!(colours(&screen, cx), [new, before[1], before[2]]);
    save(cx, &screen);
    let after = saved(&knight).project;
    assert_eq!(area(&after, "belt"), area(&stored.project, "belt"));
    assert_ne!(area(&after, "cloak"), area(&stored.project, "cloak"));
}

#[gpui_kit::test]
fn a_part_takes_the_colour_of_another_one(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open(cx, &knight, &two_alike(&knight));
    screen.settle(cx);
    let cloak = painted(&screen, cx)[0].0;
    edit(cx, &screen, 1);
    screen.reach_and_press(cx, "colour-of-cloak");
    screen.settle(cx);
    assert_eq!(painted(&screen, cx)[1].0, cloak);
    save(cx, &screen);
    let after = saved(&knight).project;
    let colours = |name| area(&after, name).input.colours.clone();
    assert_eq!(colours("armour"), colours("cloak"));
}

#[gpui_kit::test]
fn an_own_mix_is_seen_on_the_miniature_and_becomes_the_recipe(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = save_areas(&knight, "Knight", json!([on("front", "cloak", CLOAK)]));
    let screen = open(cx, &knight, &stored);
    screen.settle(cx);
    edit(cx, &screen, 0);
    choose_paint(cx, &screen, "72.021");
    screen.reach_and_press(cx, "colour-from-mix");
    screen.settle(cx);
    let one = of_paint(&knight, "72.021");
    assert!(delta_e(colours(&screen, cx)[0], one) < 0.5);

    // The miniature follows each drop.
    screen.reach_and_press(cx, "add-to-mix");
    screen.input(cx, "72.001");
    screen.press(cx, "enter");
    screen.settle(cx);
    let mixed = colours(&screen, cx)[0];
    assert!(delta_e(mixed, one) > 2.0);
    screen.reach_and_press(cx, "plus-Vallejo-72.001");
    screen.settle(cx);
    let lighter = colours(&screen, cx)[0];
    assert!(delta_e(lighter, mixed) > 1.0);
    screen.reach_and_press(cx, "use-mix");
    screen.settle(cx);
    assert_eq!(colours(&screen, cx), [lighter]);

    save(cx, &screen);
    let project = saved(&knight).project;
    let base = step(&project, "cloak", Step::Base);
    let recipe = base.recipe.as_ref().unwrap();
    let parts = recipe.ingredients.iter();
    let mut parts: Vec<_> = parts.map(|i| (i.paint.code.as_str(), i.drops)).collect();
    parts.sort();
    assert_eq!(parts, [("72.001", 2), ("72.021", 1)]);
}

#[gpui_kit::test]
fn a_mix_that_is_not_used_leaves_the_colour(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open(cx, &knight, &two_alike(&knight));
    screen.settle(cx);
    let before = painted(&screen, cx);
    edit(cx, &screen, 1);
    screen.reach_and_press(cx, "colour-from-mix");
    screen.settle(cx);
    screen.reach_and_press(cx, "cancel");
    screen.settle(cx);
    assert_eq!(painted(&screen, cx), before);
}

/// The agent paints with the same colours: both ask the saved project.
#[gpui_kit::test]
fn the_agent_sees_the_same_colours(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open(cx, &knight, &knight.save());
    screen.settle(cx);
    let shown = painted(&screen, cx);
    let (names, tones) = cx.read(|cx| {
        let state = &screen.desk.read(cx).state;
        assert_eq!(state.shade, Shade::Painted);
        let loaded = state.open.as_ref().unwrap().loaded.as_ref().unwrap();
        let plans = &loaded.view.plan.areas;
        let (coats, unknown) = loaded.stored.project.coats(plans, "front");
        assert!(unknown.is_empty());
        let names: Vec<_> = coats.iter().map(|c| c.area.to_owned()).collect();
        let coats = coats.into_iter().map(|c| (c.tones, c.outlines.to_vec()));
        (names, coats.collect::<Vec<_>>())
    });
    assert_eq!(names, ["cloak", "armour", "belt"]);
    assert_eq!(shown, tones);
    assert!(tones[0].0.shadow.is_some());
}

/// The enlarged picture continues below the bar.
#[gpui_kit::test]
fn a_press_on_the_bar_paints_nothing(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open(cx, &knight, &unpainted(&knight));
    screen.settle(cx);
    screen.click(cx, "add-area");
    screen.click(cx, "picture-front");
    screen.settle(cx);
    choose_paint(cx, &screen, "72.021");
    screen.click(cx, "larger");
    screen.click(cx, "larger");
    let start = screen.find(cx, "canvas").bounds().origin;
    let tool = screen.find(cx, "tool-add").bounds();
    let beside = point(tool.left() - px(2.0), tool.center().y);
    screen.update(cx, |window, cx| {
        window.click_at("canvas", beside - start, cx)
    });
    screen.refresh(cx);
    screen.settle(cx);
    assert!(painted(&screen, cx).is_empty());
    // The same place does paint once the bar is not there.
    let above = point(tool.center().x, tool.top() - px(60.0));
    screen.update(cx, |window, cx| {
        window.click_at("canvas", above - start, cx)
    });
    screen.refresh(cx);
    screen.settle(cx);
    assert_eq!(painted(&screen, cx).len(), 1);
}

#[gpui_kit::test]
fn tools_lie_on_the_picture_and_views_beside_it(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open(cx, &knight, &unpainted(&knight));
    screen.settle(cx);
    screen.click(cx, "add-area");
    screen.click(cx, "picture-front");
    screen.settle(cx);
    let picture = screen.square_in(cx, "canvas");
    let space = screen.find(cx, "canvas").bounds();
    for id in ["tool-add", "tool-take-away", "tool-draw", "larger"] {
        let button = screen.find(cx, id).bounds();
        assert!(button.top() >= picture.bottom(), "{id}: {button:?}");
        assert!(button.right() <= space.right(), "{id}: {button:?}");
    }
    let view = screen.find(cx, "painted-picture").bounds();
    assert!(view.left() >= space.right(), "{view:?}");
    screen.reach_and_press(cx, "tool-draw");
    assert!(screen.is_current(cx, "tool-draw"));
}
