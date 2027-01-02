//! A sheet to print: on one side the paints to choose, on the other the page.

use gpui_kit::{AnyElement, Context, Div, ObjectFit, Window, div, img, prelude::*};
use paint_core::catalogue::ResolvedPaint;

use super::{buttons, cards, column, done, group, page, row, shortened, warning};
use crate::{
    Desk,
    icons::IconName,
    look::{
        self,
        colours::{MixCard, Picture, mix_card, paint_tick_card, preview, preview_row},
        elements::{
            button, choice, heading, main_button, named_choices, normal, note, picture_panel,
            quiet_button, scrolled_panel, small, work_picture,
        },
        foundation::*,
    },
    printing::SAVE,
    work::PaintId,
};

impl Desk {
    pub(crate) fn sheet_page(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        if self.state.shelf.paints.is_none() {
            let loading = note(self.words.get("loading"));
            return page().child(loading).into_any_element();
        }
        if self.state.shelf.for_sheet.primers.is_empty() {
            let content = self.no_primer(cx);
            return super::one_panel("sheet-paints", &self.sheet_list, content).into_any_element();
        }
        let list = scrolled_panel("sheet-paints", &self.sheet_list, self.sheet_paints(cx));
        let shown = self.sheet_preview(cx);
        if window.viewport_size().width >= WIDE {
            let both = page().child(list.flex_1()).child(shown.flex_1().h_full());
            return both.into_any_element();
        }
        let shown = shown.flex_none().h(window.viewport_size().height * 0.42);
        let both = page().flex_col().child(shown).child(list.flex_1());
        both.into_any_element()
    }

    fn no_primer(&self, cx: &mut Context<Self>) -> Div {
        let add = button(
            "add-primer",
            IconName::Plus,
            self.words.get("add-a-paint"),
            cx,
        )
        .on_click(cx.listener(|desk, _, window, cx| desk.find(window, cx)));
        column()
            .gap(AROUND)
            .child(normal(self.words.get("sheet-no-primer")))
            .child(row().child(add))
    }

    fn sheet_paints(&self, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let [worth, others] = self.state.for_sheet();
        let on_sheet = self.state.on_sheet();
        let for_mixes = self.state.on_sheet_for_mixes();
        let has_mixes = !self.state.mixes_on_sheet().is_empty();
        let mut part = |key: &str, paints: &[&ResolvedPaint]| {
            (!paints.is_empty()).then(|| {
                let ids: Vec<_> = paints.iter().map(|p| PaintId::of(p)).collect();
                let has_reasons = ids.iter().any(|id| for_mixes.contains(id));
                let all = paints.iter().zip(&ids).map(|(paint, id)| {
                    let reason = for_mixes.contains(id).then(|| words.get("for-the-mix"));
                    // The others keep the space, so that all are of one size.
                    let reason = reason.or(has_reasons.then(String::new));
                    self.sheet_paint(paint, on_sheet.contains(id), reason, cx)
                });
                let all: Vec<_> = all.collect();
                column()
                    .gap(INSIDE)
                    .child(heading(words.get(key)))
                    .child(cards(all))
            })
        };
        let parts = [part("sheet-worth", &worth), part("sheet-others", &others)];
        column()
            .gap(APART)
            .child(self.sheet_primers(cx))
            .child(self.sheet_result(has_mixes || !on_sheet.is_empty(), cx))
            .children(parts.into_iter().flatten())
            .children(self.sheet_mixes(cx))
    }

    fn sheet_mixes(&self, cx: &mut Context<Self>) -> Option<Div> {
        let words = &self.words;
        let mixes = &self.state.shelf.for_sheet.mixes;
        let on_sheet = self.state.mixes_on_sheet();
        let has_measured = mixes.iter().any(|m| m.is_measured);
        let lines = mixes.iter().map(|m| m.parts.len()).max()? + usize::from(has_measured);
        let all = mixes.iter().enumerate().map(|(at, mix)| {
            let parts = mix.parts.clone();
            let shown = MixCard {
                colour: mix.colour,
                parts: parts.iter().map(|p| self.part_in_drops(p)).collect(),
                about: mix.is_measured.then(|| words.get("measured-already")),
                lines,
            };
            let is_on = on_sheet.contains(&parts);
            let card = mix_card(words, format!("box-mix-{at}"), shown, Some(is_on), cx);
            let card = card.on_click(cx.listener(move |desk, _, window, cx| {
                desk.toggle_mix_on_sheet(&parts, window, cx);
            }));
            div().flex().child(card.flex_1())
        });
        let all: Vec<_> = all.collect();
        let part = column()
            .gap(INSIDE)
            .child(heading(words.get("project-mixes")));
        Some(part.child(cards(all)))
    }

    fn sheet_primers(&self, cx: &mut Context<Self>) -> Div {
        let chosen = self.state.sheet_primer().cloned();
        let all = self.state.shelf.for_sheet.primers.iter();
        let all: Vec<_> = all.filter_map(|id| self.state.paint(id)).collect();
        let title = self.words.get("sheet-primer");
        if let [only] = all[..] {
            let shown = look::colours::paint(&self.words, only, None);
            return group().child(note(title)).child(shown);
        }
        let values = all.into_iter().map(|paint| {
            let id = PaintId::of(paint);
            let key = format!("primer-{}-{}", paint.vendor, paint.code);
            let name = format!("{} {}", paint.name, paint.code);
            choice(key, name, chosen.as_ref() == Some(&id), cx).on_click(cx.listener(
                move |desk, _, window, cx| desk.choose_sheet_primer(id.clone(), window, cx),
            ))
        });
        let values: Vec<_> = values.collect();
        group().child(named_choices(title, values))
    }

    /// The button, and what came of it.
    fn sheet_result(&self, has_paints: bool, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let sheet = &self.state.sheet;
        let can_save = has_paints && self.state.sheet_primer().is_some();
        let save = can_save.then(|| {
            let save = main_button(SAVE, IconName::Save, words.get("save-pdf"), cx)
                .on_click(cx.listener(|desk, _, _, cx| desk.save_sheet(cx)));
            row().child(save)
        });
        let hint = (!can_save).then(|| {
            let key = if has_paints {
                "sheet-which-primer"
            } else {
                "sheet-choose"
            };
            normal(words.get(key))
        });
        let problem = sheet.problem.as_ref();
        let problem = problem.map(|e| warning(words.data_error(e), vec![]));
        let saved = self.saved_sheet().map(|file| {
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            let args = [("file", shortened(&name).into())];
            let shown = file.clone();
            let open = quiet_button("open-sheet", IconName::ExternalLink, words.get("open"), cx)
                .on_click(cx.listener(move |desk, _, _, cx| {
                    let open = desk.system.open_file.clone();
                    open(&file, cx);
                }));
            let show = quiet_button(
                "show-sheet",
                IconName::Folder,
                words.get("show-in-folder"),
                cx,
            )
            .on_click(cx.listener(move |desk, _, _, cx| {
                let show = desk.system.show_file.clone();
                show(&shown, cx);
            }));
            done(words.with("sheet-saved", args), vec![open, show])
        });
        group()
            .children(save)
            .children(hint)
            .children(problem)
            .children(saved)
    }

    fn sheet_paint(
        &self,
        paint: &ResolvedPaint,
        is_on: bool,
        reason: Option<String>,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = PaintId::of(paint);
        let origin = self.words.origin(paint);
        let card = paint_tick_card(
            &self.words,
            format!("box-{}-{}", paint.vendor, paint.code),
            format!("{} {}. {origin}", paint.name, paint.code),
            paint,
            is_on,
            reason,
            cx,
        )
        .on_click(cx.listener(move |desk, _, window, cx| desk.toggle_on_sheet(&id, window, cx)));
        div().flex().child(card.flex_1())
    }

    fn sheet_preview(&self, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let current = self.state.sheet.page;
        let pages = self.shown_sheet();
        let of = |page: usize| {
            let args = [("page", (page + 1).into()), ("pages", pages.len().into())];
            words.with("sheet-page", args)
        };
        let Some(image) = pages.get(current) else {
            return picture_panel();
        };
        let image = img(image.clone()).absolute().inset_0().size_full();
        let large = work_picture("sheet-page", of(current), cx)
            .relative()
            .child(image.object_fit(ObjectFit::Contain));
        let has_more = pages.len() > 1;
        let small_ones = has_more.then(|| {
            let all = pages.iter().enumerate().map(|(page, image)| {
                let picture = Picture::Shown(image.clone());
                let id = format!("sheet-page-{page}");
                preview(id, of(page), picture, page == current, cx).on_click(cx.listener(
                    move |desk, _, _, cx| {
                        desk.state.sheet.page = page;
                        cx.notify();
                    },
                ))
            });
            let all = all.collect();
            preview_row(&self.sheet_previews, words.get("sheet-pages"), all)
        });
        let count = has_more.then(|| buttons().child(small(of(current))));
        picture_panel()
            .p(INSIDE)
            .gap(GROUP)
            .child(large)
            .children(count)
            .children(small_ones)
    }
}
