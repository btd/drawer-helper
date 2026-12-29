//! Name, note and areas of the open project.

use gpui_kit::{Context, Div, Role, Window, div, prelude::*, px};
use paint_core::project::ProjectArea;

use super::{column, row, told, warning};
use crate::{
    Desk,
    look::{self, grey},
    state::{Draft, Text},
};

/// More would make long lines of text.
const WIDTH: f32 = 640.0;

impl Desk {
    pub(crate) fn settings_page(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let Some(open) = &self.state.open else {
            return div();
        };
        let words = &self.words;
        let label = words.get("name");
        let field = look::field("new-name", label.clone(), &self.new_name, window, cx);
        let name = self.draft_part(Text::Name, "save-name", label, field, cx);
        let label = words.get("note-title");
        let field = look::text_field("new-note", label.clone(), &self.project_note, window, cx);
        let note = self.draft_part(Text::Note, "save-note", label, field, cx);
        let areas = open.areas();
        let order = (areas.len() > 1).then(|| self.order(areas, cx));
        let page = column()
            .gap_6()
            .p_6()
            .max_w(px(WIDTH))
            .children(self.last_change(open, cx))
            .child(name)
            .child(note)
            .children(order);
        look::scroller("settings", &self.settings, page).flex_1()
    }

    /// A text with its own button to save it, as soon as it is changed.
    fn draft_part(
        &self,
        text: Text,
        id: &'static str,
        label: String,
        field: Div,
        cx: &mut Context<Self>,
    ) -> Div {
        let draft = self.state.draft(&text);
        let is_touched = draft.is_some_and(|d| self.is_touched(d, cx));
        let save = is_touched.then(|| {
            let save = look::button(id, self.words.get("save"), cx).on_click(
                cx.listener(move |desk, _, window, cx| desk.save_text(&text, window, cx)),
            );
            row().child(save)
        });
        column()
            .gap_1()
            .child(look::text(label))
            .child(field)
            .children(draft.and_then(|d| self.draft_problem(d)))
            .children(save)
    }

    pub(super) fn draft_problem(&self, draft: &Draft) -> Option<Div> {
        if let Some(problem) = draft.name_problem {
            return Some(self.name_problem(problem));
        }
        let problem = draft.problem.as_ref()?;
        Some(warning(told(self.words.data_error(problem))))
    }

    fn order(&self, areas: &[ProjectArea], cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let last = areas.len() - 1;
        let lines = areas.iter().enumerate().map(|(index, area)| {
            let button = |key: &'static str, earlier: bool| {
                let name = area.name().to_owned();
                look::button(format!("{key}-{name}"), words.get(key), cx).on_click(cx.listener(
                    move |desk, _, window, cx| desk.move_area(&name, earlier, window, cx),
                ))
            };
            row()
                .gap_2()
                .py_1()
                .border_b_1()
                .border_color(grey(look::LINE))
                .child(look::text(area.name().to_owned()).flex_1())
                .children((index > 0).then(|| button("earlier", true)))
                .children((index < last).then(|| button("later", false)))
        });
        let lines: Vec<_> = lines.collect();
        let label = words.get("areas");
        column()
            .gap_2()
            .child(look::text(label.clone()))
            .child(look::dim(words.get("order-how")))
            .child(
                column()
                    .id("order")
                    .role(Role::List)
                    .aria_label(label)
                    .children(lines),
            )
    }
}
