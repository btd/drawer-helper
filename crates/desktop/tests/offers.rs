//! What a changed shelf would do to the open steps of a project.

mod common;

use std::sync::Arc;

use common::{core::knight::Knight, *};
use gpui_kit::TestAppContext;
use paint_core::{project::Project, projects::Stored};

const CHANGED: &str = "Your shelf has changed.";

fn saved(knight: &Knight) -> Stored {
    knight.store.find("Knight").unwrap()
}

fn recipes(project: &Project) -> Vec<String> {
    let steps = project.areas.iter().flat_map(|a| &a.steps);
    steps.map(|s| format!("{:?}", s.recipe)).collect()
}

fn offered(screen: &Screen, cx: &TestAppContext) -> Vec<String> {
    screen.desk.read_with(cx, |desk, _| {
        let open = desk.state.open.as_ref().unwrap();
        open.offers().iter().map(|c| c.at.to_string()).collect()
    })
}

/// Opens the knight after two of its paints left the shelf.
fn without_two(cx: &mut TestAppContext, knight: &Knight) -> Screen {
    let stored = saved(knight);
    take_off(knight, "72.001");
    take_off(knight, "72.021");
    let screen = open(cx, knight, &stored);
    screen.settle(cx);
    screen
}

#[gpui_kit::test]
fn nothing_is_offered_while_the_shelf_is_the_same(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open(cx, &knight, &knight.save());
    screen.settle(cx);
    assert!(offered(&screen, cx).is_empty());
    screen.sees_not(cx, &[CHANGED, "Update these steps"]);
}

#[gpui_kit::test]
fn each_step_is_shown_before_and_after_and_updated(cx: &mut TestAppContext) {
    let knight = knight();
    let before = recipes(&knight.save().project);
    let screen = without_two(cx, &knight);
    let steps = offered(&screen, cx);
    assert!(steps.len() > 1, "{steps:?}");
    assert!(screen.mentions(cx, &format!("{CHANGED} {} steps", steps.len())));
    let count = |cx: &mut TestAppContext, text: &str| {
        let labels = screen.labels(cx);
        labels.iter().filter(|l| *l == text).count()
    };
    assert_eq!(count(cx, "Before"), steps.len());
    assert_eq!(count(cx, "After"), steps.len());
    assert_eq!(recipes(&saved(&knight).project), before);

    screen.reach_and_press(cx, "take-offers");
    screen.settle(cx);
    assert!(offered(&screen, cx).is_empty());
    screen.sees_not(cx, &[CHANGED]);
    let after = saved(&knight);
    assert_ne!(recipes(&after.project), before);
    let text = recipes(&after.project).join("\n");
    assert!(!text.contains("72.001"), "{text}");

    // The focus is on what takes it back, and then the same is offered again.
    screen.press(cx, "enter");
    screen.settle(cx);
    assert_eq!(recipes(&saved(&knight).project), before);
    assert_eq!(offered(&screen, cx), steps);
}

#[gpui_kit::test]
fn kept_recipes_are_not_offered_again_until_something_else_is(cx: &mut TestAppContext) {
    let knight = knight();
    let before = recipes(&knight.save().project);
    let screen = without_two(cx, &knight);
    screen.reach_and_press(cx, "keep-offers");
    screen.settle(cx);
    screen.sees(cx, &["The recipes stay as they are."]);
    screen.sees_not(cx, &[CHANGED]);
    assert_eq!(recipes(&saved(&knight).project), before);

    let again = open(cx, &knight, &saved(&knight));
    again.settle(cx);
    assert!(offered(&again, cx).is_empty());

    // The shelf changes while the project is open.
    take_off(&knight, "72.051");
    take_off(&knight, "72.040");
    again.wait_until(cx, "another offer", |s, cx| !offered(s, cx).is_empty());
    again.settle(cx);
    assert!(again.mentions(cx, CHANGED));
}

#[gpui_kit::test]
fn done_steps_are_left_alone(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = mark(&knight, &knight.save(), "armour");
    let armour = format!("{:?}", stored.project.areas[1].steps);
    let screen = without_two(cx, &knight);
    let steps = offered(&screen, cx);
    assert!(!steps.is_empty());
    assert!(steps.iter().all(|s| !s.starts_with("armour")), "{steps:?}");
    screen.reach_and_press(cx, "take-offers");
    screen.settle(cx);
    assert_eq!(
        format!("{:?}", saved(&knight).project.areas[1].steps),
        armour
    );

    let mut stored = saved(&knight);
    for area in ["cloak", "belt", "pack"] {
        stored = mark(&knight, &stored, area);
    }
    take_off(&knight, "72.051");
    take_off(&knight, "72.040");
    let screen = open(cx, &knight, &stored);
    screen.settle(cx);
    assert!(offered(&screen, cx).is_empty());
    screen.sees_not(cx, &[CHANGED]);
}

#[gpui_kit::test]
fn a_step_can_be_marked_while_the_shelf_is_compared(cx: &mut TestAppContext) {
    let knight = knight();
    knight.save();
    let screen = without_two(cx, &knight);
    let steps = offered(&screen, cx);
    let own = |s: &String| s.starts_with("cloak");
    assert!(steps.iter().any(own), "{steps:?}");
    screen
        .desk
        .update(cx, |desk, cx| desk.mark("cloak", None, true, cx));
    // The project is saved, but not compared again yet.
    screen.wait_until(cx, "marking", |s, cx| {
        s.desk.read_with(cx, |desk, _| !desk.state.is_saving())
    });
    assert!(saved(&knight).project.areas[0].steps.iter().all(|s| s.done));
    assert!(!offered(&screen, cx).iter().any(own));
    screen.settle(cx);
    let left: Vec<_> = steps.iter().filter(|s| !own(s)).cloned().collect();
    assert_eq!(offered(&screen, cx), left);
}

#[gpui_kit::test]
fn a_result_for_an_older_state_is_dropped(cx: &mut TestAppContext) {
    let knight = knight();
    knight.save();
    let screen = without_two(cx, &knight);
    screen.desk.update(cx, |desk, _| {
        let open = desk.state.open.as_mut().unwrap();
        let changes: Vec<_> = open.offers().into_iter().cloned().collect();
        let old = open.loaded.as_ref().unwrap().view.clone();
        // The same project is read again.
        let loaded = open.loaded.as_mut().unwrap();
        loaded.view = Arc::new((*old).clone());
        assert!(!open.is_compared());
        open.compared(old, Vec::new());
        assert!(!open.is_compared());
        assert_eq!(open.offers().len(), changes.len());
        let now = open.loaded.as_ref().unwrap().view.clone();
        open.compared(now, Vec::new());
        assert!(open.is_compared() && open.offers().is_empty());
    });
}

#[gpui_kit::test]
fn a_change_by_the_agent_removes_the_old_offers(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = without_two(cx, &knight);
    assert!(!offered(&screen, cx).is_empty());
    let mut stored = stored;
    for area in ["cloak", "armour", "belt", "pack"] {
        stored = mark(&knight, &stored, area);
    }
    screen.wait_until(cx, "the change", |s, cx| offered(s, cx).is_empty());
    screen.sees_not(cx, &[CHANGED]);
}
