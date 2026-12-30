//! The list of projects.

use gpui_kit::{
    Context, Div, MouseButton, ObjectFit, Role, TestSupportExt as _, div, img, prelude::*, px,
};
use paint_core::projects::Stored;

use super::{column, row, told};
use crate::{
    Desk, Shown,
    icons::IconName,
    look::{self, grey},
    work::PictureSize,
};

const PICTURE: f32 = 120.0;

impl Desk {
    pub(crate) fn projects_page(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let page = column().min_h_full().gap_4().p_6();
        let page = match &self.state.list {
            None => page.child(look::dim(self.words.get("loading"))),
            Some(Err(error)) => page.child(told(self.words.data_error(error))),
            Some(Ok(list)) => {
                let damaged = list.damaged.iter().map(|damaged| {
                    let problem = self.words.damaged(&damaged.file, &damaged.problem);
                    card().child(told(problem))
                });
                let is_empty = list.projects.is_empty() && list.damaged.is_empty();
                let to_shelf = look::icon_button(
                    "to-shelf",
                    IconName::Palette,
                    self.words.get("to-shelf"),
                    cx,
                )
                .on_click(cx.listener(|desk, _, window, cx| desk.open_shelf(window, cx)));
                let new = look::main_button(
                    "new-project",
                    IconName::Plus,
                    self.words.get("new-project"),
                    cx,
                )
                .on_click(cx.listener(|desk, _, window, cx| desk.start_project(window, cx)));
                let new = row().child(new);
                let (new, new_first) = if is_empty {
                    (None, Some(new))
                } else {
                    (Some(new), None)
                };
                let cards = list.projects.iter().map(|p| self.project_card(p, cx));
                let cards: Vec<_> = cards.collect();
                page.children(new)
                    .when(is_empty, |d| {
                        d.child(look::title(self.words.get("no-projects")))
                            .child(look::text(self.words.get("no-projects-how")))
                            .children(new_first)
                            .child(row().child(to_shelf))
                    })
                    .children(damaged)
                    .child(div().flex().flex_wrap().gap_4().children(cards))
            }
        };
        look::scroller("projects", &self.project_list, page).flex_1()
    }

    fn project_card(&self, stored: &Stored, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let project = &stored.project;
        let state = if project.areas.is_empty() {
            Some(self.words.get("no-areas"))
        } else {
            project.finished.then(|| self.words.get("finished"))
        };
        let folder = stored.folder();
        let label = match &state {
            Some(state) => format!("{}. {state}", project.name),
            None => project.name.clone(),
        };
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
        look::control(format!("project-{folder}"), label, cx)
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
                            .child(look::title(project.name.clone()))
                            .children(state.map(look::dim)),
                    ),
            )
            .on_mouse_down(MouseButton::Right, {
                let folder = folder.clone();
                cx.listener(move |desk, event, window, cx| {
                    desk.project_menu(folder.clone(), event, window, cx);
                })
            })
            .on_click(cx.listener(move |desk, _, window, cx| {
                desk.open_project(&folder, window, cx);
            }))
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
