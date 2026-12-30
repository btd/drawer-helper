//! What the system shows of the app outside of its window: the menu bar of a Mac, and the projects
//! at its icon in the Dock or the taskbar.

use gpui_kit::{
    App, Context, KeyBinding, Menu, MenuItem, MouseDownEvent, OsAction, SystemMenuType, Window,
    component::input,
};

use crate::{
    Desk, Find, NAME, Quit, Undo,
    memory::Remember,
    state::{Goal, Place},
    words::Words,
    work::Ask,
};

/// How many projects are offered.
const MOST: usize = 8;

gpui_kit::actions!(
    desk,
    [
        NewProject,
        Paste,
        ShowProjects,
        ShowShelf,
        ShowShopping,
        CloseWindow,
        Minimise,
        Enlarge,
        FullScreen,
        HideApp,
        HideOthers,
    ]
);

#[derive(Clone, Debug, PartialEq, gpui_kit::Action)]
#[action(namespace = desk, no_json)]
pub struct OpenProject {
    pub folder: String,
}

#[derive(Clone, Debug, PartialEq, gpui_kit::Action)]
#[action(namespace = desk, no_json)]
pub struct ShowFolder {
    pub folder: String,
}

#[derive(Clone, Debug, PartialEq, gpui_kit::Action)]
#[action(namespace = desk, no_json)]
pub struct EditArea {
    pub area: String,
}

/// A project that the system offers to open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recent {
    pub folder: String,
    pub name: String,
}

pub(crate) fn bind_keys(cx: &mut App) {
    let [new, paste] = if cfg!(target_os = "macos") {
        ["cmd-n", "cmd-v"]
    } else {
        ["ctrl-n", "ctrl-v"]
    };
    cx.bind_keys([
        KeyBinding::new(new, NewProject, None),
        KeyBinding::new(paste, Paste, None),
    ]);
    if cfg!(target_os = "macos") {
        cx.bind_keys([
            KeyBinding::new("cmd-w", CloseWindow, None),
            KeyBinding::new("cmd-m", Minimise, None),
            KeyBinding::new("ctrl-cmd-f", FullScreen, None),
            KeyBinding::new("cmd-h", HideApp, None),
            KeyBinding::new("alt-cmd-h", HideOthers, None),
        ]);
    }
}

fn open_items(recent: &[Recent]) -> Vec<MenuItem> {
    let open = |project: &Recent| {
        let folder = project.folder.clone();
        MenuItem::action(project.name.clone(), OpenProject { folder })
    };
    recent.iter().map(open).collect()
}

fn menus(words: &Words, recent: &[Recent]) -> Vec<Menu> {
    let text = |key: &str| words.get(key);
    let app = [("app", NAME.into())];
    let open = Menu::new(text("open-recent"))
        .items(open_items(recent))
        .disabled(recent.is_empty());
    vec![
        Menu::new(NAME).items([
            MenuItem::os_submenu(text("services"), SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action(words.with("hide-app", app.clone()), HideApp),
            MenuItem::action(text("hide-others"), HideOthers),
            MenuItem::separator(),
            MenuItem::action(words.with("quit-app", app), Quit),
        ]),
        Menu::new(text("menu-file")).items([
            MenuItem::action(text("new-project"), NewProject),
            MenuItem::submenu(open),
            MenuItem::separator(),
            MenuItem::action(text("close-window"), CloseWindow),
        ]),
        Menu::new(text("menu-edit")).items([
            MenuItem::os_action(text("undo"), Undo, OsAction::Undo),
            MenuItem::separator(),
            MenuItem::os_action(text("cut"), input::Cut, OsAction::Cut),
            MenuItem::os_action(text("copy-text"), input::Copy, OsAction::Copy),
            MenuItem::os_action(text("paste"), Paste, OsAction::Paste),
            MenuItem::os_action(text("select-all"), input::SelectAll, OsAction::SelectAll),
            MenuItem::separator(),
            MenuItem::action(text("menu-find"), Find),
        ]),
        Menu::new(text("menu-view")).items([
            MenuItem::action(text("projects"), ShowProjects),
            MenuItem::action(text("shelf"), ShowShelf),
            MenuItem::action(text("shopping-list"), ShowShopping),
            MenuItem::separator(),
            MenuItem::action(text("full-screen"), FullScreen),
        ]),
        Menu::new(text("menu-window")).items([
            MenuItem::action(text("minimise"), Minimise),
            MenuItem::action(text("maximise"), Enlarge),
        ]),
    ]
}

impl Desk {
    /// The projects that the system offers, newest first.
    pub fn recent(&self) -> &[Recent] {
        self.recent.as_deref().unwrap_or_default()
    }

    /// Offers the projects that are in the list now.
    pub(crate) fn follow_recent(&mut self, cx: &mut Context<Self>) {
        let Some(Ok(list)) = self.state.list.as_ref().filter(|_| self.offers_recent) else {
            return;
        };
        let newest = list.projects.iter().take(MOST);
        let recent: Vec<_> = newest
            .map(|stored| Recent {
                folder: stored.folder(),
                name: stored.project.name.clone(),
            })
            .collect();
        if self.recent.as_ref() == Some(&recent) {
            return;
        }
        // The system only tells the place in the list, so the next start needs the same list.
        let folders: Vec<_> = recent.iter().map(|r| r.folder.clone()).collect();
        if folders != self.remembered {
            self.remembered.clone_from(&folders);
            self.work.ask(Ask::Remember(Remember::Recent(folders)));
        }
        cx.set_dock_menu(open_items(&recent));
        self.recent = Some(recent);
        self.show_menus(cx);
    }

    pub(crate) fn show_menus(&self, cx: &mut Context<Self>) {
        cx.set_menus(menus(&self.words, self.recent()));
    }

    pub(crate) fn open_recent(
        &mut self,
        folder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.go(Place::Projects, window, cx);
        if self.state.place == Place::Projects {
            self.open_project(folder, window, cx);
        }
    }

    /// Shows where the files of a project are.
    pub(crate) fn show_folder(&self, folder: &str, cx: &mut App) {
        let listed = self.state.list.iter().flatten().flat_map(|l| &l.projects);
        let open = self.stored();
        let mut all = open.as_deref().into_iter().chain(listed);
        if let Some(stored) = all.find(|stored| stored.folder() == folder) {
            let file = stored.file();
            // The system does not know the folder that the program was started in.
            let file = std::path::absolute(&file).unwrap_or(file);
            (self.system.show_file)(&file, cx);
        }
    }

    pub(crate) fn project_menu(
        &self,
        folder: String,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut App,
    ) {
        let text = |key: &str| self.words.get(key);
        let open = OpenProject {
            folder: folder.clone(),
        };
        let menu = Menu::new("").items([
            MenuItem::action(text("open"), open),
            MenuItem::action(text("show-in-folder"), ShowFolder { folder }),
        ]);
        (self.system.pop_up)(menu, event.position, window, cx);
    }

    pub(crate) fn area_menu(
        &self,
        area: String,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut App,
    ) {
        let edit = MenuItem::action(self.words.get("edit-area"), EditArea { area });
        (self.system.pop_up)(Menu::new("").items([edit]), event.position, window, cx);
    }

    pub(crate) fn close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.may_leave(Goal::Close, window, cx) {
            window.remove_window();
        }
    }
}
