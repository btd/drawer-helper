//! Draws and saves a swatch sheet.

use std::{path::PathBuf, sync::Arc};

use image::{DynamicImage, RgbImage};
use paint_core::{
    catalogue::ResolvedPaint,
    message::Problem,
    projects::{DataError, ProjectMix},
    sheet::{self, SheetRequest, SwatchSheet},
};

use super::{Core, PaintId, Told};
use crate::state::{ForSheet, WantedMix, Wish, parts_of_mix};

impl Core {
    pub(super) fn for_sheet(&self, paints: &[ResolvedPaint]) -> ForSheet {
        // Projects and swatches that cannot be read are told in their own place.
        let worth = self.projects.worth_a_swatch(paints).unwrap_or_default();
        let (primers, proposed) = self.shelf.sheet_primers().unwrap_or_default();
        let mixes = self.projects.mixes(paints).unwrap_or_default();
        let wanted = |mix: &ProjectMix| WantedMix {
            parts: parts_of_mix(&mix.ingredients),
            colour: mix.predicted,
            is_measured: mix.measured,
        };
        ForSheet {
            mixes: mixes.iter().map(wanted).collect(),
            worth: worth.iter().map(|w| PaintId::of(&w.paint)).collect(),
            primers: primers.iter().map(PaintId::of).collect(),
            proposed: proposed.as_ref().map(PaintId::of),
        }
    }

    fn sheet(&self, wish: Wish) -> Result<SwatchSheet, DataError> {
        // Without paints, the core would take those that are worth a swatch.
        if wish.paints.is_empty() {
            let paints = self.shelf.paints()?;
            let primer = paint_core::advice::find_paint(&paints, &wish.primer.to_ref());
            let primer = primer.map_err(|e| DataError::Request(Problem::Call(e)))?;
            return Ok(SwatchSheet {
                primer: primer.clone(),
                paints: Vec::new(),
                note: wish.note,
            });
        }
        let request = SheetRequest {
            paints: wish.paints.iter().map(PaintId::to_ref).collect(),
            primer: Some(wish.primer.to_ref()),
            note: Some(wish.note),
        };
        self.shelf.sheet(&request, &self.projects)
    }

    fn sheet_pages(&self, wish: Wish) -> Result<Vec<RgbImage>, DataError> {
        let own = self.sheet(wish)?;
        let pages = (0..own.pages()).map(|page| {
            let page = own.page(page);
            let page = page.map_err(|e| DataError::Request(Problem::Call(e.to_string())))?;
            let page = sheet::preview(&page, sheet::PREVIEW);
            Ok(DynamicImage::ImageLuma8(page).into_rgb8())
        });
        pages.collect()
    }

    pub(super) fn draw_sheet(&self, number: u64, wish: Wish) {
        let pages = self.sheet_pages(wish).map_err(Arc::new);
        self.answers.send(Told::SheetDrawn(number, pages));
    }

    pub(super) fn save_sheet(&self, wish: Wish) {
        let saved: Result<PathBuf, _> = self.sheet(wish).and_then(|s| self.shelf.save_sheet(&s));
        self.answers.send(Told::SheetSaved(saved.map_err(Arc::new)));
    }
}
