//! The shopping list.

use gpui_kit::{Context, Div, Window, div, prelude::*};
use paint_core::projects::{ProjectShopping, ProjectWant};

use super::{column, one_panel, row, told, warning};
use crate::{
    Desk,
    icons::IconName,
    look::{
        colours::{self, colour},
        elements::{choice, heading, main_button, named_choices, normal, note},
        foundation::*,
        paints::Sample,
    },
    state::{Shopping, needed_for},
    work::ListFor,
};

impl Desk {
    pub(crate) fn shopping_page(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let Some(shopping) = &self.state.shopping else {
            return div();
        };
        let words = &self.words;
        let page = column()
            .gap(AROUND)
            .children(self.taken(cx))
            .children(self.whose_list(shopping, cx));
        let page = match &shopping.list {
            None => page.child(note(words.get("loading"))),
            Some(Err(error)) => page.child(told(words.data_error(error))),
            Some(Ok(list)) => {
                let damaged = list
                    .not_read
                    .iter()
                    .map(|damaged| warning(words.damaged(&damaged.file, &damaged.problem), vec![]));
                let page = page.children(damaged);
                if shopping.is_empty() {
                    let key = if list.projects == 0 {
                        "no-unfinished"
                    } else {
                        "nothing-to-buy"
                    };
                    page.child(normal(words.get(key)))
                } else {
                    page.child(self.wants(list, &shopping.of, window, cx))
                        .child(self.copy_row(shopping, cx))
                }
            }
        };
        one_panel("shopping", &self.shopping_list, page)
    }

    /// All projects, or only the one from which the list was opened.
    fn whose_list(&self, shopping: &Shopping, cx: &mut Context<Self>) -> Option<Div> {
        let folder = shopping.project.clone()?;
        let words = &self.words;
        let is_all = shopping.of == ListFor::All;
        let all = choice("list-all", words.get("all-projects"), is_all, cx)
            .on_click(cx.listener(|desk, _, _, cx| desk.list_for(ListFor::All, cx)));
        let label = words.with("only-project", [("project", self.open_name().into())]);
        let only =
            choice("list-only", label, !is_all, cx).on_click(cx.listener(move |desk, _, _, cx| {
                desk.list_for(ListFor::Project(folder.clone()), cx)
            }));
        let both = [all.into_any_element(), only.into_any_element()];
        Some(named_choices(words.get("projects"), both))
    }

    fn wants(
        &self,
        list: &ProjectShopping,
        of: &ListFor,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let is_wide = window.viewport_size().width >= MIDDLE;
        let groups = [
            ("needed-to-buy", &list.needed),
            ("optional-to-buy", &list.optional),
        ];
        let groups = groups.into_iter().filter(|(_, wants)| !wants.is_empty());
        let groups = groups.map(|(key, wants)| {
            let wants = wants.iter().map(|want| {
                let without = self.cannot_get_it(&want.paint, of, is_wide, cx);
                column().gap(GROUP).child(self.want(want)).child(without)
            });
            let wants: Vec<_> = wants.collect();
            column()
                .gap(AROUND)
                .child(heading(self.words.get(key)))
                .children(wants)
        });
        column().gap(APART).children(groups)
    }

    fn want(&self, want: &ProjectWant) -> Div {
        let words = &self.words;
        let reasons = needed_for(want).into_iter().map(|(project, of)| {
            let of: Vec<_> = of.iter().map(|of| words.owner(of)).collect();
            let args = [
                ("project", project.into()),
                ("areas", words.list(&of).into()),
            ];
            normal(words.with("needed-for", args))
        });
        let about = column()
            .flex_1()
            .gap(TIGHT)
            .child(colours::paint_to_buy(words, &want.paint))
            .children(reasons);
        div()
            .flex()
            .min_w_0()
            .gap(INSIDE)
            .child(colour(
                words,
                Sample::of(&want.paint),
                COLOUR_MEDIUM,
                Surface::Panel,
            ))
            .child(about)
    }

    fn copy_row(&self, shopping: &Shopping, cx: &mut Context<Self>) -> Div {
        let copy = main_button("copy-list", IconName::Copy, self.words.get("copy-list"), cx)
            .on_click(cx.listener(|desk, _, _, cx| desk.copy_list(cx)));
        let copied = shopping.is_copied.then(|| normal(self.words.get("copied")));
        row().gap(GROUP).child(copy).children(copied)
    }
}
