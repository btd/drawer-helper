//! The app as a part of the system: its bar, menus and projects at the icon.

mod common;

use std::{cell::RefCell, fs, path::PathBuf, rc::Rc, thread, time::Duration};

use common::{
    core::{Card, cell, knight::Knight},
    *,
};
use gpui_kit::{
    Action, Bounds, Menu, MenuItem, MouseButton, OwnedMenu, OwnedMenuItem, Pixels, TestAppContext,
    point, px, size, test::TestWindowExt as _,
};
use paint_desktop::{
    Start,
    chrome::{BAR, Chrome, size_button},
    look::CONTROL,
    menus::{CloseWindow, FullScreen, NewProject, OpenProject, Paste, ShowShelf, ShowShopping},
    state::Place,
};
use serde_json::{Value, json};

const BUTTONS: [&str; 3] = ["window-minimise", "window-size", "window-close"];
const IN_BAR: [&str; 4] = ["back", "shopping-list", "edit-project", "shelf"];
const QUESTION: &str = "Your changes are not saved. Save them?";

fn place(screen: &Screen, cx: &TestAppContext) -> Place {
    cx.read(|cx| screen.desk.read(cx).state.place)
}

fn send(cx: &mut TestAppContext, screen: &Screen, action: impl Action) {
    screen.update(cx, |window, cx| {
        window.dispatch_action(Box::new(action), cx);
    });
    screen.refresh(cx);
    screen.settle(cx);
}

/// Controls with these names that are shown, with their places.
fn shown(cx: &mut TestAppContext, screen: &Screen, ids: &[&str]) -> Vec<(String, Bounds<Pixels>)> {
    let elements = screen.elements(cx).into_iter();
    let own = elements.filter_map(|e| {
        let id = e.path().last()?.to_string();
        ids.contains(&id.as_str()).then(|| (id, e.bounds()))
    });
    own.collect()
}

fn resize(cx: &mut TestAppContext, screen: &Screen, width: f32) {
    cx.simulate_window_resize(screen.window, size(px(width), px(900.0)));
    screen.refresh(cx);
}

/// The knight, open.
fn project(cx: &mut TestAppContext, knight: &Knight) -> Screen {
    let screen = open(cx, knight, &knight.save());
    screen.settle(cx);
    screen
}

/// A measurement that is not saved.
fn unsaved(cx: &mut TestAppContext) -> (Knight, Screen) {
    let knight = knight();
    let card = Card::new()
        .patch(cell(0, 0), [192; 3])
        .patch(cell(1, 1), [150, 40, 40]);
    let photo = card.save(&data(&knight), "card.png");
    let screen = shelf(cx, &data(&knight));
    screen.click(cx, "refine");
    screen.choose_photo(cx, &photo);
    screen.click(cx, "neutral-grey");
    screen.click_photo(cx, cell(0, 0));
    screen.measure(cx, cell(1, 1), "72.021");
    (knight, screen)
}

// The bar

#[gpui_kit::test]
fn the_bar_has_room_for_the_buttons_of_the_window(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = project(cx, &knight);
    let left = |cx: &mut TestAppContext, screen: &Screen| screen.find(cx, "back").bounds().left();
    let screen = screen.with_chrome(cx, Chrome::System);
    let usual = left(cx, &screen);
    let screen = screen.with_chrome(cx, Chrome::Mac);
    assert!(left(cx, &screen) >= px(84.0));
    screen.update(cx, |window, _| window.toggle_fullscreen());
    screen.refresh(cx);
    assert_eq!(left(cx, &screen), usual, "no buttons in full screen");
    screen.update(cx, |window, _| window.toggle_fullscreen());
    for (chrome, count) in [(Chrome::System, 0), (Chrome::Mac, 0), (Chrome::Windows, 3)] {
        screen.desk.update(cx, |desk, _| desk.chrome = chrome);
        screen.update(cx, |window, _| window.refresh());
        screen.refresh(cx);
        assert_eq!(shown(cx, &screen, &BUTTONS).len(), count, "{chrome:?}");
    }
    screen.sees(cx, &["Minimise", "Maximise", "Close"]);
    for (index, (_, bounds)) in shown(cx, &screen, &BUTTONS).into_iter().enumerate() {
        assert_eq!(bounds.size, size(px(46.0), px(BAR)));
        assert_eq!(bounds.top(), px(0.0));
        let right = px(1440.0 - 46.0 * (2 - index) as f32);
        assert_eq!(bounds.right(), right);
    }
    screen.click(cx, "back");
    screen.click(cx, "language-ru");
    screen.sees(cx, &["Свернуть", "Развернуть", "Закрыть"]);
}

#[test]
fn a_maximised_window_can_be_restored() {
    assert_eq!(size_button(false).0, "maximise");
    assert_eq!(size_button(true).0, "restore");
}

#[gpui_kit::test]
fn nothing_in_the_bar_is_covered(cx: &mut TestAppContext) {
    let knight = knight();
    let mut screen = project(cx, &knight);
    for chrome in [Chrome::Windows, Chrome::Mac] {
        screen = screen.with_chrome(cx, chrome);
        for width in (480..1500).step_by(60) {
            resize(cx, &screen, width as f32);
            let mut parts = shown(cx, &screen, &IN_BAR);
            assert_eq!(parts.len(), 4, "{chrome:?} {width}");
            parts.extend(shown(cx, &screen, &BUTTONS));
            if chrome == Chrome::Mac {
                let lights = Bounds::new(point(px(0.0), px(0.0)), size(px(84.0), px(BAR)));
                parts.push(("lights".into(), lights));
            }
            for (index, (name, bounds)) in parts.iter().enumerate() {
                assert!(
                    bounds.right() <= px(width as f32),
                    "{chrome:?} {width} {name}"
                );
                for (other, place) in &parts[..index] {
                    let is_free = !bounds.intersects(place);
                    assert!(is_free, "{chrome:?} {width}: {name} and {other}");
                }
                let is_wide = width > 900;
                let is_one = bounds.bottom() <= px(BAR);
                assert!(is_one || !is_wide, "{width}: {name} is in a second row");
            }
        }
        resize(cx, &screen, 1440.0);
    }
}

#[gpui_kit::test]
fn only_free_places_of_the_bar_move_the_window(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = project(cx, &knight).with_chrome(cx, Chrome::Mac);
    let moved = Rc::new(RefCell::new(0));
    let count = moved.clone();
    screen.desk.update(cx, |desk, _| {
        desk.system.move_window = Rc::new(move |_| *count.borrow_mut() += 1);
    });
    for id in ["shopping-list", "edit-project"] {
        let from = screen.find(cx, id).bounds().center();
        let to = from + point(px(0.0), px(300.0));
        screen.update(cx, |window, cx| window.drag(from, to, cx));
        screen.refresh(cx);
        assert_eq!(*moved.borrow(), 0, "{id}");
        assert_eq!(place(&screen, cx), Place::Project);
    }
    let from = point(px(700.0), px(BAR / 2.0));
    let to = from + point(px(30.0), px(4.0));
    screen.update(cx, |window, cx| window.drag(from, to, cx));
    assert_eq!(*moved.borrow(), 1);
    // Outside of the bar.
    let from = point(px(700.0), px(500.0));
    screen.update(cx, |window, cx| window.drag(from, to, cx));
    assert_eq!(*moved.borrow(), 1);
}

#[gpui_kit::test]
fn every_way_to_leave_asks_about_measurements(cx: &mut TestAppContext) {
    let (_knight, screen) = unsaved(cx);
    let ask = |cx: &mut TestAppContext, screen: &Screen| {
        screen.refresh(cx);
        screen.sees(cx, &[QUESTION]);
        assert_eq!(place(screen, cx), Place::Refine);
        screen.click(cx, "stay");
        screen.sees_not(cx, &[QUESTION]);
    };
    assert!(!screen.close(cx));
    ask(cx, &screen);
    let folder = "any".to_owned();
    let ways: [Box<dyn Action>; 5] = [
        Box::new(CloseWindow),
        Box::new(NewProject),
        Box::new(ShowShelf),
        Box::new(ShowShopping),
        Box::new(OpenProject { folder }),
    ];
    for way in ways {
        let name = way.name();
        println!("{name}");
        screen.update(cx, |window, cx| window.dispatch_action(way, cx));
        ask(cx, &screen);
    }
    // The list is reached after the question, and does not lead back to the closed photo.
    screen.update(cx, |window, cx| {
        window.dispatch_action(Box::new(ShowShopping), cx)
    });
    screen.refresh(cx);
    screen.click(cx, "discard");
    screen.settle(cx);
    send(cx, &screen, ShowShopping);
    assert_eq!(place(&screen, cx), Place::Shopping);
    screen.click(cx, "back");
    assert_eq!(place(&screen, cx), Place::Projects);
}

// The menu bar

fn names(menu: &OwnedMenu) -> Vec<String> {
    let items = menu.items.iter().filter_map(|item| match item {
        OwnedMenuItem::Separator => None,
        OwnedMenuItem::Submenu(menu) => Some(menu.name.to_string()),
        OwnedMenuItem::SystemMenu(menu) => Some(menu.name.to_string()),
        OwnedMenuItem::Action { name, .. } => Some(name.clone()),
    });
    items.collect()
}

fn menus(cx: &mut TestAppContext) -> Vec<(String, Vec<String>)> {
    let menus = cx.update(|cx| cx.get_menus()).unwrap();
    let named = menus.iter().map(|m| (m.name.to_string(), names(m)));
    named.collect()
}

fn in_menu(cx: &mut TestAppContext) -> Vec<String> {
    let menus = cx.update(|cx| cx.get_menus()).unwrap();
    let recent = menus[1].items.iter().find_map(|item| match item {
        OwnedMenuItem::Submenu(menu) => Some(names(menu)),
        _ => None,
    });
    recent.unwrap()
}

#[gpui_kit::test]
fn the_menu_bar_has_the_entries_of_the_contract(cx: &mut TestAppContext) {
    let knight = knight();
    knight.save();
    let screen = start(cx, &data(&knight));
    screen.settle(cx);
    let expected = json!([
        [
            "Paint Helper",
            [
                "Services",
                "Hide Paint Helper",
                "Hide others",
                "Quit Paint Helper"
            ]
        ],
        [
            "File",
            ["New project", "Open recent project", "Close window"]
        ],
        [
            "Edit",
            ["Undo", "Cut", "Copy", "Paste", "Select all", "Find a paint"]
        ],
        [
            "View",
            ["Projects", "Shelf", "Shopping list", "Full screen"]
        ],
        ["Window", ["Minimise", "Maximise"]],
    ]);
    assert_eq!(json!(menus(cx)), expected);
    assert_eq!(in_menu(cx), ["Knight"]);
    screen.click(cx, "language-ru");
    let titles: Vec<_> = menus(cx).into_iter().map(|(name, _)| name).collect();
    assert_eq!(titles, ["Paint Helper", "Файл", "Правка", "Вид", "Окно"]);
    assert_eq!(in_menu(cx), ["Knight"], "names stay");
}

#[gpui_kit::test]
fn entries_do_what_they_say(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = project(cx, &knight);
    send(cx, &screen, ShowShopping);
    assert_eq!(place(&screen, cx), Place::Shopping);
    send(cx, &screen, ShowShelf);
    assert_eq!(place(&screen, cx), Place::Shelf);
    send(cx, &screen, FullScreen);
    assert!(screen.update(cx, |window, _| window.is_fullscreen()));
    screen.press(
        cx,
        if cfg!(target_os = "macos") {
            "cmd-n"
        } else {
            "ctrl-n"
        },
    );
    assert_eq!(place(&screen, cx), Place::Create);
    screen.update(cx, |window, cx| {
        window.dispatch_action(Box::new(CloseWindow), cx)
    });
    cx.run_until_parked();
    assert!(cx.windows().is_empty());
}

#[gpui_kit::test]
fn undo_and_paste_go_to_the_text_field(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = start(cx, &data(&knight));
    screen.settle(cx);
    send(cx, &screen, NewProject);
    let name = |screen: &Screen, cx: &mut TestAppContext| {
        let field = screen.find(cx, "project-name");
        field.value().unwrap_or_default().to_owned()
    };
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("Dragon".into()));
    send(cx, &screen, Paste);
    assert_eq!(name(&screen, cx), "Dragon");
    send(cx, &screen, paint_desktop::Undo);
    assert_eq!(name(&screen, cx), "");
}

// Projects at the icon

fn offered(screen: &Screen, cx: &TestAppContext) -> Vec<String> {
    cx.read(|cx| {
        let recent = screen.desk.read(cx).recent().iter();
        recent.map(|r| r.name.clone()).collect()
    })
}

fn desktop(knight: &Knight) -> Value {
    let text = fs::read_to_string(data(knight).join("desktop.json")).unwrap_or("{}".into());
    serde_json::from_str(&text).unwrap()
}

fn remembered(cx: &mut TestAppContext, screen: &Screen, knight: &Knight, folders: &[String]) {
    screen.wait_until(cx, "the projects in the file", |_, _| {
        desktop(knight)["recent"] == json!(folders)
    });
}

#[gpui_kit::test]
fn the_newest_projects_are_offered(cx: &mut TestAppContext) {
    let knight = knight();
    let mut stored: Vec<_> = (0..10)
        .map(|n| knight.save_simple(&format!("Orc {n}")))
        .collect();
    let done = stored.pop().unwrap();
    change(&knight, &done, |p| p.finished = true);
    let screen = start(cx, &data(&knight));
    screen.settle(cx);
    let list = knight.store.list().unwrap().projects;
    let expected: Vec<_> = list
        .iter()
        .take(8)
        .map(|s| s.project.name.clone())
        .collect();
    assert_eq!(offered(&screen, cx), expected);
    assert!(!expected.contains(&"Orc 9".to_owned()), "it is finished");
    assert_eq!(in_menu(cx), expected);
    let folders: Vec<_> = list.iter().take(8).map(|s| s.folder()).collect();
    remembered(cx, &screen, &knight, &folders);

    // The agent changes the one that is not offered.
    let last = &list[8];
    // Projects keep the second of their last change.
    thread::sleep(Duration::from_millis(1100));
    change(&knight, last, |p| p.note = Some("Bigger".into()));
    screen.wait_until(cx, "the new order", |screen, cx| {
        offered(screen, cx)[0] == last.project.name
    });
    let mut folders = folders;
    folders.insert(0, last.folder());
    folders.pop();
    remembered(cx, &screen, &knight, &folders);
}

#[gpui_kit::test]
fn a_chosen_project_opens(cx: &mut TestAppContext) {
    let knight = knight();
    let dragon = knight.save_simple("Dragon");
    let screen = project(cx, &knight);
    screen.click(cx, "shelf");
    let folder = dragon.folder();
    send(cx, &screen, OpenProject { folder });
    assert_eq!(place(&screen, cx), Place::Project);
    screen.sees(cx, &["Dragon"]);
    // It is deleted, but the system still offers it.
    let folder = dragon.folder();
    fs::remove_dir_all(knight.projects().join(&folder)).unwrap();
    send(cx, &screen, ShowShelf);
    send(cx, &screen, OpenProject { folder });
    screen.wait_until(cx, "the message", |s, cx| {
        s.mentions(cx, "no longer exists")
    });
}

#[gpui_kit::test]
fn the_place_at_the_icon_is_that_of_the_last_start(cx: &mut TestAppContext) {
    let knight = knight();
    knight.save_simple("Dragon");
    let new = knight.save();
    change(&knight, &new, |p| p.note = Some("Small".into()));
    let list = knight.store.list().unwrap().projects;
    let folders: Vec<_> = list.iter().map(|s| s.folder()).collect();
    let [new, old] = [&list[0], &list[1]].map(Clone::clone);
    let screen = start(cx, &data(&knight));
    screen.settle(cx);
    remembered(cx, &screen, &knight, &folders);
    screen.update(cx, |window, _| window.remove_window());
    // The agent changes the order while the app is closed.
    change(&knight, &old, |p| p.note = Some("Bigger".into()));
    let chosen = |index| {
        let start = Start::read(&data(&knight)).with_recent(index);
        start.memory.project
    };
    assert_eq!(chosen(1), Some(old.folder()));
    assert_eq!(chosen(0), Some(new.folder()));
    let last = desktop(&knight)["project"].as_str().map(str::to_owned);
    assert_eq!(chosen(7), last, "as without a place");
}

#[gpui_kit::test]
fn another_folder_leaves_the_icon_alone(cx: &mut TestAppContext) {
    let knight = knight();
    knight.save();
    let screen = start_with(cx, &data(&knight), |start| start.offers_recent = false);
    screen.settle(cx);
    screen.click(cx, "language-ru");
    screen.wait_until(cx, "the language in the file", |_, _| {
        desktop(&knight)["language"] == "ru"
    });
    assert_eq!(desktop(&knight)["recent"], Value::Null);
    assert!(offered(&screen, cx).is_empty());
}

// Right-click, and the files of a project

type Popped = Rc<RefCell<Vec<(String, Box<dyn Action>)>>>;

fn catch_menus(cx: &mut TestAppContext, screen: &Screen) -> Popped {
    let popped = Popped::default();
    let own = popped.clone();
    screen.desk.update(cx, |desk, _| {
        desk.system.pop_up = Rc::new(move |menu: Menu, _, _, _| {
            let items = menu.items.into_iter().filter_map(|item| match item {
                MenuItem::Action { name, action, .. } => Some((name.to_string(), action)),
                _ => None,
            });
            *own.borrow_mut() = items.collect();
        });
    });
    popped
}

fn catch_files(cx: &mut TestAppContext, screen: &Screen) -> Rc<RefCell<Vec<PathBuf>>> {
    let shown = Rc::new(RefCell::new(Vec::new()));
    let own = shown.clone();
    screen.desk.update(cx, |desk, _| {
        desk.system.show_file = Rc::new(move |file, _| own.borrow_mut().push(file.to_owned()));
    });
    shown
}

fn right_click(cx: &mut TestAppContext, screen: &Screen, id: &str) {
    let at = screen.find(cx, id).bounds().center();
    screen.update(cx, |window, cx| {
        for event in common::press_of(MouseButton::Right, at) {
            window.dispatch_event(event, cx);
        }
    });
    screen.refresh(cx);
}

fn entries(popped: &Popped) -> Vec<String> {
    popped
        .borrow()
        .iter()
        .map(|(name, _)| name.clone())
        .collect()
}

fn choose(cx: &mut TestAppContext, screen: &Screen, popped: &Popped, index: usize) {
    let action = popped.borrow()[index].1.boxed_clone();
    screen.update(cx, |window, cx| window.dispatch_action(action, cx));
    screen.refresh(cx);
    screen.settle(cx);
}

#[gpui_kit::test]
fn a_project_has_its_actions_under_the_right_button(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = start(cx, &data(&knight));
    screen.settle(cx);
    let (popped, files) = (catch_menus(cx, &screen), catch_files(cx, &screen));
    let id = format!("project-{}", stored.folder());
    right_click(cx, &screen, &id);
    assert_eq!(place(&screen, cx), Place::Projects, "it does not open yet");
    assert_eq!(entries(&popped), ["Open", "Show in folder"]);
    choose(cx, &screen, &popped, 1);
    let file = knight.projects().join(stored.folder()).join("project.json");
    assert_eq!(*files.borrow(), [file]);
    choose(cx, &screen, &popped, 0);
    assert_eq!(place(&screen, cx), Place::Project);
    screen.click(cx, "back");
    screen.click(cx, "language-ru");
    right_click(cx, &screen, &id);
    assert_eq!(entries(&popped), ["Открыть", "Показать в папке"]);
}

#[gpui_kit::test]
fn an_area_has_its_action_under_the_right_button(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = project(cx, &knight);
    let popped = catch_menus(cx, &screen);
    right_click(cx, &screen, "area-1");
    assert_eq!(entries(&popped), ["Change colour or shape"]);
    choose(cx, &screen, &popped, 0);
    assert_eq!(place(&screen, cx), Place::Outline);
    assert_eq!(screen.find(cx, "area-name").value(), Some("armour"));
}

#[gpui_kit::test]
fn the_files_of_a_project_are_shown(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = project(cx, &knight);
    let files = catch_files(cx, &screen);
    let before = knight.store.find("Knight").unwrap();
    screen.click(cx, "edit-project");
    screen.reach_and_press(cx, "show-in-folder");
    let file = knight.projects().join(before.folder()).join("project.json");
    assert_eq!(*files.borrow(), [file]);
    assert_eq!(place(&screen, cx), Place::Settings);
    let after = knight.store.find("Knight").unwrap();
    assert_eq!(after.revision, before.revision, "nothing is saved");
    let button = screen.find(cx, "show-in-folder").bounds();
    assert!(button.size.height >= px(CONTROL));
}
