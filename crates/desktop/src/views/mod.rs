//! The places of the app, and the parts around them. Texts come from [`Words`](crate::words::Words).

use gpui_kit::{Context, Div, prelude::*, px};

use crate::{
    Desk,
    look::{self, grey},
    state::{Notice, Place},
    words::{LANGUAGES, Told},
};

mod paint;
mod project;
mod projects;
mod refine;
mod shelf;

/// What was not possible, and below it what the system or the file reports.
fn told(told: Told) -> Div {
    let detail = told.detail.map(look::dim);
    column().child(look::text(told.text)).children(detail)
}

fn column() -> Div {
    gpui_kit::div().flex().flex_col().min_w_0()
}

fn row() -> Div {
    gpui_kit::div().flex().items_center().min_w_0()
}

impl Desk {
    pub(crate) fn top_bar(&self, cx: &mut Context<Self>) -> Div {
        let back = self.state.back().map(|place| {
            let name = match place {
                Place::Projects => self.words.get("projects"),
                Place::Project => self.project_name(),
                Place::Shelf => self.words.get("shelf"),
                Place::Refine => self.words.get("refine-colours"),
            };
            let label = self.words.with("back-to", [("place", name.into())]);
            look::button("back", label, cx)
                .on_click(cx.listener(move |desk, _, window, cx| desk.go(place, window, cx)))
        });
        let name = match self.state.place {
            Place::Projects => self.words.get("projects"),
            Place::Project => self.project_name(),
            Place::Shelf => self.words.get("shelf"),
            Place::Refine => self.refine_title(),
        };
        let shelf = matches!(self.state.place, Place::Projects | Place::Project).then(|| {
            look::button("shelf", self.words.get("shelf"), cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.open_shelf(window, cx)))
        });
        row()
            .flex_none()
            .gap_3()
            .px_4()
            .py_2()
            .min_h(px(look::CONTROL + 16.0))
            .bg(grey(look::PANEL))
            .border_b_1()
            .border_color(grey(look::LINE))
            .children(back)
            .child(look::big(name).flex_1())
            .children(shelf)
    }

    /// Messages push the place down instead of covering it.
    pub(crate) fn notices(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let notices = self.state.notices.iter().enumerate();
        notices
            .map(|(index, notice)| {
                let close = look::button(format!("close-{index}"), self.words.get("close"), cx);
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

    /// Languages under their own names, so they can be found from any language.
    fn languages(&self, cx: &mut Context<Self>) -> Div {
        let buttons = LANGUAGES.iter().map(|language| {
            let is_current = *language == *self.words.language;
            let id = format!("language-{}", language.code);
            look::choice(id, language.name, is_current, cx).on_click(
                cx.listener(move |desk, _, window, cx| desk.choose_language(language, window, cx)),
            )
        });
        let buttons: Vec<_> = buttons.collect();
        row()
            .flex_wrap()
            .gap_2()
            .child(look::dim(self.words.get("language")))
            .children(buttons)
    }

    pub(crate) fn reminder(&self) -> Div {
        row()
            .flex_none()
            .px_4()
            .py_1()
            .border_t_1()
            .border_color(grey(look::LINE))
            .child(look::dim(self.words.get("screen-colours")))
    }
}
