//! The shopping list.

use gpui_kit::{Context, Div, div, prelude::*, px};
use paint_core::projects::{ProjectShopping, ProjectWant};

use super::{column, row, told, warning};
use crate::{
    Desk,
    icons::IconName,
    look::{self, grey},
    state::{Shopping, needed_for},
    work::ListFor,
};

/// Needed and optional paints are side by side if both have this much space.
const COLUMN: f32 = 400.0;

impl Desk {
    pub(crate) fn shopping_page(&self, cx: &mut Context<Self>) -> Div {
        let Some(shopping) = &self.state.shopping else {
            return div();
        };
        let words = &self.words;
        let page = column()
            .gap_5()
            .p_6()
            .children(self.whose_list(shopping, cx));
        let page = match &shopping.list {
            None => page.child(look::dim(words.get("loading"))),
            Some(Err(error)) => page.child(told(words.data_error(error))),
            Some(Ok(list)) => {
                let damaged = list
                    .not_read
                    .iter()
                    .map(|damaged| warning(told(words.damaged(&damaged.file, &damaged.problem))));
                let page = page.children(damaged);
                if shopping.is_empty() {
                    let key = if list.projects == 0 {
                        "no-unfinished"
                    } else {
                        "nothing-to-buy"
                    };
                    page.child(look::text(words.get(key)))
                } else {
                    page.child(self.wants(list))
                        .child(self.copy_row(shopping, cx))
                }
            }
        };
        look::scroller("shopping", &self.shopping_list, page).flex_1()
    }

    /// All projects, or only the one from which the list was opened.
    fn whose_list(&self, shopping: &Shopping, cx: &mut Context<Self>) -> Option<Div> {
        let folder = shopping.project.clone()?;
        let words = &self.words;
        let is_all = shopping.of == ListFor::All;
        let all = look::choice("list-all", words.get("all-projects"), is_all, cx)
            .on_click(cx.listener(|desk, _, _, cx| desk.list_for(ListFor::All, cx)));
        let label = words.with("only-project", [("project", self.open_name().into())]);
        let only = look::choice("list-only", label, !is_all, cx).on_click(
            cx.listener(move |desk, _, _, cx| desk.list_for(ListFor::Project(folder.clone()), cx)),
        );
        let both = [all.into_any_element(), only.into_any_element()];
        Some(look::named_choices(words.get("projects"), both))
    }

    fn wants(&self, list: &ProjectShopping) -> Div {
        let groups = [
            ("needed-to-buy", &list.needed),
            ("optional-to-buy", &list.optional),
        ];
        let groups = groups.into_iter().filter(|(_, wants)| !wants.is_empty());
        let groups = groups.map(|(key, wants)| {
            let wants = wants.iter().map(|want| self.want(want));
            column()
                .flex_1()
                .min_w(px(COLUMN))
                .max_w_full()
                .gap_3()
                .child(look::title(self.words.get(key)))
                .children(wants)
        });
        div().flex().flex_wrap().gap_6().children(groups)
    }

    fn want(&self, want: &ProjectWant) -> Div {
        let words = &self.words;
        let reasons = needed_for(want).into_iter().map(|(project, areas)| {
            let args = [
                ("project", project.into()),
                ("areas", words.list(&areas).into()),
            ];
            look::text(words.with("needed-for", args))
        });
        let about = column()
            .flex_1()
            .gap_1()
            .child(look::paint_to_buy(words, &want.paint))
            .children(reasons);
        div()
            .flex()
            .min_w_0()
            .gap_3()
            .p_3()
            .rounded(px(8.0))
            .bg(grey(look::PANEL))
            .child(look::sample(words, want.paint.lab(), look::SAMPLE_SMALL))
            .child(about)
    }

    fn copy_row(&self, shopping: &Shopping, cx: &mut Context<Self>) -> Div {
        let copy = look::main_button("copy-list", IconName::Copy, self.words.get("copy-list"), cx)
            .on_click(cx.listener(|desk, _, _, cx| desk.copy_list(cx)));
        let copied = shopping
            .is_copied
            .then(|| look::text(self.words.get("copied")));
        row().gap_3().child(copy).children(copied)
    }
}
