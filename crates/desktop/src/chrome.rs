//! The top bar is also the title bar: it moves the window and has room for its buttons.

use gpui_kit::{
    Context, Div, InteractiveElement, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Role,
    Size, TestSupportExt as _, TitlebarOptions, Window, WindowControlArea, div, point, prelude::*,
    px, rgb, size,
};

use crate::{
    Desk, NAME,
    icons::IconName,
    look::{
        elements::icon,
        foundation::{AROUND, HOVER, RING, SELECTED, TEXT},
    },
};

/// Height of the bar, as long as it has one row.
pub const BAR: Pixels = px(52.0);
/// Size of the window when it is opened for the first time.
pub(crate) const FIRST_SIZE: Size<Pixels> = size(px(1400.0), px(900.0));
/// Room for the three round buttons of a Mac.
const LIGHTS: Pixels = px(84.0);

/// Who draws the buttons of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chrome {
    /// The system, over the left end of the bar.
    Mac,
    /// This app, at the right end of the bar.
    Windows,
    /// The system, in its own bar.
    System,
}

impl Chrome {
    pub const fn own() -> Self {
        if cfg!(target_os = "macos") {
            Self::Mac
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::System
        }
    }

    pub(crate) fn is_merged(self) -> bool {
        self != Self::System
    }

    pub(crate) fn title_bar(self) -> TitlebarOptions {
        const LIGHT: f32 = 14.0;
        let lights = point(px(20.0), (BAR - px(LIGHT)) / 2.0);
        TitlebarOptions {
            title: Some(NAME.into()),
            appears_transparent: self.is_merged(),
            traffic_light_position: (self == Self::Mac).then_some(lights),
        }
    }
}

fn window_button(
    id: &'static str,
    label: String,
    name: IconName,
    area: WindowControlArea,
) -> impl IntoElement {
    let is_close = area == WindowControlArea::Close;
    let (hover, active) = if is_close {
        (rgb(0xc4_2b_1c), rgb(0xa1_26_1b))
    } else {
        (HOVER.into(), SELECTED.into())
    };
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .test_support()
        .flex()
        .items_center()
        .justify_center()
        .w(px(46.0))
        .h_full()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(active))
        .window_control_area(area)
        // The system presses these buttons itself.
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .child(icon(name, TEXT))
}

/// Name and picture of the button that changes the size of the window.
pub fn size_button(is_maximised: bool) -> (&'static str, IconName) {
    if is_maximised {
        ("restore", IconName::WindowRestore)
    } else {
        ("maximise", IconName::WindowMaximize)
    }
}

impl Desk {
    pub(crate) fn window_buttons(&self, window: &Window) -> Option<Div> {
        if self.chrome != Chrome::Windows {
            return None;
        }
        let (size, size_icon) = size_button(window.is_maximized());
        let text = |key: &str| self.words.get(key);
        let buttons = [
            window_button(
                "window-minimise",
                text("minimise"),
                IconName::WindowMinimize,
                WindowControlArea::Min,
            ),
            window_button("window-size", text(size), size_icon, WindowControlArea::Max),
            window_button(
                "window-close",
                text("close"),
                IconName::WindowClose,
                WindowControlArea::Close,
            ),
        ];
        Some(div().flex_none().flex().h(BAR).children(buttons))
    }

    /// How far from the left end the bar can start.
    pub(crate) fn bar_start(&self, window: &Window) -> Pixels {
        let has_lights = self.chrome == Chrome::Mac && !window.is_fullscreen();
        if has_lights { LIGHTS + RING } else { AROUND }
    }

    /// Lets the free places of the bar move the window.
    pub(crate) fn moves_window(&self, bar: Div, cx: &mut Context<Self>) -> Div {
        if self.chrome != Chrome::Mac {
            return bar;
        }
        bar.on_mouse_down(
            MouseButton::Left,
            cx.listener(|desk, event: &MouseDownEvent, window, _| {
                // A button has taken it.
                let is_free = !window.default_prevented();
                desk.is_moving = is_free && event.click_count == 1;
                if is_free && event.click_count == 2 {
                    window.titlebar_double_click();
                }
            }),
        )
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|desk, _, _, _| desk.is_moving = false),
        )
        .on_mouse_move(cx.listener(|desk, event: &MouseMoveEvent, window, _| {
            let is_pressed = event.pressed_button == Some(MouseButton::Left);
            if std::mem::take(&mut desk.is_moving) && is_pressed {
                (desk.system.move_window)(window);
            }
        }))
    }
}
