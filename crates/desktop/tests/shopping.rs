//! The shopping list.

mod common;

use common::{
    core::knight::{CLOAK, Knight, on},
    *,
};
use gpui_kit::TestAppContext;
use paint_core::projects::ProjectShopping;
use paint_desktop::state::Place;
use serde_json::{Value, json};

fn colour(name: &str, base: &str) -> Value {
    json!({ "name": name, "colours": { "base": base } })
}

/// Two projects that both need paints.
fn projects(knight: &Knight) {
    save_areas(
        knight,
        "Dragon",
        json!([colour("gem", "#FF2020"), { "name": "axe", "paint": { "code": "72.056" } }]),
    );
    save_areas(
        knight,
        "Orc",
        json!([{ "name": "ring", "paint": { "code": "72.056" } }]),
    );
}

fn list(knight: &Knight, names: &[&str]) -> ProjectShopping {
    let names: Vec<_> = names.iter().map(|n| (*n).to_owned()).collect();
    let paints = core::store_in(&data(knight)).paints().unwrap();
    knight.store.shopping(&names, &paints).unwrap()
}

fn copied(cx: &TestAppContext) -> String {
    cx.read_from_clipboard().unwrap().text().unwrap()
}

fn place(screen: &Screen, cx: &TestAppContext) -> Place {
    screen.desk.read_with(cx, |desk, _| desk.state.place)
}

#[gpui_kit::test]
fn all_projects_with_what_is_needed_first(cx: &mut TestAppContext) {
    let knight = knight();
    projects(&knight);
    let list = list(&knight, &[]);
    assert!(!list.needed.is_empty());
    let screen = start(cx, &data(&knight));
    screen.settle(cx);
    screen.click(cx, "shopping-list");
    screen.settle(cx);
    screen.sees(cx, &["Shopping list", "Needed", "Glorious Gold", "72.056"]);
    screen.sees(cx, &["Dragon: axe", "Orc: ring"]);
    screen.sees_not(cx, &["Not owned", "Only "]);
    for want in list.needed.iter().chain(&list.optional) {
        screen.sees(cx, &[&want.paint.name, &want.paint.code]);
    }
    let labels = screen.labels(cx);
    let at = |text: &str| labels.iter().position(|l| l == text);
    assert_eq!(
        at("Comes closer, optional").is_some(),
        !list.optional.is_empty()
    );

    screen.reach_and_press(cx, "copy-list");
    screen.sees(cx, &["The list is copied."]);
    let text = copied(cx);
    assert!(
        text.contains("Vallejo 72.056 Glorious Gold (Game Color Metallic)"),
        "{text}"
    );
    screen.press(cx, "escape");
    assert_eq!(place(&screen, cx), Place::Projects);
}

#[gpui_kit::test]
fn one_project_or_all(cx: &mut TestAppContext) {
    let knight = knight();
    projects(&knight);
    let orc = knight.store.find("Orc").unwrap();
    let screen = open(cx, &knight, &orc);
    screen.settle(cx);
    screen.click(cx, "shopping-list");
    screen.settle(cx);
    assert!(screen.is_current(cx, "list-only"));
    screen.sees(cx, &["Only Orc", "All projects", "Orc: ring"]);
    screen.sees_not(cx, &["Dragon"]);
    screen.click(cx, "list-all");
    screen.settle(cx);
    assert!(screen.is_current(cx, "list-all"));
    screen.sees(cx, &["Orc: ring", "Dragon: axe"]);

    // The shelf leads back to the list, and what was bought is gone from it.
    screen.click(cx, "shelf");
    own(&knight, &["72.056"]);
    screen.click(cx, "back");
    assert_eq!(place(&screen, cx), Place::Shopping);
    screen.wait_until(cx, "the new list", |s, cx| !s.shows(cx, "Glorious Gold"));
    screen.click(cx, "back");
    assert_eq!(place(&screen, cx), Place::Project);
    assert!(
        screen
            .desk
            .read_with(cx, |desk, _| desk.state.shopping.is_none())
    );
}

#[gpui_kit::test]
fn needed_and_optional_paints_are_copied_in_the_language_of_the_app(cx: &mut TestAppContext) {
    for (language, heading) in [
        ("en", "Comes closer, optional"),
        ("ru", "Для большей точности, по желанию"),
    ] {
        let knight = knight();
        projects(&knight);
        knight.save();
        take_off(&knight, "72.001");
        save_areas(&knight, "Goblin", json!([colour("boots", "#603429")]));
        let list = list(&knight, &[]);
        assert!(
            !list.needed.is_empty() && !list.optional.is_empty(),
            "{list:?}"
        );
        let screen = start_in(cx, &data(&knight), language, (1440.0, 900.0));
        screen.settle(cx);
        screen.click(cx, "shopping-list");
        screen.settle(cx);
        screen.reach_and_press(cx, "copy-list");
        let lines = |wants: &[paint_core::projects::ProjectWant]| {
            let line = |w: &paint_core::projects::ProjectWant| {
                let range = w.paint.range.clone().unwrap();
                format!("{} ({range})", w.paint.label())
            };
            wants.iter().map(line).collect::<Vec<_>>().join("\n")
        };
        let (needed, optional) = (lines(&list.needed), lines(&list.optional));
        assert_eq!(copied(cx), format!("{needed}\n\n{heading}\n{optional}"));
    }
}

#[gpui_kit::test]
fn nothing_to_buy(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = start(cx, &data(&knight));
    screen.settle(cx);
    screen.click(cx, "shopping-list");
    screen.settle(cx);
    screen.sees(
        cx,
        &["There is no unfinished project, so there is nothing to buy."],
    );
    screen.sees_not(cx, &["Copy list", "Needed"]);

    own(&knight, &["72.056"]);
    let axe = json!([{ "name": "axe", "paint": { "code": "72.056" } }]);
    save_areas(&knight, "Orc", axe);
    screen.wait_for(cx, "Nothing needs to be bought.");
}

#[gpui_kit::test]
fn the_list_of_a_deleted_project_becomes_that_of_all(cx: &mut TestAppContext) {
    let knight = knight();
    projects(&knight);
    let orc = knight.store.find("Orc").unwrap();
    let screen = open(cx, &knight, &orc);
    screen.settle(cx);
    screen.click(cx, "shopping-list");
    screen.settle(cx);
    knight.store.delete("Orc", &orc.revision).unwrap();
    screen.wait_for(cx, "Dragon: axe");
    screen.sees_not(cx, &["Only Orc", "Orc: ring"]);
    screen.press(cx, "escape");
    assert_eq!(place(&screen, cx), Place::Projects);
}

#[gpui_kit::test]
fn a_paint_for_an_effect_is_listed_with_it(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = save_areas(&knight, "Knight", json!([on("front", "cloak", CLOAK)]));
    let gold = json!({ "effect": "mud", "on": [{ "areas": ["cloak"] }],
        "paints": { "main": { "code": "72.056" } } });
    let replanned = knight.replan(&stored, json!({ "effects": [gold] }));
    let stored = change(&knight, &stored, |p| *p = replanned.project);
    let screen = open(cx, &knight, &stored);
    screen.settle(cx);
    screen.click(cx, "shopping-list");
    screen.settle(cx);
    screen.sees(cx, &["Glorious Gold", "Knight: Mud"]);
}
