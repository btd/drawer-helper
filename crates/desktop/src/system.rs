//! What the system does for the app. Tests put their own functions here, because no window of the
//! system opens in them.

use std::{path::Path, rc::Rc};

use gpui_kit::{App, Menu, Pixels, Point, Window, component::native_menu::NativeMenu};

type ShowFile = dyn Fn(&Path, &mut App);
type PopUp = dyn Fn(Menu, Point<Pixels>, &mut Window, &mut App);
type MoveWindow = dyn Fn(&Window);

#[derive(Clone)]
pub struct System {
    /// Selects the file in the window for files.
    pub show_file: Rc<ShowFile>,
    /// Opens the file in the program that the user has for it.
    pub open_file: Rc<ShowFile>,
    pub pop_up: Rc<PopUp>,
    /// The window follows the mouse until its button is let go.
    pub move_window: Rc<MoveWindow>,
}

impl Default for System {
    fn default() -> Self {
        Self {
            show_file: Rc::new(|file, cx| cx.reveal_path(file)),
            open_file: Rc::new(|file, cx| cx.open_with_system(file)),
            pop_up: Rc::new(|menu, at, window, cx| NativeMenu::from(menu).show(at, window, cx)),
            move_window: Rc::new(|window| window.start_window_move()),
        }
    }
}
