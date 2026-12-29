//! The list of projects.

use gpui_kit::{Context, Div, ObjectFit, Role, TestSupportExt as _, div, img, prelude::*, px};
use paint_core::projects::Stored;

use super::{column, row, told};
use crate::{
    Desk, Shown,
    look::{self, grey},
    words::LANGUAGES,
    work::PictureSize,
};

const PICTURE: f32 = 120.0;

impl Desk {
    pub(crate) fn projects_page(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let page = div()
            .id("projects")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_4()
            .p_6();
        let page = match &self.state.list {
            None => page.child(look::dim(self.words.get("loading"))),
            Some(Err(error)) => page.child(told(self.words.data_error(error))),
            Some(Ok(list)) => {
                let damaged = list.damaged.iter().map(|damaged| {
                    let problem = self.words.damaged(&damaged.file, &damaged.problem);
                    card().child(told(problem))
                });
                let is_empty = list.projects.is_empty() && list.damaged.is_empty();
                let cards = list.projects.iter().map(|p| self.project_card(p, cx));
                let cards: Vec<_> = cards.collect();
                page.when(is_empty, |d| {
                    d.child(look::big(self.words.get("no-projects")))
                        .child(look::text(self.words.get("no-projects-how")))
                })
                .children(damaged)
                .child(div().flex().flex_wrap().gap_4().children(cards))
            }
        };
        page.child(div().flex_1()).child(self.languages(cx))
    }

    fn project_card(&self, stored: &Stored, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let project = &stored.project;
        let progress = project.progress();
        let state = if project.finished {
            self.words.get("finished")
        } else {
            let done = progress.done.into();
            let args = [("done", done), ("total", progress.total.into())];
            self.words.with("steps-done", args)
        };
        let folder = stored.folder();
        let label = format!("{}. {state}", project.name);
        let first = project.pictures.first();
        let key = first.map(|p| (p.id.clone(), PictureSize::Small));
        let picture = match key.and_then(|key| self.pictures.get(&key)) {
            Some(Shown::Ready(image)) => {
                let name = project.name.as_str().into();
                let label = self.words.with("project-picture", [("project", name)]);
                div()
                    .id("picture")
                    .role(Role::Image)
                    .aria_label(label)
                    .test_support()
                    .size_full()
                    .child(img(image.clone()).size_full().object_fit(ObjectFit::Cover))
                    .into_any_element()
            }
            Some(Shown::Failed(_)) => {
                look::dim(self.words.get("picture-failed")).into_any_element()
            }
            _ => div().into_any_element(),
        };
        look::control(format!("project-{folder}"), label)
            .w(px(420.0))
            .max_w_full()
            .child(
                look::framed()
                    .bg(grey(look::PANEL))
                    .gap_4()
                    .p_3()
                    .child(
                        row()
                            .flex_none()
                            .size(px(PICTURE))
                            .rounded(px(6.0))
                            .overflow_hidden()
                            .bg(grey(look::GROUND))
                            .child(picture),
                    )
                    .child(
                        column()
                            .flex_1()
                            .gap_1()
                            .child(look::big(project.name.clone()))
                            .child(look::dim(state)),
                    ),
            )
            .on_click(cx.listener(move |desk, _, window, cx| {
                desk.open_project(&folder, window, cx);
            }))
    }

    /// Languages under their own names, so they can be found from any language.
    fn languages(&self, cx: &mut Context<Self>) -> Div {
        let buttons = LANGUAGES.iter().map(|language| {
            let is_current = *language == *self.words.language;
            look::control(format!("language-{}", language.code), language.name)
                .aria_selected(is_current)
                .when(is_current, |d| d.bg(grey(look::RAISED)))
                .child(
                    look::framed()
                        .gap_2()
                        .px_3()
                        .when(is_current, |d| d.child(look::current_bar()))
                        .child(language.name),
                )
                .on_click(cx.listener(move |desk, _, _, cx| desk.choose_language(language, cx)))
        });
        let buttons: Vec<_> = buttons.collect();
        row()
            .flex_wrap()
            .gap_2()
            .child(look::dim(self.words.get("language")))
            .children(buttons)
    }
}

fn card() -> Div {
    div()
        .p_3()
        .rounded(px(8.0))
        .bg(grey(look::PANEL))
        .border_1()
        .border_color(grey(look::FRAME))
}
