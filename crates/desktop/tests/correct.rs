//! Correcting a saved plan, and marking what is done.

mod common;

use common::{
    core::knight::{Knight, area, on, step},
    *,
};
use gpui_kit::{TestAppContext, test::TestWindowExt as _};
use paint_core::{
    plan::{Step, Surface},
    project::Project,
    projects::Stored,
};
use paint_desktop::state::Place;
use serde_json::json;

const ARMOUR: usize = 1;
const UNDO: &str = if cfg!(target_os = "macos") {
    "cmd-z"
} else {
    "ctrl-z"
};

fn place(screen: &Screen, cx: &TestAppContext) -> Place {
    cx.read(|cx| screen.desk.read(cx).state.place)
}

/// The only project, as it is saved.
fn saved(knight: &Knight) -> Stored {
    let mut list = knight.store.list().unwrap();
    assert_eq!(list.projects.len(), 1);
    list.projects.remove(0)
}

fn names(project: &Project) -> Vec<&str> {
    project.areas.iter().map(|a| a.name()).collect()
}

/// Which steps are done.
fn done(knight: &Knight, name: &str) -> Vec<Step> {
    let project = saved(knight).project;
    let steps = area(&project, name).steps.iter().filter(|s| s.done);
    steps.map(|s| s.step).collect()
}

fn edit(cx: &mut TestAppContext, screen: &Screen, area: usize) {
    screen.click(cx, &format!("area-{area}"));
    screen.click(cx, "edit-area");
    screen.settle(cx);
    assert_eq!(place(screen, cx), Place::Outline);
}

/// Saves what is outlined, and waits for its recipes.
fn save(cx: &mut TestAppContext, screen: &Screen, told: &str) {
    screen.reach_and_press(cx, "save-area");
    screen.wait_for(cx, told);
    screen.settle(cx);
    assert_eq!(place(screen, cx), Place::Project);
}

#[gpui_kit::test]
fn an_area_is_changed_and_the_others_stay(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let before = mark(&knight, &stored, "cloak").project;
    let screen = open(cx, &knight, &saved(&knight));

    edit(cx, &screen, ARMOUR);
    screen.sees(cx, &["armour", "Surface", "Colours"]);
    screen.brush(cx, [0.5, 0.1], [0.5, 0.3]);
    screen.click(cx, "area-name");
    screen.replace(cx, "plate");
    screen.reach_and_press(cx, "textured");
    assert!(screen.is_current(cx, "textured"));
    screen.reach_and_press(cx, "colours-one");
    save(
        cx,
        &screen,
        "armour is called plate now. plate is changed. Done steps and other areas keep their recipes.",
    );
    let after = saved(&knight).project;
    assert_eq!(names(&after), ["cloak", "plate", "belt", "pack"]);
    let plate = area(&after, "plate");
    assert_eq!(plate.input.surface, Some(Surface::Textured));
    assert_eq!(plate.input.steps, Some(vec![Step::Base]));
    assert_eq!(plate.steps.len(), 1);
    assert_ne!(plate.input.outlines, area(&before, "armour").input.outlines);
    for name in ["cloak", "belt", "pack"] {
        assert_eq!(area(&after, name).steps, area(&before, name).steps);
    }

    // Pressed again, the surface is open again.
    edit(cx, &screen, ARMOUR);
    screen.reach_and_press(cx, "textured");
    assert!(!screen.is_current(cx, "textured"));
    screen.reach_and_press(cx, "colours-three");
    save(
        cx,
        &screen,
        "plate is changed. Done steps and other areas keep their recipes.",
    );
    let after = saved(&knight).project;
    assert_eq!(area(&after, "plate").input.surface, None);
    assert_eq!(area(&after, "plate").steps.len(), 3);
}

#[gpui_kit::test]
fn done_steps_keep_their_recipes(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    screen.click(cx, "done-shadow");
    screen.settle(cx);
    let before = saved(&knight).project;
    edit(cx, &screen, 0);
    screen.reach_and_press(cx, "colour-from-paint");
    screen.input(cx, "72.021");
    screen.press(cx, "enter");
    save(
        cx,
        &screen,
        "cloak is changed. Done steps and other areas keep their recipes.",
    );
    let after = saved(&knight).project;
    let of = |project: &Project, own| step(project, "cloak", own).recipe.clone();
    assert_eq!(of(&after, Step::Shadow), of(&before, Step::Shadow));
    assert_ne!(of(&after, Step::Base), of(&before, Step::Base));
    assert_eq!(done(&knight, "cloak"), [Step::Shadow]);
}

#[gpui_kit::test]
fn steps_and_areas_are_marked(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    assert!(!screen.is_current(cx, "done-base"));
    screen.click(cx, "done-base");
    screen.settle(cx);
    assert!(screen.is_current(cx, "done-base"));
    assert_eq!(done(&knight, "cloak"), [Step::Base]);
    screen.sees(cx, &["✓ Done", "Undo"]);
    screen.click(cx, "undo");
    screen.settle(cx);
    assert!(done(&knight, "cloak").is_empty());

    screen.reach_and_press(cx, "done-all");
    screen.settle(cx);
    assert_eq!(done(&knight, "cloak"), Step::ALL);
    assert!(screen.is_current(cx, "done-all"));
    screen.click(cx, "done-highlight");
    screen.settle(cx);
    assert_eq!(done(&knight, "cloak"), [Step::Shadow, Step::Base]);
    assert!(!screen.is_current(cx, "done-all"));
    screen.press(cx, UNDO);
    screen.settle(cx);
    assert_eq!(done(&knight, "cloak"), Step::ALL);
    screen.reach_and_press(cx, "done-all");
    screen.settle(cx);
    assert!(done(&knight, "cloak").is_empty());
}

#[gpui_kit::test]
fn two_presses_at_once_change_a_step_once(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    screen.update(cx, |window, cx| {
        window.click("done-base", cx);
        window.click("done-base", cx);
        window.click("done-shadow", cx);
    });
    screen.settle(cx);
    assert_eq!(done(&knight, "cloak"), [Step::Shadow, Step::Base]);
    let told = |s: &Screen, cx: &mut TestAppContext| s.mentions(cx, "changed elsewhere");
    assert!(!told(&screen, cx), "{:?}", screen.labels(cx));
}

#[gpui_kit::test]
fn an_area_is_removed_and_comes_back(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    edit(cx, &screen, ARMOUR);
    screen.reach_and_press(cx, "remove-area");
    screen.wait_for(cx, "armour is removed.");
    screen.settle(cx);
    assert_eq!(place(&screen, cx), Place::Project);
    assert_eq!(names(&saved(&knight).project), ["cloak", "belt", "pack"]);
    assert!(
        !screen.mentions(cx, "no longer in this project"),
        "the user knows it"
    );
    screen.click(cx, "undo");
    screen.settle(cx);
    assert_eq!(saved(&knight).project.areas, stored.project.areas);
}

#[gpui_kit::test]
fn done_steps_are_not_lost_without_a_question(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    mark(&knight, &stored, "armour");
    let screen = open(cx, &knight, &saved(&knight));
    let question =
        "Done in armour: Shadow, Base and Highlight. If you remove the area, this is lost too.";
    edit(cx, &screen, ARMOUR);
    screen.reach_and_press(cx, "remove-area");
    screen.sees(cx, &[question]);
    // Enter keeps it, because that is what has the focus.
    screen.press(cx, "enter");
    screen.sees_not(cx, &[question]);
    screen.reach_and_press(cx, "remove-area");
    screen.press(cx, "escape");
    screen.sees_not(cx, &[question]);
    assert_eq!(place(&screen, cx), Place::Outline);
    assert_eq!(names(&saved(&knight).project).len(), 4);
    screen.reach_and_press(cx, "remove-area");
    screen.click(cx, "remove-anyway");
    screen.wait_for(cx, "armour is removed.");
    screen.settle(cx);
    assert_eq!(names(&saved(&knight).project), ["cloak", "belt", "pack"]);
    screen.click(cx, "undo");
    screen.settle(cx);
    assert_eq!(done(&knight, "armour"), Step::ALL);
}

#[gpui_kit::test]
fn the_last_area_is_removed_and_comes_back(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save_simple("Knight");
    let screen = open(cx, &knight, &stored);
    edit(cx, &screen, 0);
    screen.reach_and_press(cx, "remove-area");
    screen.wait_for(cx, "cloak is removed.");
    screen.settle(cx);
    screen.sees(cx, &["New area"]);
    assert!(saved(&knight).project.areas.is_empty());
    screen.click(cx, "undo");
    screen.settle(cx);
    assert_eq!(names(&saved(&knight).project), ["cloak"]);
    assert_eq!(place(&screen, cx), Place::Project);
}

#[gpui_kit::test]
fn an_area_gets_a_note(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    let note = |name: &str| area(&saved(&knight).project, name).note.clone();
    screen.reach_and_press(cx, "write-note");
    screen.input(cx, "Thin layers");
    // Tab leaves the note instead of changing it.
    screen.press(cx, "tab");
    screen.press(cx, "enter");
    screen.wait_for(cx, "Note: Thin layers");
    screen.settle(cx);
    assert_eq!(note("cloak").as_deref(), Some("Thin layers"));

    screen.click(cx, "write-note");
    screen.replace(cx, "Something else");
    screen.press(cx, "escape");
    screen.sees(cx, &["Note: Thin layers"]);
    assert_eq!(place(&screen, cx), Place::Project);

    // The note of another area saves this one first.
    screen.click(cx, "write-note");
    screen.replace(cx, "Drybrush");
    screen.click(cx, "area-1");
    screen.reach_and_press(cx, "write-note");
    screen.settle(cx);
    assert_eq!(note("cloak").as_deref(), Some("Drybrush"));
    screen.input(cx, "Shiny");
    screen.click(cx, "save-area-note");
    screen.settle(cx);
    assert_eq!(note("armour").as_deref(), Some("Shiny"));

    screen.click(cx, "write-note");
    screen.replace(cx, " ");
    screen.click(cx, "save-area-note");
    screen.wait_for(cx, "The note is removed.");
    screen.settle(cx);
    assert_eq!(note("armour"), None);
}

#[gpui_kit::test]
fn the_name_and_the_note_of_a_project_are_changed(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    screen.click(cx, "edit-project");
    assert_eq!(place(&screen, cx), Place::Settings);
    screen.click(cx, "new-name");
    screen.replace(cx, " ");
    screen.press(cx, "enter");
    screen.sees(cx, &["Give it a name."]);
    screen.replace(cx, "Paladin");
    screen.sees_not(cx, &["Give it a name."]);
    screen.click(cx, "save-name");
    screen.wait_for(cx, "The project is called Paladin now.");
    screen.settle(cx);
    assert_eq!(saved(&knight).project.name, "Paladin");

    // The name has the focus, and the note comes next.
    screen.press(cx, "tab");
    screen.input(cx, "For the club");
    screen.reach_and_press(cx, "save-note");
    screen.settle(cx);
    assert_eq!(saved(&knight).project.note.as_deref(), Some("For the club"));
    screen.press(cx, "escape");
    assert_eq!(place(&screen, cx), Place::Project);
    screen.sees(cx, &["Paladin", "About the project: For the club"]);
}

#[gpui_kit::test]
fn areas_get_another_order(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    screen.click(cx, "edit-project");
    screen.reach_and_press(cx, "earlier-belt");
    screen.settle(cx);
    assert_eq!(
        names(&saved(&knight).project),
        ["cloak", "belt", "armour", "pack"]
    );
    // It still has the focus. In the first place, only "Later" is left.
    screen.press(cx, "enter");
    screen.settle(cx);
    assert_eq!(
        names(&saved(&knight).project),
        ["belt", "cloak", "armour", "pack"]
    );
    screen.press(cx, "enter");
    screen.settle(cx);
    assert_eq!(
        names(&saved(&knight).project),
        ["cloak", "belt", "armour", "pack"]
    );
    screen.sees(cx, &["The areas have another order."]);
    screen.reach_and_press(cx, "undo");
    screen.settle(cx);
    assert_eq!(
        names(&saved(&knight).project),
        ["belt", "cloak", "armour", "pack"]
    );
}

/// Changes an area as the agent would, without new recipes.
fn agent_changes(knight: &Knight, name: &str, surface: Surface, note: Option<&str>) {
    change(knight, &saved(knight), |project| {
        let mut areas = project.areas.iter_mut();
        let area = areas.find(|a| a.name() == name).unwrap();
        area.input.surface = Some(surface);
        area.note = note.map(Into::into);
    });
}

#[gpui_kit::test]
fn both_sides_change_the_same_area(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    edit(cx, &screen, ARMOUR);
    screen.click(cx, "area-name");
    screen.replace(cx, "plate");
    agent_changes(&knight, "armour", Surface::Flat, None);
    screen.reach_and_press(cx, "save-area");
    screen.settle(cx);
    assert!(screen.mentions(cx, "was changed elsewhere, so nothing was saved"));
    assert_eq!(names(&saved(&knight).project)[ARMOUR], "armour");
    let typed = cx.read(|cx| {
        let state = &screen.desk.read(cx).state;
        state.outlining().unwrap().name.clone()
    });
    assert_eq!(typed, "plate", "what was entered stays");
    save(cx, &screen, "plate");
    assert_eq!(names(&saved(&knight).project)[ARMOUR], "plate");
}

#[gpui_kit::test]
fn both_sides_change_the_same_note(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    screen.reach_and_press(cx, "write-note");
    screen.input(cx, "Mine");
    agent_changes(&knight, "cloak", Surface::Flat, Some("Theirs"));
    screen.click(cx, "save-area-note");
    screen.settle(cx);
    assert!(screen.mentions(cx, "was changed elsewhere, so nothing was saved"));
    let note = || area(&saved(&knight).project, "cloak").note.clone();
    assert_eq!(note().as_deref(), Some("Theirs"));
    screen.reach_and_press(cx, "save-area-note");
    screen.wait_for(cx, "Note: Mine");
    assert_eq!(note().as_deref(), Some("Mine"));
}

#[gpui_kit::test]
fn a_change_of_another_area_is_no_conflict(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    edit(cx, &screen, ARMOUR);
    screen.click(cx, "area-name");
    screen.replace(cx, "plate");
    agent_changes(&knight, "cloak", Surface::Flat, None);
    save(cx, &screen, "armour is called plate now.");
    let project = saved(&knight).project;
    assert_eq!(names(&project)[ARMOUR], "plate");
    assert_eq!(area(&project, "cloak").input.surface, Some(Surface::Flat));
}

#[gpui_kit::test]
fn an_area_that_the_agent_removed_can_be_saved_anew(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    edit(cx, &screen, ARMOUR);
    screen.reach_and_press(cx, "flat");
    change(&knight, &saved(&knight), |project| {
        project.areas.retain(|a| a.name() != "armour");
    });
    screen.reach_and_press(cx, "save-area");
    screen.settle(cx);
    assert_eq!(place(&screen, cx), Place::Outline);
    save(cx, &screen, "armour is added.");
    let project = saved(&knight).project;
    assert_eq!(names(&project), ["cloak", "belt", "pack", "armour"]);
    assert_eq!(area(&project, "armour").input.surface, Some(Surface::Flat));
}

#[gpui_kit::test]
fn a_text_is_saved_when_another_project_is_opened(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let request = knight.request(
        knight.front_and_back(),
        json!([on("front", "sash", common::core::knight::BELT)]),
    );
    let squire = knight.save_as("Squire", &request).unwrap();
    let screen = open(cx, &knight, &stored);
    screen.reach_and_press(cx, "write-note");
    screen.input(cx, "Thin layers");
    let folder = squire.folder().to_owned();
    screen.update(cx, |window, cx| {
        let desk = screen.desk.clone();
        desk.update(cx, |desk, cx| desk.open_project(&folder, window, cx));
    });
    screen.settle(cx);
    let list = knight.store.list().unwrap();
    let mut projects = list.projects.iter().map(|p| &p.project);
    let own = projects.find(|p| p.name == "Knight").unwrap();
    assert_eq!(area(own, "cloak").note.as_deref(), Some("Thin layers"));
}
