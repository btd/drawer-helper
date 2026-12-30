//! The paints the user has, and those that could be added.

use gpui_kit::{AnyElement, Context, Div, Window, div, prelude::*, px};
use paint_core::catalogue::ResolvedPaint;

use super::{column, row, told};
use crate::{
    Desk,
    icons::IconName,
    look::{self, grey},
    state::{Found, Said, Side},
    work::PaintId,
};

/// From this width on, an opened paint is beside the list instead of in its place.
const WIDE: f32 = 1000.0;
const SIDE: f32 = 380.0;
const CARD: f32 = 290.0;
/// More would not be looked through. Another word finds the paint sooner.
const MOST: usize = 24;

pub(super) fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    let first = chars.next().into_iter().flat_map(char::to_uppercase);
    first.collect::<String>() + chars.as_str()
}

impl Desk {
    pub(crate) fn shelf_page(
        &self,
        width: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let side = match &self.state.shelf.side {
            None => None,
            Some(Side::Paint(_)) => {
                let paint = self.state.opened_paint();
                paint.map(|p| self.paint_page(p, cx))
            }
            Some(Side::Correct(_, problem)) => {
                let paint = self.state.opened_paint();
                paint.map(|p| self.correct_page(p, problem.as_ref(), window, cx))
            }
            Some(Side::New(problem)) => Some(self.new_paint(problem.as_ref(), window, cx)),
        };
        let is_wide = width >= WIDE;
        let page = column().flex_1().min_h_0().children(self.said(cx));
        let list = |cx: &mut Context<Self>| {
            let content = match &self.state.shelf.paints {
                None => {
                    let loading = look::dim(self.words.get("loading"));
                    column().px_6().child(loading).into_any_element()
                }
                Some(Err(error)) => {
                    let problem = told(self.words.data_error(error));
                    problem.px_6().into_any_element()
                }
                Some(Ok(_)) => self.paints_list(cx).into_any_element(),
            };
            column()
                .flex_1()
                .min_h_0()
                .child(self.find_row(window, cx))
                .child(look::scroller("paints", &self.paint_list, content).flex_1())
        };
        let Some(side) = side else {
            return page.child(list(cx)).into_any_element();
        };
        let side = look::scroller("side", &self.side, side).bg(grey(look::PANEL));
        if !is_wide {
            return page.child(side.flex_1()).into_any_element();
        }
        let side = side
            .flex_none()
            .w(px(SIDE))
            .border_l_1()
            .border_color(grey(look::LINE));
        let both = div().flex_1().min_h_0().flex();
        page.child(both.child(list(cx)).child(side))
            .into_any_element()
    }

    /// What was saved last, above everything so that it is seen from both the list and a paint.
    fn said(&self, cx: &mut Context<Self>) -> Option<Div> {
        let words = &self.words;
        let said = self.state.shelf.said.as_ref()?;
        let of_paint = |key, name: &str| words.with(key, [("paint", name.into())]);
        let text = match said {
            Said::Added(name) => of_paint("said-added", name),
            Said::AlreadyOwned(name) => of_paint("said-owned", name),
            Said::Removed(_, name) => of_paint("said-removed", name),
            Said::Measured(count) => words.count("said-measured", *count),
            Said::Corrected(updated) => of_paint("said-corrected", &updated.after.label()),
            Said::CorrectionUndone(name) => of_paint("said-correction-undone", name),
            Said::CorrectionStays(name) => of_paint("said-correction-stays", name),
            Said::ReadingsRemoved(removed) => {
                let count = removed.readings.len().into();
                let args = [("photo", removed.file.as_str().into()), ("count", count)];
                words.with("said-readings-removed", args)
            }
            Said::Restored => words.get("said-restored"),
            Said::NotRestored(paints) => {
                let args = [("paints", words.list(paints).into())];
                words.with("said-not-restored", args)
            }
        };
        let can_undo = matches!(
            said,
            Said::Removed(..) | Said::ReadingsRemoved(_) | Said::Corrected(_)
        );
        let undo = can_undo.then(|| {
            look::icon_button("undo", IconName::Undo2, words.get("undo"), cx)
                .on_click(cx.listener(|desk, _, _, cx| desk.undo(cx)))
        });
        let line = row()
            .flex_none()
            .gap_3()
            .px_6()
            .pt_3()
            .min_h(px(look::CONTROL))
            .child(look::text(text));
        Some(line.children(undo))
    }

    fn find_row(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let find = self.words.get("find");
        let field = look::field("find", find, &self.search, window, cx)
            .flex_1()
            .min_w(px(280.0))
            .max_w(px(560.0));
        let is_open = self.state.open.as_ref().is_some_and(|o| o.loaded.is_some());
        let only = is_open.then(|| {
            let name = self.open_name();
            let label = self.words.with("only-for", [("project", name.into())]);
            look::toggle("only-for", label, self.state.shelf.only_project, cx).on_click(
                cx.listener(|desk, _, _, cx| {
                    desk.state.shelf.only_project ^= true;
                    cx.notify();
                }),
            )
        });
        row()
            .flex_none()
            .flex_wrap()
            .gap_3()
            .px_6()
            .py_3()
            .child(field)
            .children(only)
            .child(
                look::icon_button(
                    "mix-colour",
                    IconName::Droplets,
                    self.words.get("mix-colour"),
                    cx,
                )
                .on_click(cx.listener(|desk, _, window, cx| desk.mix_colour(window, cx))),
            )
            .child(
                look::icon_button("refine", IconName::Image, self.words.get("refine"), cx)
                    .on_click(
                        cx.listener(|desk, _, window, cx| desk.start_refining(None, window, cx)),
                    ),
            )
    }

    fn paints_list(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let words = &self.words;
        let found = self.state.found(|kind| words.product_type(kind));
        let Found {
            groups: owned,
            not_owned,
        } = found.unwrap_or_default();
        let is_empty = !self.state.has_paints();
        let list = column().min_h_full().gap_5().px_6().pb_6();
        let is_searching = !self.state.shelf.query.trim().is_empty();
        let has_match = !owned.is_empty() || !not_owned.is_empty();
        let nothing = (!has_match && is_searching).then(|| {
            let clear =
                look::icon_button("clear-search", IconName::X, words.get("clear-search"), cx)
                    .on_click(cx.listener(|desk, _, window, cx| desk.clear_search(window, cx)));
            column()
                .gap_3()
                .child(look::title(words.get("no-matches")))
                .child(row().flex_wrap().gap_3().child(clear))
        });
        let empty = (is_empty && !is_searching).then(|| {
            column()
                .gap_2()
                .child(look::title(words.get("empty-shelf")))
                .child(look::text(words.get("empty-shelf-how")))
        });
        let mut groups = Vec::new();
        for (kind, paints) in &owned {
            let name = capitalised(&words.product_type(*kind));
            groups.push(self.group(name, paints.len(), paints, cx));
        }
        if !not_owned.is_empty() {
            let total = not_owned.len();
            let shown = &not_owned[..total.min(MOST)];
            let more = (total > MOST).then(|| {
                let args = [("shown", MOST.into()), ("total", total.into())];
                look::dim(words.with("count-shown", args))
            });
            let group = self.group(words.get("not-on-shelf"), total, shown, cx);
            groups.push(group.children(more));
        }
        let other = is_searching.then(|| {
            let button = look::icon_button("add-other", IconName::Plus, words.get("add-other"), cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.describe_new(window, cx)));
            row().child(button)
        });
        list.children(nothing)
            .children(empty)
            .children(groups)
            .children(other)
    }

    fn group(
        &self,
        name: String,
        count: usize,
        paints: &[&ResolvedPaint],
        cx: &mut Context<Self>,
    ) -> Div {
        let cards: Vec<_> = paints.iter().map(|p| self.paint_card(p, cx)).collect();
        let title = div()
            .flex()
            .items_baseline()
            .gap_3()
            .child(look::title(name))
            .child(look::dim(count.to_string()));
        let mut grid = div().flex().flex_wrap().gap_3().children(cards);
        // The last row keeps the widths of the others.
        for _ in 0..6 {
            grid = grid.child(div().flex_1().min_w(px(CARD)).h_0());
        }
        column().gap_3().child(title).child(grid)
    }

    fn paint_card(
        &self,
        paint: &ResolvedPaint,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let id = PaintId::of(paint);
        let key = format!("{}-{}", paint.vendor, paint.code);
        let is_current = self.state.shelf.side.as_ref().and_then(Side::paint) == Some(&id);
        let label = format!(
            "{} {}. {}",
            paint.name,
            paint.code,
            self.words.origin(paint)
        );
        let add = (!paint.owned).then(|| {
            let name = paint.label();
            let id = id.clone();
            let label = self.words.with("add-paint", [("paint", name.into())]);
            look::control(format!("add-{key}"), label, cx)
                .flex_none()
                .flex()
                .child(look::icon_face(IconName::Plus, self.words.get("add")))
                .on_click(cx.listener(move |desk, _, window, cx| desk.add(&id, window, cx)))
        });
        let open = look::control(format!("paint-{key}"), label, cx)
            .aria_selected(is_current)
            .flex_1()
            .flex()
            .items_center()
            .gap_3()
            .p_2()
            .when(is_current, |d| {
                d.child(look::current_bar().absolute().left_0())
            })
            .child(look::sample(&self.words, paint.lab(), look::SAMPLE_SMALL))
            .child(look::paint_line(&self.words, paint, None).flex_1())
            .on_click(cx.listener(move |desk, _, _, cx| {
                // The page beside the list makes it narrower, which moves the cards.
                look::follow_focus();
                desk.open_paint(id.clone(), cx);
            }));
        row()
            .flex_1()
            .min_w(px(CARD))
            .rounded(px(8.0))
            .bg(grey(if is_current {
                look::RAISED
            } else {
                look::PANEL
            }))
            .child(open)
            .children(add.map(|a| div().flex_none().pr_2().child(a)))
    }
}
