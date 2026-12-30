//! The places of the app, and the parts around them. Texts come from [`Words`](crate::words::Words).

use gpui_kit::{Context, Div, Window, WindowControlArea, div, prelude::*, px};

use crate::{
    Desk,
    chrome::{BAR, Chrome},
    icons::IconName,
    look::{self, grey},
    state::{Notice, Place},
    words::{LANGUAGES, Told},
};

mod choose;
mod colour;
mod create;
mod mixing;
mod model;
mod offers;
mod outline;
mod paint;
mod project;
mod projects;
mod refine;
mod settings;
mod shelf;
mod shopping;
mod step;

/// What was not possible, and below it what the system or the file reports.
fn told(told: Told) -> Div {
    let detail = told.detail.map(look::dim);
    column().child(look::text(told.text)).children(detail)
}

/// The buttons beside a name go to another line before it has less space than this.
const NAME: f32 = 180.0;

fn column() -> Div {
    div().flex().flex_col().min_w_0()
}

fn row() -> Div {
    div().flex().items_center().min_w_0()
}

/// Something to pay attention to, marked by a bar.
fn warning(content: impl IntoElement) -> Div {
    div()
        .min_w_0()
        .pl_3()
        .border_l_4()
        .border_color(grey(look::FRAME))
        .child(content)
}

/// A picture to work in, and beside or below it what is asked.
fn beside(picture: Div, panel: Div, window: &Window) -> Div {
    split(picture, panel, 480.0, 0.42, window)
}

/// `width` is that of the panel. `height` is the share for the picture when it is above the panel.
fn split(picture: Div, panel: Div, width: f32, height: f32, window: &Window) -> Div {
    const WIDE: f32 = 1100.0;
    let space = window.viewport_size();
    let panel = panel.bg(grey(look::PANEL));
    let page = div().flex_1().min_h_0().flex();
    if f32::from(space.width) >= WIDE {
        let panel = panel
            .flex_none()
            .w(px(width))
            .h_full()
            .border_l_1()
            .border_color(grey(look::LINE));
        return page.child(picture.flex_1().h_full()).child(panel);
    }
    let picture = picture.flex_none().h(space.height * height);
    page.flex_col().child(picture).child(panel.flex_1())
}

impl Desk {
    pub(crate) fn top_bar(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let is_step = self.state.place == Place::Step;
        let back = self.state.back().map(|place| {
            let name = match place {
                Place::Project if is_step && !self.is_only_step() => self.area_of_step(),
                Place::Step | Place::Mixing => self.step_name(),
                Place::Projects => self.words.get("projects"),
                Place::Project | Place::Outline => self.open_name(),
                Place::Shelf => self.words.get("shelf"),
                Place::Colour => self.words.get("mix-colour"),
                Place::Refine => self.words.get("refine-colours"),
                Place::Create => self.words.get("new-project"),
                Place::Model => self.words.get("model"),
                Place::Settings => self.words.get("edit-project"),
                Place::Shopping => self.words.get("shopping-list"),
            };
            let label = self.words.with("back-to", [("place", name.into())]);
            look::icon_button("back", IconName::ChevronLeft, label, cx)
                .on_click(cx.listener(move |desk, _, window, cx| desk.go(place, window, cx)))
        });
        let name = match self.state.place {
            Place::Projects => self.words.get("projects"),
            Place::Project | Place::Outline => self.open_name(),
            Place::Create => self.words.get("new-project"),
            Place::Model => self.words.get("model"),
            Place::Settings => self.words.get("edit-project"),
            Place::Shelf => self.words.get("shelf"),
            Place::Colour => self.words.get("mix-colour"),
            Place::Refine => self.refine_title(),
            Place::Step => self.step_name(),
            Place::Shopping => self.words.get("shopping-list"),
            Place::Mixing if self.state.is_free_mix() => self.words.get("mix-any"),
            Place::Mixing => {
                let args = [("step", self.step_name().into())];
                self.words.with("mix-yourself", args)
            }
        };
        let has_shelf = matches!(
            self.state.place,
            Place::Projects
                | Place::Project
                | Place::Outline
                | Place::Step
                | Place::Mixing
                | Place::Shopping
        ) && !self.state.is_free_mix();
        let has_list = matches!(self.state.place, Place::Projects | Place::Project);
        let list = has_list.then(|| {
            look::icon_button(
                "shopping-list",
                IconName::ShoppingCart,
                self.words.get("shopping-list"),
                cx,
            )
            .on_click(cx.listener(|desk, _, window, cx| desk.open_shopping(window, cx)))
        });
        let can_edit = self.state.place == Place::Project && self.stored().is_some();
        let edit = can_edit.then(|| {
            look::icon_button("edit-project", IconName::Pencil, self.words.get("edit"), cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.open_settings(window, cx)))
        });
        let shelf = has_shelf.then(|| {
            look::icon_button("shelf", IconName::Palette, self.words.get("shelf"), cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.open_shelf(window, cx)))
        });
        let title = row()
            .flex_1()
            .min_w(px(NAME))
            .min_h(px(look::CONTROL))
            .when(self.chrome == Chrome::Windows, |title| {
                title.window_control_area(WindowControlArea::Drag)
            })
            .child(look::title(name).flex_1().min_w_0());
        let content = row()
            .flex_1()
            .flex_wrap()
            .gap_3()
            .pl(px(self.bar_start(window)))
            .pr_4()
            .py_2()
            .min_h(px(BAR))
            .children(back)
            .child(title)
            .children(list)
            .children(edit)
            .children(shelf);
        let bar = div()
            .flex_none()
            .flex()
            .items_start()
            .bg(grey(look::PANEL))
            .border_b_1()
            .border_color(grey(look::LINE))
            .child(content)
            .children(self.window_buttons(window));
        self.moves_window(bar, cx)
    }

    /// Messages push the place down instead of covering it.
    pub(crate) fn notices(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let notices = self.state.notices.iter().enumerate();
        notices
            .map(|(index, notice)| {
                let close = look::icon_button(
                    format!("close-{index}"),
                    IconName::X,
                    self.words.get("close"),
                    cx,
                );
                row()
                    .flex_none()
                    .gap_3()
                    .px_4()
                    .py_2()
                    .bg(grey(look::RAISED))
                    .border_b_1()
                    .border_color(grey(look::FRAME))
                    .child(told(self.notice(notice)).flex_1())
                    .child(close.on_click(cx.listener(move |desk, _, _, cx| {
                        desk.state.close_notice(index);
                        cx.notify();
                    })))
            })
            .collect()
    }

    fn notice(&self, notice: &Notice) -> Told {
        let words = &self.words;
        match notice {
            Notice::RecipeChanged { area, steps } => {
                let steps: Vec<_> = steps.iter().map(|s| words.step(*s)).collect();
                let steps = words.list(&steps);
                let args = [("area", area.as_str().into()), ("steps", steps.into())];
                words.with("recipe-changed", args).into()
            }
            Notice::AreaGone(area) => words
                .with("area-gone", [("area", area.as_str().into())])
                .into(),
            Notice::ProjectGone(name) => words
                .with("project-gone", [("project", name.as_str().into())])
                .into(),
            Notice::LastProjectGone => words.get("last-project-gone").into(),
            Notice::ProjectDeleted(deleted) => {
                let args = [("project", deleted.name.as_str().into())];
                let left = &deleted.left;
                Told {
                    text: words.with("project-deleted", args),
                    detail: (!left.is_empty()).then(|| {
                        let left = [("files", words.list(left).into())];
                        words.with("files-left", left)
                    }),
                }
            }
            Notice::MemoryDamaged(problem) => Told {
                text: words.get("memory-damaged"),
                detail: Some(format!("{}: {}", problem.file, problem.detail)),
            },
            Notice::ShelfNotSaved(failure) | Notice::ProjectNotSaved(failure) => {
                words.data_error(&failure.0)
            }
            Notice::MemoryNotSaved(problem) => Told {
                text: words.get("memory-failed"),
                detail: Some(format!("{}: {}", problem.file, problem.detail)),
            },
        }
    }

    /// The codes of the languages. Screen readers hear their own names.
    fn languages(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let buttons = LANGUAGES.iter().map(|language| {
            let is_current = *language == *self.words.language;
            let id = format!("language-{}", language.code);
            let code = language.code.to_uppercase();
            look::choice_shown_as(id, language.name, code, is_current, cx).on_click(
                cx.listener(move |desk, _, window, cx| desk.choose_language(language, window, cx)),
            )
        });
        let buttons: Vec<_> = buttons.collect();
        look::choices(self.words.get("language"), buttons)
            .flex_none()
            .border_0()
            .bg(grey(look::GROUND))
    }

    /// The bar at the bottom of every page.
    pub(crate) fn bottom_bar(&self, cx: &mut Context<Self>) -> Div {
        row()
            .flex_none()
            .gap_3()
            .pl_4()
            .pr_1()
            .border_t_1()
            .border_color(grey(look::LINE))
            .child(look::dim(self.words.get("screen-colours")))
            .child(div().flex_1())
            .child(self.languages(cx))
    }
}
