mod common;

use std::{
    fs,
    time::{Duration, Instant},
};

use common::*;
use gpui_kit::TestAppContext;
use paint_desktop::state::Place;

/// Waits for a text, which must come within the time of SC-009.
fn soon(screen: &Screen, cx: &mut TestAppContext, text: &str) {
    let start = Instant::now();
    screen.wait_for(cx, text);
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "{text} took {:?}",
        start.elapsed()
    );
}

fn place(screen: &Screen, cx: &TestAppContext) -> Place {
    cx.read(|cx| screen.desk.read(cx).state.place)
}

#[gpui_kit::test]
fn a_step_marked_by_the_agent_changes_nothing_on_screen(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    screen.click(cx, "area-1");
    mark(&knight, &stored, "armour");
    screen.wait_until(cx, "the mark", |s, cx| {
        s.desk.read_with(cx, |desk, _| {
            let loaded = desk.state.open.as_ref().unwrap().loaded.as_ref();
            let area = &loaded.unwrap().stored.project.areas[1];
            area.steps.iter().all(|s| s.done)
        })
    });
    assert!(screen.is_current(cx, "area-1"));
    screen.sees_not(cx, &["was changed"]);
}

#[gpui_kit::test]
fn a_changed_recipe_is_pointed_out(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    let stored = change(&knight, &stored, |p| {
        let recipe = p.areas[0].steps[1].recipe.as_mut().unwrap();
        recipe.ingredients[0].drops += 1;
    });
    soon(&screen, cx, "The recipe for cloak was changed: Base.");
    screen.click(cx, "close-0");
    screen.sees_not(cx, &["was changed"]);
    // Another area is not on screen, so there is nothing to point out.
    change(&knight, &stored, |p| {
        p.areas[1].note = Some("Drybrush".into());
        let recipe = p.areas[1].steps[0].recipe.as_mut().unwrap();
        recipe.ingredients[0].drops += 1;
    });
    screen.wait_until(cx, "the change", |s, cx| {
        cx.read(|cx| {
            let open = s.desk.read(cx).state.open.as_ref().unwrap();
            open.areas()[1].note.is_some()
        })
    });
    screen.sees_not(cx, &["was changed"]);
}

#[gpui_kit::test]
fn a_renamed_project_stays_open(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    screen.click(cx, "area-2");
    change(&knight, &stored, |p| p.name = "Paladin".into());
    soon(&screen, cx, "Paladin");
    assert!(screen.is_current(cx, "area-2"));
}

#[gpui_kit::test]
fn a_deleted_project_leads_to_the_list(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    knight.store.delete("Knight", &stored.revision).unwrap();
    soon(&screen, cx, "The project Knight no longer exists.");
    assert_eq!(place(&screen, cx), Place::Projects);
}

#[gpui_kit::test]
fn a_damaged_project_is_explained_and_comes_back(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    let file = knight.projects().join(stored.folder()).join("project.json");
    let good = fs::read(&file).unwrap();
    fs::write(&file, "{ not json").unwrap();
    screen.wait_until(cx, "the problem", |s, cx| {
        s.labels(cx).iter().any(|l| l.contains("is damaged"))
    });
    assert_eq!(place(&screen, cx), Place::Project);
    screen.sees_not(cx, &["Shadow"]);
    fs::write(&file, good).unwrap();
    soon(&screen, cx, "Shadow");
}

#[gpui_kit::test]
fn a_removed_area_is_explained(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    screen.click(cx, "area-1");
    change(&knight, &stored, |p| {
        p.areas.remove(1);
    });
    soon(&screen, cx, "armour is no longer in this project.");
    assert!(screen.is_current(cx, "area-0"));
}

#[gpui_kit::test]
fn a_damaged_shelf_hides_recipes_with_a_reason(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    let file = data(&knight).join("shelf.json");
    let good = fs::read(&file).unwrap();
    fs::write(&file, "{ not json").unwrap();
    screen.wait_until(cx, "the problem", |s, cx| {
        let labels = s.labels(cx);
        labels
            .iter()
            .any(|l| l.contains("shelf.json") && l.contains("is damaged"))
    });
    screen.sees_not(cx, &["Shadow", "Not owned"]);
    fs::write(&file, good).unwrap();
    soon(&screen, cx, "Shadow");
}

#[gpui_kit::test]
fn a_sold_out_paint_is_replaced_at_its_step(cx: &mut TestAppContext) {
    let knight = knight();
    let axe = serde_json::json!([{ "name": "axe", "paint": { "code": "72.056" } }]);
    let stored = save_areas(&knight, "Orc", axe);
    let screen = open(cx, &knight, &stored);
    screen.settle(cx);
    screen.click(cx, "step-base");
    screen.settle(cx);
    screen.click(cx, "cannot-get-Vallejo-72.056");
    screen.settle(cx);
    screen.sees(cx, &["Another Vallejo", "Warpaints Fanatic"]);
    screen.click(cx, "way-other-series");
    screen.settle(cx);
    assert_eq!(place(&screen, cx), Place::Step);
    assert!(screen.mentions(cx, "Instead of Glorious Gold: True Copper."));
    screen.sees(cx, &["WP3184"]);
    screen.click(cx, "take-back");
    screen.settle(cx);
    screen.sees(cx, &["72.056", "Another Vallejo"]);
    screen.sees_not(cx, &["Instead of Glorious Gold: True Copper."]);
}
