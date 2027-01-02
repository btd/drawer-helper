//! The paints the user has, and those that could be added.

use gpui_kit::{AnyElement, Context, Div, Pixels, Window, div, prelude::*};
use paint_core::catalogue::ResolvedPaint;

use super::{buttons, cards, column, done, group, page, row, told};
use crate::{
    Desk,
    icons::IconName,
    look::{
        self,
        colours::paint_card,
        elements::{
            button, button_shown_as, choice, field, heading, named_choices, normal, note,
            quiet_button, scrolled_panel, small, toggle,
        },
        foundation::*,
    },
    state::{Found, Mixed, Said, Side},
    work::PaintId,
};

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
        width: Pixels,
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
        let list = |cx: &mut Context<Self>| {
            let content = match &self.state.shelf.paints {
                None => {
                    let loading = note(self.words.get("loading"));
                    column().px(AROUND).child(loading).into_any_element()
                }
                Some(Err(error)) => {
                    let problem = told(self.words.data_error(error));
                    problem.px(AROUND).into_any_element()
                }
                Some(Ok(_)) => self.paints_list(cx).into_any_element(),
            };
            column()
                .flex_1()
                .min_h_0()
                .child(self.find_row(window, cx))
                .children(self.worth_a_swatch())
                .child(look::scroller("paints", &self.paint_list, content).flex_1())
        };
        let place = page().flex_col().children(self.said(cx));
        let Some(side) = side else {
            return place.child(list(cx)).into_any_element();
        };
        let side = scrolled_panel("side", &self.side, side);
        if !is_wide {
            return place.child(side.flex_1()).into_any_element();
        }
        let side = side.flex_none().w(SIDE_WIDE).h_full();
        let both = div().flex_1().min_h_0().flex().gap(GROUP);
        place
            .child(both.child(list(cx)).child(side))
            .into_any_element()
    }

    /// What was saved last, above everything so that it is seen from both the list and a paint.
    pub(super) fn said(&self, cx: &mut Context<Self>) -> Option<Div> {
        let words = &self.words;
        let said = self.state.shelf.said.as_ref()?;
        let of_paint = |key, name: &str| words.with(key, [("paint", name.into())]);
        let text = match said {
            Said::Added(name) => of_paint("said-added", name),
            Said::AlreadyOwned(name) => of_paint("said-owned", name),
            Said::Removed(_, name) => of_paint("said-removed", name),
            Said::Measured {
                paints,
                mixes,
                mixed,
                ..
            } => {
                let saved = match (paints, mixes) {
                    (0, 1) => words.get("said-mix-saved"),
                    _ => words.count("said-measured", paints + mixes),
                };
                let mixed = mixed.as_ref().map(|mixed| match mixed {
                    Mixed::Recipes(paints) => {
                        let args = [("paints", words.list(paints).into())];
                        words.with("said-mix-used", args)
                    }
                    Mixed::OnlyThisRecipe => words.get("mix-alone"),
                });
                let told: Vec<_> = [Some(saved), mixed].into_iter().flatten().collect();
                told.join(" ")
            }
            Said::SavingUndone => words.get("taken-back"),
            Said::Corrected(updated) => of_paint("said-corrected", &updated.after.label()),
            Said::CorrectionUndone(name) => of_paint("said-correction-undone", name),
            Said::CorrectionStays(name) => of_paint("said-correction-stays", name),
            Said::ReadingsRemoved(removed) => {
                let count = (removed.readings.len() + removed.mixes.len()).into();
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
            Said::Removed(..)
                | Said::ReadingsRemoved(_)
                | Said::Corrected(_)
                | Said::Measured { .. }
        );
        let undo = can_undo.then(|| {
            quiet_button("undo", IconName::Undo2, words.get("undo"), cx)
                .on_click(cx.listener(|desk, _, _, cx| desk.undo(cx)))
        });
        Some(done(text, undo.into_iter().collect()))
    }

    fn find_row(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let find = self.words.get("find");
        let field = field("find", find, IconName::Search, &self.search, window, cx)
            .flex_1()
            .min_w(CARD)
            .max_w(COLUMN);
        let is_open = self.state.open.as_ref().is_some_and(|o| o.loaded.is_some());
        let only = is_open.then(|| {
            let name = self.open_name();
            let label = self.words.with("only-for", [("project", name.into())]);
            toggle("only-for", label, self.state.shelf.only_project, cx).on_click(cx.listener(
                |desk, _, _, cx| {
                    desk.state.shelf.only_project ^= true;
                    cx.notify();
                },
            ))
        });
        row()
            .flex_none()
            .flex_wrap()
            .gap(GROUP)
            .px(AROUND)
            .pb(AROUND)
            .child(field)
            .children(only)
            .child(
                button(
                    "mix-colour",
                    IconName::Droplets,
                    self.words.get("mix-colour"),
                    cx,
                )
                .on_click(cx.listener(|desk, _, window, cx| desk.mix_colour(window, cx))),
            )
            .child(
                button("refine", IconName::Image, self.words.get("refine"), cx).on_click(
                    cx.listener(|desk, _, window, cx| desk.start_refining(None, window, cx)),
                ),
            )
            .child(
                button(
                    "swatch-sheet",
                    IconName::Printer,
                    self.words.get("swatch-sheet"),
                    cx,
                )
                .on_click(cx.listener(|desk, _, window, cx| desk.open_sheet(window, cx))),
            )
    }

    /// The few paints whose real colour matters most now.
    fn worth_a_swatch(&self) -> Option<Div> {
        const MOST: usize = 6;
        let worth = self.state.shelf.for_sheet.worth.iter();
        let names = worth.filter_map(|id| Some(self.state.paint(id)?.name.clone()));
        let names: Vec<_> = names.collect();
        let mut paints = names[..names.len().min(MOST)].to_vec();
        if names.len() > MOST {
            let more = (names.len() - MOST).into();
            paints.push(self.words.with("count-more", [("count", more)]));
        }
        let paints = self.words.list(&paints);
        let text = self
            .words
            .with("worth-a-swatch", [("paints", paints.into())]);
        (!names.is_empty()).then(|| div().flex_none().px(AROUND).pb(AROUND).child(normal(text)))
    }

    fn paints_list(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let words = &self.words;
        let found = self.state.found(|kind| words.product_type(kind));
        let Found {
            groups: owned,
            not_owned,
            left_out,
        } = found.unwrap_or_default();
        let is_empty = !self.state.has_paints();
        let list = column().min_h_full().gap(APART).px(AROUND).pb(AROUND);
        let kinds = self.state.kinds().into_iter().map(|(kind, is_used)| {
            let key = format!("kind-{}", kind.name());
            let name = words.product_type(kind);
            choice(key, name, is_used, cx)
                .on_click(cx.listener(move |desk, _, _, cx| desk.use_kind(kind, !is_used, cx)))
        });
        let kinds: Vec<_> = kinds.collect();
        let kinds = (!kinds.is_empty()).then(|| named_choices(words.get("kinds-in-use"), kinds));
        let is_searching = !self.state.shelf.query.trim().is_empty();
        let has_match = !owned.is_empty() || !not_owned.is_empty();
        let nothing = (!has_match && is_searching).then(|| {
            let clear = button("clear-search", IconName::X, words.get("clear-search"), cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.clear_search(window, cx)));
            group()
                .child(heading(words.get("no-matches")))
                .child(buttons().child(clear))
        });
        let empty = (is_empty && !is_searching).then(|| {
            group()
                .child(heading(words.get("empty-shelf")))
                .child(normal(words.get("empty-shelf-how")))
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
                note(words.with("count-shown", args))
            });
            let group = self.group(words.get("not-on-shelf"), total, shown, cx);
            groups.push(group.children(more));
        }
        let other = is_searching.then(|| {
            let button = button("add-other", IconName::Plus, words.get("add-other"), cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.describe_new(window, cx)));
            row().child(button)
        });
        list.children(kinds)
            .children(nothing)
            .children(empty)
            .children(groups)
            .children(self.left_out("all-kinds", left_out, cx))
            .children(other)
    }

    /// That a search left something out. Pressing it shows that too.
    pub(super) fn left_out(
        &self,
        id: &'static str,
        count: usize,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        (count > 0).then(|| {
            let text = self.words.count("left-out", count);
            let show = quiet_button(id, IconName::Plus, text, cx);
            row().child(show.on_click(cx.listener(|desk, _, _, cx| {
                desk.state.all_kinds = true;
                cx.notify();
            })))
        })
    }

    fn group(
        &self,
        name: String,
        count: usize,
        paints: &[&ResolvedPaint],
        cx: &mut Context<Self>,
    ) -> Div {
        let all: Vec<_> = paints.iter().map(|p| self.shelf_card(p, cx)).collect();
        let title = div()
            .flex()
            .items_baseline()
            .gap(GROUP)
            .child(heading(name))
            .child(small(count.to_string()));
        column().gap(INSIDE).child(title).child(cards(all))
    }

    fn shelf_card(&self, paint: &ResolvedPaint, cx: &mut Context<Self>) -> Div {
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
            let shown = self.words.get("add");
            button_shown_as(format!("add-{key}"), IconName::Plus, label, shown, cx)
                .on_click(cx.listener(move |desk, _, window, cx| desk.add(&id, window, cx)))
        });
        let open = paint_card(
            &self.words,
            format!("paint-{key}"),
            label,
            paint,
            is_current,
            cx,
        )
        .on_click(cx.listener(move |desk, _, _, cx| {
            // The page beside the list makes it narrower, which moves the cards.
            look::follow_focus();
            desk.open_paint(id.clone(), cx);
        }));
        // On the colour, where the texts of the card do not need the room.
        let add = add.map(|add| {
            div()
                .absolute()
                .top(APART)
                .right(APART)
                .occlude()
                .child(add)
        });
        div().relative().flex().child(open.flex_1()).children(add)
    }
}
