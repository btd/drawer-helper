//! What the user does to get a swatch sheet.

use std::{path::PathBuf, sync::Arc};

use gpui_kit::{Context, RenderImage, Window, point, px};
use image::RgbImage;

use crate::{
    Desk, look, on_screen,
    state::{Part, Place, Wish},
    work::{Ask, Outcome, PaintId},
};

pub(crate) const SAVE: &str = "save-sheet";

impl Desk {
    pub fn open_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sheet_list.set_offset(point(px(0.0), px(0.0)));
        look::focus_of(&SAVE.into(), cx).focus(window, cx);
        self.go(Place::Sheet, window, cx);
    }

    /// Asks for the pages again if something on them changed.
    pub(crate) fn follow_sheet(&mut self) {
        if self.state.place != Place::Sheet {
            return;
        }
        let Some(primer) = self.state.sheet_primer().cloned() else {
            self.state.sheet.forget();
            return;
        };
        let mixes = self.state.mixes_on_sheet();
        let note = if mixes.is_empty() {
            "sheet-note"
        } else {
            "sheet-note-with-mixes"
        };
        let wish = Wish {
            primer,
            paints: self.state.on_sheet(),
            mixes,
            note: self.words.get(note),
        };
        if let Some(number) = self.state.sheet.ask(&wish) {
            self.work.ask(Ask::DrawSheet(number, wish));
        }
    }

    pub(crate) fn sheet_drawn(
        &mut self,
        number: u64,
        outcome: Outcome<Vec<RgbImage>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let count = outcome.as_ref().map(Vec::len).map_err(Arc::clone);
        if !self.state.sheet.drawn(number, count) {
            return;
        }
        let new = outcome.unwrap_or_default();
        let new = new.iter().map(|page| Arc::new(on_screen(page))).collect();
        for old in std::mem::replace(&mut self.sheet_pages, new) {
            cx.drop_image(old, Some(window));
        }
    }

    /// The pages as they are on screen.
    pub fn shown_sheet(&self) -> &[Arc<RenderImage>] {
        &self.sheet_pages
    }

    pub(crate) fn toggle_on_sheet(
        &mut self,
        paint: &PaintId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.state.toggle_on_sheet(paint);
        self.shown_changed(window, cx);
    }

    pub(crate) fn toggle_mix_on_sheet(
        &mut self,
        mix: &[Part],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.state.toggle_mix_on_sheet(mix);
        self.shown_changed(window, cx);
    }

    pub(crate) fn choose_sheet_primer(
        &mut self,
        paint: PaintId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.state.choose_sheet_primer(paint);
        self.shown_changed(window, cx);
    }

    pub(crate) fn save_sheet(&mut self, cx: &mut Context<Self>) {
        if let Some(wish) = self.state.sheet.save() {
            self.work.ask(Ask::SaveSheet(wish));
            cx.notify();
        }
    }

    /// The system does not know the folder that the program was started in.
    pub(crate) fn saved_sheet(&self) -> Option<PathBuf> {
        let file = self.state.sheet.saved.as_ref()?;
        Some(std::path::absolute(file).unwrap_or_else(|_| file.clone()))
    }
}
