//! The list of projects.

use gpui_kit::{AnyElement, Context, MouseButton, div, prelude::*};
use paint_core::projects::Stored;

use super::{cards, column, one_panel, page, row, told, warning};
use crate::{
    Desk,
    icons::IconName,
    look::{
        self,
        colours::{Picture, project_card},
        elements::{Pressable, button, heading, main_button, normal, note},
        foundation::*,
    },
};

impl Desk {
    pub(crate) fn projects_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let place = column().min_h_full().gap(AROUND).p(AROUND);
        let place = match &self.state.list {
            None => place.child(note(self.words.get("loading"))),
            Some(Err(error)) => place.child(told(self.words.data_error(error))),
            Some(Ok(list)) => {
                let label = self.words.get("new-project");
                let new = main_button("new-project", IconName::Plus, label, cx)
                    .on_click(cx.listener(|desk, _, window, cx| desk.start_project(window, cx)));
                let new = row().child(new);
                if list.projects.is_empty() && list.damaged.is_empty() {
                    let label = self.words.get("to-shelf");
                    let to_shelf = button("to-shelf", IconName::Palette, label, cx)
                        .on_click(cx.listener(|desk, _, window, cx| desk.open_shelf(window, cx)));
                    let content = column()
                        .child(heading(self.words.get("no-projects")))
                        .child(normal(self.words.get("no-projects-how")))
                        .child(new)
                        .child(row().child(to_shelf));
                    return one_panel("projects", &self.project_list, content).into_any_element();
                }
                let damaged = list.damaged.iter().map(|damaged| {
                    warning(self.words.damaged(&damaged.file, &damaged.problem), vec![])
                });
                let all = list.projects.iter();
                let all = all.map(|p| div().flex().child(self.card_of(p, cx).flex_1()));
                let all: Vec<_> = all.collect();
                place.child(new).children(damaged).child(cards(all))
            }
        };
        let place = look::scroller("projects", &self.project_list, place).flex_1();
        page().child(place).into_any_element()
    }

    fn card_of(&self, stored: &Stored, cx: &mut Context<Self>) -> Pressable {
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
        let picture = project.pictures.first();
        let picture = picture.map_or(Picture::Icon(IconName::Image), |p| {
            self.small_picture(&p.id)
        });
        let state = state.map(Into::into);
        project_card(
            format!("project-{folder}"),
            label,
            project.name.clone(),
            state,
            picture,
            cx,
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
