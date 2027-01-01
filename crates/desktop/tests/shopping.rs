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

const SILVER: &str = "cannot-get-Vallejo-72.052";
const UNDO: &str = if cfg!(target_os = "macos") {
    "cmd-z"
} else {
    "ctrl-z"
};

/// Two projects that need a metallic paint like which both makers have another one.
fn need_silver(knight: &Knight) {
    for (name, area) in [("Dragon", "axe"), ("Orc", "ring")] {
        let areas = json!([{ "name": area, "paint": { "code": "72.052" } }]);
        save_areas(knight, name, areas);
    }
}

fn is_marked(knight: &Knight, code: &str) -> bool {
    let paints = core::store_in(&data(knight)).paints().unwrap();
    paints.iter().any(|p| p.code == code && p.unavailable)
}

fn needs_silver(knight: &Knight, name: &str) -> bool {
    let wants = list(knight, &[name]).needed;
    wants.iter().any(|w| w.paint.code == "72.052")
}

#[gpui_kit::test]
fn a_paint_that_is_sold_out_is_replaced_in_all_projects(cx: &mut TestAppContext) {
    let knight = knight();
    need_silver(&knight);
    let screen = start(cx, &data(&knight));
    screen.settle(cx);
    screen.click(cx, "shopping-list");
    screen.settle(cx);
    screen.sees_not(cx, &["Wanted", "What to take instead"]);
    screen.click(cx, SILVER);
    screen.settle(cx);
    assert!(is_marked(&knight, "72.052"));
    screen.sees(
        cx,
        &[
            "For 2 steps in 2 projects",
            "Another Vallejo",
            "Warpaints Fanatic",
        ],
    );
    screen.sees_not(cx, &["Mix it"]);
    let [same, other] = ["way-same-series", "way-other-series"].map(|id| screen.find(cx, id));
    assert_eq!(same.bounds().size, other.bounds().size);
    assert_eq!(same.bounds().top(), other.bounds().top());

    screen.reach_and_press(cx, "way-same-series");
    screen.settle(cx);
    assert!(screen.mentions(cx, "Instead of Silver: "));
    assert!(!needs_silver(&knight, "Dragon") && !needs_silver(&knight, "Orc"));
    // The keyboard leads back at once.
    screen.press(cx, "enter");
    screen.settle(cx);
    assert!(needs_silver(&knight, "Dragon") && needs_silver(&knight, "Orc"));
    assert!(is_marked(&knight, "72.052"));
    screen.wait_until(cx, "the list as it was", |s, cx| {
        s.mentions(cx, "For 2 steps in 2 projects")
    });

    // Opened again later, and the mark taken back.
    screen.press(cx, "escape");
    screen.click(cx, "shopping-list");
    screen.settle(cx);
    screen.sees_not(cx, &["Another Vallejo"]);
    screen.click(cx, "ways-Vallejo-72.052");
    screen.settle(cx);
    screen.sees(cx, &["Another Vallejo"]);
    screen.click(cx, SILVER);
    screen.settle(cx);
    assert!(!is_marked(&knight, "72.052"));
    screen.sees_not(cx, &["Another Vallejo", "What to take instead"]);
}

#[gpui_kit::test]
fn a_pure_paint_leaves_the_shadow_to_a_mix(cx: &mut TestAppContext) {
    let mut knight = knight();
    own(&knight, &["72.005", "72.035", "72.039"]);
    knight.paints = core::store_in(&data(&knight)).paints().unwrap();
    let shadow = json!({ "lab": [62.6, 5.1, 60.4] });
    let mane = json!([{
        "name": "mane", "surface": "textured",
        "paint": { "code": "72.005" }, "colours": { "shadow": shadow },
    }]);
    let lion = save_areas(&knight, "Lion", mane);
    take_off(&knight, "72.005");
    let screen = open(cx, &knight, &lion);
    screen.settle(cx);
    screen.click(cx, "shopping-list");
    screen.settle(cx);
    screen.click(cx, "cannot-get-Vallejo-72.005");
    screen.settle(cx);
    screen.sees(cx, &["The other steps are mixed from your paints."]);
    screen.click(cx, "way-other-series");
    screen.settle(cx);
    assert!(screen.mentions(cx, "Instead of Moon Yellow: "));
    let needed = list(&knight, &["Lion"]).needed;
    assert!(needed.iter().all(|w| w.paint.code != "72.005"));
    let pure = needed.iter().find(|w| w.paint.code.starts_with("WP"));
    assert_eq!(pure.unwrap().needed_for.len(), 1);

    // Once it is there, each recipe still stands beside the colour that was wanted.
    own(&knight, &[&pure.unwrap().paint.code]);
    let lion = knight.store.find("Lion").unwrap();
    let screen = open(cx, &knight, &lion);
    screen.settle(cx);
    screen.click(cx, "step-base");
    screen.settle(cx);
    let labels = screen.labels(cx).into_iter();
    assert_eq!(labels.filter(|l| l == "Wanted").count(), 2);
}

#[gpui_kit::test]
fn the_list_of_one_project_replaces_only_there(cx: &mut TestAppContext) {
    let knight = knight();
    need_silver(&knight);
    let orc = knight.store.find("Orc").unwrap();
    let screen = open(cx, &knight, &orc);
    screen.settle(cx);
    screen.click(cx, "shopping-list");
    screen.settle(cx);
    screen.click(cx, SILVER);
    screen.settle(cx);
    assert!(!screen.mentions(cx, "For 2 steps"));
    screen.click(cx, "way-other-series");
    screen.settle(cx);
    assert!(needs_silver(&knight, "Dragon") && !needs_silver(&knight, "Orc"));
    screen.press(cx, UNDO);
    screen.settle(cx);
    assert!(needs_silver(&knight, "Orc"));
}

#[gpui_kit::test]
fn a_project_changed_in_the_meantime_is_named(cx: &mut TestAppContext) {
    let knight = knight();
    need_silver(&knight);
    let screen = start(cx, &data(&knight));
    screen.settle(cx);
    screen.click(cx, "shopping-list");
    screen.settle(cx);
    screen.click(cx, SILVER);
    screen.settle(cx);
    screen.click(cx, "way-same-series");
    screen.settle(cx);
    let orc = knight.store.find("Orc").unwrap();
    change(&knight, &orc, |p| p.note = Some("Mine".into()));
    screen.click(cx, "take-back");
    screen.settle(cx);
    assert!(screen.mentions(cx, "Orc was changed elsewhere"));
    assert!(needs_silver(&knight, "Dragon") && !needs_silver(&knight, "Orc"));
}

#[gpui_kit::test]
fn nothing_comes_close_to_a_sold_out_paint(cx: &mut TestAppContext) {
    let dir = knight();
    let paints = core::store_in(&data(&dir)).paints().unwrap();
    let far = paints.iter().find(|p| {
        let found =
            paint_core::replacements::replace(&paint_core::mixer::KubelkaMunk, &paints, p, &[]);
        !p.owned && p.in_use && !p.mixable && found.ways.is_empty()
    });
    let far = far.expect("a paint without another one like it").clone();
    save_areas(
        &dir,
        "Orc",
        json!([{ "name": "ring", "paint": { "vendor": far.vendor, "code": far.code } }]),
    );
    let screen = start(cx, &data(&dir));
    screen.settle(cx);
    screen.click(cx, "shopping-list");
    screen.settle(cx);
    screen.click(cx, &format!("cannot-get-{}-{}", far.vendor, far.code));
    screen.settle(cx);
    screen.sees(cx, &["Nothing you can get comes close."]);
}
