//! A swatch sheet that is put together.

use std::{path::PathBuf, sync::Arc};

use paint_core::{catalogue::ResolvedPaint, colour::Lab, projects::DataError};

use super::{Part, State};
use crate::work::{Outcome, PaintId};

/// A mix that an open step of a project uses.
#[derive(Clone, Debug, PartialEq)]
pub struct WantedMix {
    pub parts: Vec<Part>,
    pub colour: Lab,
    pub is_measured: bool,
}

/// What can be on a sheet, as the core says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ForSheet {
    /// The few paints for which a swatch makes the plans better.
    pub worth: Vec<PaintId>,
    /// Those that can show the light.
    pub primers: Vec<PaintId>,
    /// The one to use unless the user says something else.
    pub proposed: Option<PaintId>,
    pub mixes: Vec<WantedMix>,
}

/// What is printed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wish {
    pub primer: PaintId,
    pub paints: Vec<PaintId>,
    pub note: String,
}

/// Stays while the app runs.
#[derive(Debug, Default)]
pub struct SheetView {
    /// Those worth a swatch until the user chooses.
    chosen: Option<Vec<PaintId>>,
    primer: Option<PaintId>,
    /// The page that is shown large.
    pub page: usize,
    asked: Option<(u64, Wish)>,
    number: u64,
    is_drawn: bool,
    pub is_saving: bool,
    pub saved: Option<PathBuf>,
    pub problem: Option<Arc<DataError>>,
}

impl SheetView {
    pub fn is_waiting(&self) -> bool {
        self.is_saving || (self.asked.is_some() && !self.is_drawn)
    }

    /// The number for asking for these pages, if they are not asked for yet.
    pub fn ask(&mut self, wish: &Wish) -> Option<u64> {
        if self.asked.as_ref().is_some_and(|(_, own)| own == wish) {
            return None;
        }
        self.number += 1;
        self.asked = Some((self.number, wish.clone()));
        self.is_drawn = false;
        self.saved = None;
        self.problem = None;
        Some(self.number)
    }

    /// Nothing can be drawn now.
    pub fn forget(&mut self) {
        self.asked = None;
    }

    /// Whether these are the pages that were asked for last.
    pub fn drawn(&mut self, number: u64, outcome: Result<usize, Arc<DataError>>) -> bool {
        if self.asked.as_ref().is_none_or(|(own, _)| *own != number) {
            return false;
        }
        self.is_drawn = true;
        match outcome {
            Ok(pages) => self.page = self.page.min(pages.saturating_sub(1)),
            Err(error) => self.problem = Some(error),
        }
        true
    }

    /// What to save, if it can be saved now.
    pub fn save(&mut self) -> Option<Wish> {
        let (_, wish) = self.asked.as_ref()?;
        if self.is_saving || wish.paints.is_empty() {
            return None;
        }
        self.is_saving = true;
        self.saved = None;
        self.problem = None;
        Some(wish.clone())
    }

    pub fn saved(&mut self, outcome: Outcome<PathBuf>) {
        self.is_saving = false;
        match outcome {
            Ok(file) => self.saved = Some(file),
            Err(error) => self.problem = Some(error),
        }
    }
}

impl State {
    /// The paint for the light. `None` if there is none, or if the user has to choose.
    pub fn sheet_primer(&self) -> Option<&PaintId> {
        let can = &self.shelf.for_sheet;
        let own = self.sheet.primer.as_ref();
        own.filter(|p| can.primers.contains(p))
            .or(can.proposed.as_ref())
    }

    pub fn choose_sheet_primer(&mut self, paint: PaintId) {
        self.sheet.primer = Some(paint);
    }

    /// Whether the paint can have a box.
    fn fits_sheet(&self, paint: &ResolvedPaint) -> bool {
        paint.owned && paint.in_use && self.sheet_primer() != Some(&PaintId::of(paint))
    }

    /// The paints with a box, in their order on the sheet.
    pub fn on_sheet(&self) -> Vec<PaintId> {
        let chosen = self.sheet.chosen.as_ref();
        let chosen = chosen.unwrap_or(&self.shelf.for_sheet.worth);
        let fits = |id: &&PaintId| self.paint(id).is_some_and(|p| self.fits_sheet(p));
        chosen.iter().filter(fits).cloned().collect()
    }

    /// Takes the paint out if it has a box already.
    pub fn toggle_on_sheet(&mut self, paint: &PaintId) {
        let mut chosen = self.on_sheet();
        if let Some(at) = chosen.iter().position(|p| p == paint) {
            chosen.remove(at);
        } else {
            chosen.push(paint.clone());
        }
        self.sheet.chosen = Some(chosen);
    }

    /// Those that are worth a swatch, and the others, first those whose real colour is not known.
    pub fn for_sheet(&self) -> [Vec<&ResolvedPaint>; 2] {
        let Some(Ok(paints)) = &self.shelf.paints else {
            return Default::default();
        };
        let worth = &self.shelf.for_sheet.worth;
        let first = worth.iter().filter_map(|id| self.paint(id));
        let first: Vec<_> = first.filter(|p| self.fits_sheet(p)).collect();
        let others = paints.iter().filter(|p| self.fits_sheet(p));
        let mut others: Vec<_> = others
            .filter(|p| !worth.contains(&PaintId::of(p)))
            .collect();
        others.sort_by_key(|p| {
            let is_known = p.measured_colour.is_some() || p.colour_used.is_none();
            (is_known, &p.code, &p.vendor)
        });
        [first, others]
    }
}
