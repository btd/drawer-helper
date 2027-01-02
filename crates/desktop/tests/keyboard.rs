//! Everything the user can do, with the keyboard alone.

mod common;
#[path = "../../core/tests/models/mod.rs"]
mod shapes;

use std::{fs, path::Path};

use common::{
    core::{
        self, Card, cell, paint,
        photo_of::{self, Shot, photo_of_sheet},
        store_in,
    },
    *,
};
use gpui_kit::{TestAppContext, px, test::ElementSnapshot};
use paint_core::{plan::Step, projects::Stored};
use paint_desktop::state::Place;
use serde_json::json;

const HEIGHT: f32 = 900.0;
/// More controls than any place has.
const MOST: usize = 400;

fn focused(screen: &Screen, cx: &mut TestAppContext) -> Vec<ElementSnapshot> {
    let elements = screen.elements(cx).into_iter();
    let mut all: Vec<_> = elements
        .filter(|e| e.try_focused() == Ok(Some(true)))
        .collect();
    // A text field has the focus together with a part without a name inside it.
    if let Some(field) = all.iter().find(|e| e.label().is_some()) {
        let field = field.bounds();
        all.retain(|e| e.label().is_some() || !field.contains(&e.bounds().center()));
    }
    all
}

/// The name of the control that has the focus. It must be the only one, and in the window.
#[track_caller]
fn focus(screen: &Screen, cx: &mut TestAppContext) -> Option<String> {
    let all = focused(screen, cx);
    assert!(all.len() <= 1, "{} have the focus", all.len());
    let bounds = all.first()?.bounds();
    assert!(
        bounds.top() >= px(0.0) && bounds.bottom() <= px(HEIGHT),
        "{:?} has the focus out of sight: {bounds:?}",
        all[0].label()
    );
    Some(all[0].label().unwrap_or_default().to_owned())
}

/// Moves on with Tab until this control has the focus.
#[track_caller]
fn reach(screen: &Screen, cx: &mut TestAppContext, id: &str) {
    for _ in 0..MOST {
        let has = screen.find(cx, id).try_focused() == Ok(Some(true));
        if has {
            focus(screen, cx);
            return;
        }
        screen.press(cx, "tab");
        focus(screen, cx).expect("Tab leads to a control");
    }
    panic!("{id} is not reached with Tab");
}

#[track_caller]
fn use_it(screen: &Screen, cx: &mut TestAppContext, id: &str, key: &str) {
    reach(screen, cx, id);
    screen.press(cx, key);
    screen.settle(cx);
}

#[gpui_kit::test]
fn projects_areas_pictures_and_language(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let folder = stored.folder();
    let screen = open(cx, &knight, &stored);
    use_it(&screen, cx, "back", "enter");
    use_it(&screen, cx, "language-ru", "space");
    screen.sees(cx, &["Проекты"]);
    use_it(&screen, cx, "language-en", "enter");
    use_it(&screen, cx, &format!("project-{folder}"), "enter");
    screen.wait_until(cx, "the project", |s, cx| s.mentions(cx, "cloak"));

    reach(&screen, cx, "area-0");
    screen.press(cx, "down");
    assert!(screen.is_current(cx, "area-1"));
    let name = stored.project.areas[1].name();
    assert!(focus(&screen, cx).unwrap().starts_with(name));
    use_it(&screen, cx, "area-0", "space");
    assert!(screen.is_current(cx, "area-0"));

    use_it(&screen, cx, "picture-back", "enter");
    assert!(screen.is_current(cx, "picture-back"));
    use_it(&screen, cx, "shelf", "enter");
    screen.sees(cx, &["Shelf"]);
    use_it(&screen, cx, "back", "enter");
    assert!(screen.mentions(cx, "cloak"));
}

#[gpui_kit::test]
fn shift_tab_goes_the_same_way_back(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    let mut way = Vec::new();
    for _ in 0..6 {
        screen.press(cx, "tab");
        way.push(focus(&screen, cx).unwrap());
    }
    for expected in way.iter().rev().skip(1) {
        screen.press(cx, "shift-tab");
        assert_eq!(&focus(&screen, cx).unwrap(), expected);
    }
}

#[gpui_kit::test]
fn paints_are_found_added_and_removed(cx: &mut TestAppContext) {
    let knight = knight();
    let data = data(&knight);
    let owned = |code: &str| paint(&store_in(&data), code).owned;
    let screen = shelf(cx, &data);
    screen.input(cx, "72.002");
    screen.press(cx, "enter");
    screen.settle(cx);
    assert!(owned("72.002"));

    screen.replace(cx, "72.003");
    use_it(&screen, cx, "add-Vallejo-72.003", "enter");
    assert!(owned("72.003"));

    // To buy or to mix.
    screen.press(cx, FIND);
    screen.replace(cx, "72.031");
    use_it(&screen, cx, "paint-Vallejo-72.031", "enter");
    use_it(&screen, cx, "cannot-get-Vallejo-72.031", "space");
    use_it(&screen, cx, "add", "enter");
    assert!(owned("72.031"));
    use_it(&screen, cx, "remove", "space");
    assert!(!owned("72.031"));
    use_it(&screen, cx, "undo", "enter");
    assert!(owned("72.031"));
    screen.press(cx, "escape");

    screen.press(cx, FIND);
    screen.replace(cx, "Moss Dream");
    use_it(&screen, cx, "add-other", "enter");
    for (field, text) in [("vendor", "Other"), ("code", "M-1"), ("colour", "2f6f73")] {
        for _ in 0..MOST {
            if screen.find(cx, &format!("field-{field}")).try_focused() == Ok(Some(true)) {
                break;
            }
            screen.press(cx, "tab");
        }
        screen.input(cx, text);
    }
    use_it(&screen, cx, "type-matte", "space");
    use_it(&screen, cx, "add-new", "enter");
    screen.wait_for(cx, "Other M-1 Moss Dream is on your shelf.");
}

fn card(dir: &Path) -> std::path::PathBuf {
    let card = Card::new()
        .patch(cell(2, 2), [128; 3])
        .patch(cell(3, 2), [40, 60, 150]);
    card.save(dir, "card.png")
}

#[gpui_kit::test]
fn colours_are_refined_and_removed(cx: &mut TestAppContext) {
    let knight = knight();
    let data = data(&knight);
    let photo = card(&data);
    let photos = |code: &str| paint(&store_in(&data), code).photos;
    let screen = shelf(cx, &data);
    use_it(&screen, cx, "refine", "enter");
    reach(&screen, cx, "choose-photo");
    screen.press(cx, "enter");
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|_| Some(vec![photo]));
    screen.refresh(cx);
    screen.settle(cx);

    use_it(&screen, cx, "neutral-grey", "enter");
    // The cross starts in the middle, on the grey place.
    use_it(&screen, cx, "photo", "enter");
    screen.sees(cx, &["2. Click a paint"]);
    reach(&screen, cx, "photo");
    screen.press(cx, "pagedown");
    screen.press(cx, "pageup");
    for _ in 0..20 {
        screen.press(cx, "right");
    }
    screen.press(cx, "enter");
    screen.settle(cx);
    screen.sees(cx, &["Which paint is this?"]);
    screen.input(cx, "72.021");
    screen.press(cx, "enter");
    screen.settle(cx);
    use_it(&screen, cx, "change-0", "enter");
    screen.press(cx, "escape");
    screen.settle(cx);

    // Leaving asks, and the question is answered with the keyboard.
    screen.press(cx, "escape");
    use_it(&screen, cx, "stay", "enter");
    use_it(&screen, cx, "save-photo", "enter");
    screen.wait_for(cx, "1 colour is saved.");
    assert_eq!(photos("72.021"), 1);

    use_it(&screen, cx, "paint-Vallejo-72.021", "enter");
    screen.wait_until(cx, "the measurement", |s, cx| s.shows(cx, "card.png"));
    use_it(&screen, cx, "remove-reading-0", "enter");
    screen.wait_until(cx, "removing", |_, _| photos("72.021") == 0);
    use_it(&screen, cx, "undo", "enter");
    assert_eq!(photos("72.021"), 1);
}

#[gpui_kit::test]
fn news_never_move_the_focus(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    reach(&screen, cx, "area-1");
    let before = focus(&screen, cx);
    let changed = change(&knight, &stored, |p| p.name = "Paladin".into());
    screen.wait_for(cx, "Paladin");
    assert_eq!(focus(&screen, cx), before);
    own(&knight, &["72.002"]);
    mark(&knight, &changed, "cloak");
    screen.wait_until(cx, "the mark", |s, cx| {
        s.desk.read_with(cx, |desk, _| {
            let open = desk.state.open.as_ref().unwrap();
            open.loaded.as_ref().unwrap().stored.project.areas[0]
                .steps
                .iter()
                .all(|s| s.done)
        })
    });
    assert_eq!(focus(&screen, cx), before);

    screen.press(cx, FIND);
    screen.settle(cx);
    screen.input(cx, "72.0");
    let before = focus(&screen, cx);
    own(&knight, &["72.003"]);
    screen.wait_until(cx, "the paint", |s, cx| {
        s.desk.read_with(cx, |desk, _| {
            let Some(Ok(paints)) = &desk.state.shelf.paints else {
                return false;
            };
            paints.iter().any(|p| p.code == "72.003" && p.owned)
        })
    });
    assert_eq!(focus(&screen, cx), before);
    screen.input(cx, "0");
    let query = screen
        .desk
        .read_with(cx, |desk, _| desk.state.shelf.query.clone());
    assert_eq!(query, "72.00");
}

#[gpui_kit::test]
fn the_window_starts_without_a_surprise(cx: &mut TestAppContext) {
    let knight = knight();
    let memory = json!({ "version": 1 });
    fs::write(data(&knight).join("desktop.json"), memory.to_string()).unwrap();
    let screen = start(cx, &data(&knight));
    screen.settle(cx);
    assert_eq!(focus(&screen, cx), None);
    screen.press(cx, "enter");
    screen.sees(cx, &["Projects"]);
}

const UNDO: &str = if cfg!(target_os = "macos") {
    "cmd-z"
} else {
    "ctrl-z"
};

fn place(screen: &Screen, cx: &TestAppContext) -> Place {
    screen.desk.read_with(cx, |desk, _| desk.state.place)
}

/// The cross in the picture.
fn cross(screen: &Screen, cx: &TestAppContext) -> [f64; 2] {
    screen.desk.read_with(cx, |desk, _| desk.view.cross.0)
}

/// How many outlines and open corners there are.
fn drawn(screen: &Screen, cx: &TestAppContext) -> (usize, usize) {
    screen.desk.read_with(cx, |desk, _| {
        let sheet = desk.state.outlining().and_then(|o| o.sheet());
        sheet.map_or((0, 0), |s| (s.outlines.len(), s.corners.len()))
    })
}

fn saved(knight: &core::knight::Knight) -> Stored {
    knight.store.find("Knight").unwrap()
}

/// Goes to a place and back again with Escape.
#[track_caller]
fn there_and_back(screen: &Screen, cx: &mut TestAppContext, id: &str, to: Place) {
    let from = place(screen, cx);
    use_it(screen, cx, id, "enter");
    assert_eq!(place(screen, cx), to, "{id}");
    focus(screen, cx);
    screen.press(cx, "escape");
    screen.settle(cx);
    assert_eq!(place(screen, cx), from, "back from {id}");
}

#[gpui_kit::test]
fn every_way_leads_there_and_back(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = start(cx, &data(&knight));
    screen.settle(cx);
    there_and_back(&screen, cx, "new-project", Place::Create);
    there_and_back(&screen, cx, "shopping-list", Place::Shopping);

    use_it(
        &screen,
        cx,
        &format!("project-{}", stored.folder()),
        "enter",
    );
    screen.wait_until(cx, "the project", |s, cx| s.mentions(cx, "cloak"));
    screen.settle(cx);
    there_and_back(&screen, cx, "shopping-list", Place::Shopping);
    there_and_back(&screen, cx, "add-area", Place::Outline);
    there_and_back(&screen, cx, "edit-area", Place::Outline);
    there_and_back(&screen, cx, "edit-project", Place::Settings);
    there_and_back(&screen, cx, "step-base", Place::Step);
    use_it(&screen, cx, "step-base", "space");
    there_and_back(&screen, cx, "mix-own", Place::Mixing);
    screen.press(cx, "escape");

    use_it(&screen, cx, "shelf", "enter");
    there_and_back(&screen, cx, "mix-colour", Place::Colour);
    use_it(&screen, cx, "paint-Vallejo-72.021", "enter");
    use_it(&screen, cx, "correct", "enter");
    screen.sees(cx, &["Correct a paint"]);
    screen.press(cx, "escape");
    screen.sees_not(cx, &["Correct a paint"]);
    screen.sees(cx, &["Correct"]);
}

#[gpui_kit::test]
fn an_area_is_outlined_and_gets_a_colour(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open(cx, &knight, &knight.save());
    screen.settle(cx);
    use_it(&screen, cx, "add-area", "enter");
    reach(&screen, cx, "canvas");

    let steps = [
        ("left", [-0.01, 0.0]),
        ("right", [0.01, 0.0]),
        ("up", [0.0, -0.01]),
        ("down", [0.0, 0.01]),
        ("home", [-0.1, 0.0]),
        ("end", [0.1, 0.0]),
        ("pageup", [0.0, -0.1]),
        ("pagedown", [0.0, 0.1]),
    ];
    for (key, by) in steps {
        let before = cross(&screen, cx);
        screen.press(cx, key);
        let after = cross(&screen, cx);
        for side in [0, 1] {
            let moved = after[side] - before[side];
            assert!((moved - by[side]).abs() < 1e-9, "{key}: {moved}");
        }
    }

    // A shape by its corners. Enter closes it.
    screen.press(cx, "d");
    for key in ["home", "pageup", "end"] {
        screen.press(cx, "space");
        screen.press(cx, key);
    }
    assert_eq!(drawn(&screen, cx), (0, 3));
    screen.press(cx, UNDO);
    assert_eq!(drawn(&screen, cx), (0, 2));
    screen.press(cx, "space");
    screen.press(cx, "enter");
    screen.settle(cx);
    assert_eq!(drawn(&screen, cx), (1, 0));
    screen.press(cx, UNDO);
    screen.settle(cx);
    assert_eq!(drawn(&screen, cx), (0, 0));

    // A mark, and what does not belong to it.
    screen.press(cx, "a");
    screen.press(cx, "enter");
    screen.settle(cx);
    assert_eq!(drawn(&screen, cx).0, 1);
    screen.press(cx, "t");
    assert!(screen.is_current(cx, "tool-take-away"));
    screen.press(cx, "space");
    screen.settle(cx);
    use_it(&screen, cx, "undo-mark", "enter");
    assert_eq!(drawn(&screen, cx).0, 1);

    // Its colour comes from a place in another picture.
    use_it(&screen, cx, "colour-from-picture", "enter");
    use_it(&screen, cx, "picture-back", "enter");
    use_it(&screen, cx, "canvas", "enter");
    screen.sees(cx, &["New area"]);
    assert_eq!(drawn(&screen, cx).0, 1);
    reach(&screen, cx, "area-name");
    screen.input(cx, "strap");
    // Both keys switch a highlight, and the focus stays on its card.
    use_it(&screen, cx, "show-highlights", "enter");
    let is_ticked = |cx: &TestAppContext, step: Step| {
        screen.desk.read_with(cx, |desk, _| {
            let own = desk.state.outlining().unwrap();
            desk.chosen_steps(own).contains(&step)
        })
    };
    for (card, step) in [
        ("shadow", Step::Shadow),
        ("layers", Step::Highlight),
        ("dry-brush", Step::DryBrush),
        ("edges", Step::Edges),
    ] {
        let is_on = is_ticked(cx, step);
        for (key, now) in [("space", !is_on), ("enter", is_on)] {
            use_it(&screen, cx, card, key);
            assert_eq!(is_ticked(cx, step), now, "{card} with {key}");
            assert_eq!(screen.find(cx, card).try_focused(), Ok(Some(true)));
        }
    }
    use_it(&screen, cx, "save-area", "enter");
    screen.wait_for(cx, "strap is added.");
    screen.settle(cx);
    assert_eq!(saved(&knight).project.areas.len(), 5);
    // The shortcut takes back what was saved.
    screen.press(cx, UNDO);
    screen.settle(cx);
    assert_eq!(saved(&knight).project.areas.len(), 4);
}

#[gpui_kit::test]
fn an_effect_is_added_changed_and_removed(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open(cx, &knight, &knight.save());
    screen.settle(cx);
    use_it(&screen, cx, "add-effect", "enter");
    use_it(&screen, cx, "cancel-effect", "enter");
    use_it(&screen, cx, "add-effect", "space");
    use_it(&screen, cx, "add-chips", "enter");
    assert_eq!(place(&screen, cx), Place::Effect);
    use_it(&screen, cx, "canvas", "space");
    use_it(&screen, cx, "undo-stroke", "enter");
    use_it(&screen, cx, "canvas", "enter");
    use_it(&screen, cx, "a-lot", "space");
    use_it(&screen, cx, "made-of-cloak", "enter");
    use_it(&screen, cx, "material-metal", "enter");
    use_it(&screen, cx, "effect-chips-dark", "enter");
    use_it(&screen, cx, "colour-from-picture", "enter");
    use_it(&screen, cx, "canvas", "enter");
    use_it(&screen, cx, "brush-on", "enter");
    use_it(&screen, cx, "erase", "enter");
    use_it(&screen, cx, "save-effect", "enter");
    screen.wait_until(cx, "the project", |s, cx| place(s, cx) == Place::Project);
    screen.settle(cx);
    let project = saved(&knight).project;
    assert_eq!(project.effects.len(), 1);
    assert_eq!(project.effects[0].places[0].strokes.len(), 1);
    assert!(project.areas[0].input.material.is_some());

    use_it(&screen, cx, "clean", "enter");
    use_it(&screen, cx, "with-effects", "enter");
    use_it(&screen, cx, "edit-effect-chips", "enter");
    use_it(&screen, cx, "remove-effect", "enter");
    screen.wait_until(cx, "the project", |s, cx| place(s, cx) == Place::Project);
    screen.settle(cx);
    assert!(saved(&knight).project.effects.is_empty());
}

#[gpui_kit::test]
fn a_highlight_is_brushed_away_and_back(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open(cx, &knight, &knight.save());
    screen.settle(cx);
    use_it(&screen, cx, "edit-area", "enter");
    let is_on = screen.desk.read_with(cx, |desk, _| {
        desk.chosen_steps(desk.state.outlining().unwrap())
            .contains(&Step::Highlight)
    });
    if !is_on {
        use_it(&screen, cx, "layers", "space");
    }
    use_it(&screen, cx, "layers-places", "enter");
    use_it(&screen, cx, "canvas", "space");
    let save = |cx: &mut TestAppContext| {
        use_it(&screen, cx, "back-to-outline", "enter");
        use_it(&screen, cx, "save-area", "enter");
        screen.wait_until(cx, "the project", |s, cx| place(s, cx) == Place::Project);
        screen.settle(cx);
        saved(&knight).project.areas[0].leave_out.clone()
    };
    assert_eq!(save(cx).of(Step::Highlight).len(), 1);

    use_it(&screen, cx, "edit-area", "enter");
    use_it(&screen, cx, "layers-places", "enter");
    use_it(&screen, cx, "brush-on", "enter");
    use_it(&screen, cx, "canvas", "space");
    assert!(save(cx).is_empty());
}

#[gpui_kit::test]
fn steps_notes_and_questions(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open(cx, &knight, &knight.save());
    screen.settle(cx);
    use_it(&screen, cx, "write-note", "enter");
    screen.input(cx, "Thin layers");
    use_it(&screen, cx, "save-area-note", "enter");
    assert_eq!(
        saved(&knight).project.areas[0].note.as_deref(),
        Some("Thin layers")
    );

    use_it(&screen, cx, "edit-area", "enter");
    use_it(&screen, cx, "remove-area", "enter");
    screen.wait_for(cx, "cloak is removed.");
    screen.settle(cx);
    assert_eq!(saved(&knight).project.areas.len(), 3);
    screen.press(cx, UNDO);
    screen.settle(cx);
    assert_eq!(saved(&knight).project.areas.len(), 4);

    use_it(&screen, cx, "edit-project", "enter");
    use_it(&screen, cx, "later-cloak", "enter");
    assert_eq!(saved(&knight).project.areas[1].name(), "cloak");
    use_it(&screen, cx, "finish-project", "space");
    assert!(saved(&knight).project.finished);
    use_it(&screen, cx, "delete-project", "enter");
    use_it(&screen, cx, "delete-anyway", "enter");
    assert_eq!(place(&screen, cx), Place::Projects);
    assert!(knight.store.find("Knight").is_err());
}

#[gpui_kit::test]
fn a_changed_shelf_and_the_shopping_list(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    take_off(&knight, "72.001");
    take_off(&knight, "72.021");
    let screen = open(cx, &knight, &stored);
    screen.settle(cx);
    use_it(&screen, cx, "take-offers", "enter");
    assert_ne!(saved(&knight).project.areas, stored.project.areas);
    use_it(&screen, cx, "undo", "enter");
    // They are worked out anew.
    screen.wait_for(cx, "Keep as they are");
    use_it(&screen, cx, "keep-offers", "enter");
    screen.sees(cx, &["The recipes stay as they are."]);

    save_areas(
        &knight,
        "Orc",
        json!([{ "name": "ring", "paint": { "code": "72.056" } }]),
    );
    use_it(&screen, cx, "shopping-list", "enter");
    use_it(&screen, cx, "list-all", "space");
    use_it(&screen, cx, "copy-list", "enter");
    let text = cx.read_from_clipboard().unwrap().text().unwrap();
    assert!(text.contains("72.056"), "{text}");
}

#[gpui_kit::test]
fn a_sold_out_paint_and_types_that_are_not_used(cx: &mut TestAppContext) {
    let mut knight = knight();
    let (paint, stored) = sold_out(&mut knight);
    let screen = open(cx, &knight, &stored);
    screen.settle(cx);
    let recipe = |knight: &core::knight::Knight| {
        let stored = knight.store.find("Orc").unwrap();
        format!("{:?}", stored.project.areas[0].steps)
    };
    let before = recipe(&knight);
    let switch = format!("cannot-get-{}-{}", paint.vendor, paint.code);
    use_it(&screen, cx, "shopping-list", "enter");
    use_it(&screen, cx, &switch, "space");
    for way in ["way-mix", "way-same-series", "way-other-series"] {
        use_it(&screen, cx, way, "enter");
        assert_ne!(recipe(&knight), before, "{way}");
        assert_eq!(focus(&screen, cx).as_deref(), Some("Undo"));
        screen.press(cx, "enter");
        screen.settle(cx);
        assert_eq!(recipe(&knight), before);
        // The ways are shown again.
        screen.wait_until(cx, "the list as it was", |s, cx| s.shows(cx, &paint.code));
    }
    use_it(&screen, cx, &switch, "space");

    screen.press(cx, FIND);
    screen.settle(cx);
    use_it(&screen, cx, "kind-airbrush", "space");
    assert!(screen.is_current(cx, "kind-airbrush"));
    use_it(&screen, cx, "kind-airbrush", "space");
    screen.press(cx, FIND);
    screen.input(cx, "air");
    use_it(&screen, cx, "all-kinds", "enter");
}

#[gpui_kit::test]
fn any_colour_and_a_correction(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = shelf(cx, &data(&knight));
    let result = |cx: &TestAppContext| {
        screen.desk.read_with(cx, |desk, _| {
            let any = desk.state.any.as_ref()?;
            any.result()?.target.lab()
        })
    };
    use_it(&screen, cx, "mix-colour", "enter");
    reach(&screen, cx, "colour-code");
    screen.input(cx, "1c3557");
    use_it(&screen, cx, "show-recipes", "enter");
    let from_code = result(cx).expect("a code gives recipes");
    reach(&screen, cx, "colour-picture");
    screen.press(cx, "enter");
    let file = knight.file("front.png");
    cx.simulate_path_prompt_response(|_| Some(vec![file]));
    screen.refresh(cx);
    screen.settle(cx);
    reach(&screen, cx, "canvas");
    screen.press(cx, "home");
    screen.press(cx, "enter");
    screen.settle(cx);
    assert_ne!(result(cx), Some(from_code));
    use_it(&screen, cx, "recipe-0", "enter");
    assert_eq!(place(&screen, cx), Place::Mixing);
    screen.press(cx, "escape");
    screen.press(cx, "escape");

    use_it(&screen, cx, "paint-Vallejo-72.021", "enter");
    use_it(&screen, cx, "correct", "enter");
    reach(&screen, cx, "field-range");
    screen.replace(cx, "Game Color New");
    use_it(&screen, cx, "type-satin", "space");
    use_it(&screen, cx, "save-paint", "enter");
    let own = || paint(&store_in(&data(&knight)), "72.021").range;
    assert_eq!(own().as_deref(), Some("Game Color New"));
    use_it(&screen, cx, "undo", "enter");
    assert_eq!(own().as_deref(), Some("Game Color"));
}

/// From the choice of the files to the recipes. Every action has a control or a key.
#[gpui_kit::test]
fn a_model_is_turned_photographed_and_outlined(cx: &mut TestAppContext) {
    let knight = knight();
    let folder = shapes::folder_with(&shapes::box_with_belt());
    let screen = start(cx, &data(&knight));
    screen.settle(cx);
    use_it(&screen, cx, "new-project", "enter");
    screen.input(cx, "Vader");
    let read = |screen: &Screen, cx: &mut TestAppContext| {
        reach(screen, cx, "choose-folder");
        screen.press(cx, "enter");
        let path = folder.path().to_owned();
        cx.simulate_path_prompt_response(|_| Some(vec![path]));
        screen.refresh(cx);
        screen.settle(cx);
    };
    use_it(&screen, cx, "from-model", "enter");
    read(&screen, cx);
    use_it(&screen, cx, "other-files", "enter");
    read(&screen, cx);

    let view = |cx: &TestAppContext| {
        screen.desk.read_with(cx, |desk, _| {
            let model = desk.state.model.as_ref().unwrap();
            model.opened().unwrap().view.clone()
        })
    };
    for id in [
        "side-back",
        "side-left",
        "side-right",
        "side-top",
        "side-front",
        "turn-left",
        "turn-right",
        "turn-up",
        "turn-down",
        "larger",
        "larger",
        "smaller",
        "fit",
        "stand-upright",
        "is-front",
        "part-colours",
        "hide-part-body",
        "show-part-body",
        "only-part-belt-1",
        "show-part-body",
        "show-part-belt-2",
    ] {
        let before = view(cx);
        use_it(&screen, cx, id, "space");
        if !["side-front", "smaller", "is-front"].contains(&id) {
            assert_ne!(view(cx), before, "{id}");
        }
        focus(&screen, cx).unwrap_or_else(|| panic!("the focus is lost after {id}"));
    }
    // Five more times, and it stands as before.
    for _ in 0..5 {
        use_it(&screen, cx, "stand-upright", "space");
    }
    use_it(&screen, cx, "side-front", "space");

    for id in ["take-picture", "side-back", "take-picture", "undo-picture"] {
        use_it(&screen, cx, id, "enter");
        focus(&screen, cx).unwrap_or_else(|| panic!("the focus is lost after {id}"));
    }
    use_it(&screen, cx, "model-done", "enter");
    screen.wait_for(cx, "New area");
    screen.settle(cx);

    reach(&screen, cx, "canvas");
    screen.press(cx, "down");
    screen.press(cx, "space");
    screen.settle(cx);
    assert_eq!(drawn(&screen, cx).0, 1);
    reach(&screen, cx, "area-name");
    screen.input(cx, "belt");
    use_it(&screen, cx, "colour-from-paint", "enter");
    screen.input(cx, "72.021");
    screen.press(cx, "enter");
    screen.settle(cx);
    use_it(&screen, cx, "save-area", "enter");
    screen.wait_for(cx, "belt is added.");
}

#[gpui_kit::test]
fn what_the_mouse_can_drop_has_a_button_or_a_key(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = start(cx, &data(&knight));
    screen.settle(cx);
    let shown = std::rc::Rc::new(std::cell::Cell::new(0));
    let count = shown.clone();
    screen.desk.update(cx, |desk, _| {
        desk.system.show_file = std::rc::Rc::new(move |_, _| count.set(count.get() + 1));
    });
    reach(&screen, cx, "new-project");
    use_it(
        &screen,
        cx,
        &format!("project-{}", stored.folder()),
        "enter",
    );
    screen.settle(cx);
    reach(&screen, cx, "add-picture");
    use_it(&screen, cx, "edit-project", "enter");
    reach(&screen, cx, "add-picture");
    reach(&screen, cx, "from-model");
    use_it(&screen, cx, "show-in-folder", "space");
    assert_eq!(shown.get(), 1);
    screen.press(cx, FIND);
    use_it(&screen, cx, "refine", "enter");
    reach(&screen, cx, "choose-photo");
}

#[gpui_kit::test]
fn the_chosen_preview_and_the_one_with_the_focus_differ(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open(cx, &knight, &knight.save());
    screen.settle(cx);
    reach(&screen, cx, "picture-back");
    assert!(screen.is_current(cx, "picture-front"));
    assert!(!screen.is_current(cx, "picture-back"));
    screen.press(cx, "space");
    assert!(screen.is_current(cx, "picture-back"));
    for id in ["grey-picture", "grey-plan", "painted-picture"] {
        use_it(&screen, cx, id, "enter");
        assert!(screen.is_current(cx, id));
    }
}

#[gpui_kit::test]
fn a_paint_to_buy_and_an_own_way_are_taken(cx: &mut TestAppContext) {
    let mut knight = knight();
    own(&knight, &core::PAINTER);
    knight.paints = core::store_in(&data(&knight)).paints().unwrap();
    let areas = json!([{ "name": "ring", "steps": ["base"], "colours": { "base": "#130747" } }]);
    let screen = open(cx, &knight, &save_areas(&knight, "Orc", areas));
    screen.settle(cx);
    use_it(&screen, cx, "step-base", "enter");
    screen.settle(cx);
    for id in ["closer-1", "recipe-2", "closer-0", "recipe-0"] {
        let revision = knight.store.find("Orc").unwrap().revision;
        use_it(&screen, cx, id, "space");
        screen.settle(cx);
        assert_ne!(knight.store.find("Orc").unwrap().revision, revision, "{id}");
        focus(&screen, cx).unwrap_or_else(|| panic!("the focus is lost after {id}"));
    }
}

#[gpui_kit::test]
fn a_sheet_is_printed_and_measured(cx: &mut TestAppContext) {
    let knight = knight();
    own(&knight, &["72.021", "72.001", "74.601"]);
    let data = data(&knight);
    let screen = shelf(cx, &data);
    use_it(&screen, cx, "swatch-sheet", "enter");
    screen.settle(cx);
    use_it(&screen, cx, "box-Vallejo-72.021", "space");
    screen.settle(cx);
    use_it(&screen, cx, "save-sheet", "enter");
    screen.settle(cx);
    assert!(data.join("swatch-sheets").exists());
    screen.press(cx, "escape");

    let boxes = [("72.021", Some([40, 60, 150])), ("72.001", None)];
    let photo = photo_of_sheet(&boxes, &Shot::plain(1));
    let photo = photo_of::save(&photo, &data, "sheet.jpg");
    use_it(&screen, cx, "refine", "enter");
    reach(&screen, cx, "choose-photo");
    screen.press(cx, "enter");
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|_| Some(vec![photo]));
    screen.refresh(cx);
    screen.settle(cx);
    use_it(&screen, cx, "painted-0", "enter");
    screen.settle(cx);
    use_it(&screen, cx, "save-photo", "enter");
    screen.wait_for(cx, "2 colours are saved.");
}
