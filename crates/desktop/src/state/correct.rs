//! What is corrected about a paint.

use paint_core::{
    catalogue::{ProductType, ResolvedPaint},
    colour::{Colour, screen_hex},
    message::Missing,
    shelf::{Details, PaintChange, Updated},
};

use super::{FormProblem, Said, Side, State};
use crate::work::{Correction, Outcome, PaintId, by_hand};

/// A typed colour code, also without its first character. `None` if it is none.
pub fn read_code(text: &str) -> Option<Colour> {
    let text = format!("#{}", text.trim().trim_start_matches('#'));
    Colour::parse(&text.into()).ok()
}

/// The texts and the type as they are in the form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaintForm {
    pub name: String,
    pub range: String,
    pub kind: ProductType,
    /// The code of the colour that was given by hand.
    pub colour: String,
}

impl PaintForm {
    pub fn of(paint: &ResolvedPaint) -> Self {
        Self {
            name: paint.name.clone(),
            range: paint.range.clone().unwrap_or_default(),
            kind: paint.product_type,
            colour: by_hand(paint)
                .map(|c| screen_hex(c.lab()))
                .unwrap_or_default(),
        }
    }

    /// What differs from the paint, if anything.
    pub fn correction(&self, seen: &ResolvedPaint) -> Result<Option<Correction>, FormProblem> {
        let before = Self::of(seen);
        let changed = |new: &str, old: &str| (new.trim() != old).then(|| new.trim().to_owned());
        if self.name.trim().is_empty() {
            return Err(FormProblem::Missing(vec![Missing::Name]));
        }
        let measured_colour = match changed(&self.colour, &before.colour) {
            None => None,
            Some(text) if text.is_empty() => Some(None),
            Some(text) => Some(Some(read_code(&text).ok_or(FormProblem::InvalidColour)?)),
        };
        let change = PaintChange {
            measured_colour,
            details: Details {
                name: changed(&self.name, &before.name),
                range: changed(&self.range, &before.range),
                product_type: (self.kind != before.kind).then_some(self.kind),
                ..Default::default()
            },
            ..Default::default()
        };
        let seen = seen.clone();
        Ok((change != PaintChange::default()).then_some(Correction { seen, change }))
    }
}

/// Gives a paint back what a correction changed.
fn back(updated: &Updated) -> Correction {
    let (before, after) = (&updated.before, &updated.after);
    let differs = |is_other: bool, value: String| is_other.then_some(value);
    Correction {
        seen: after.clone(),
        change: PaintChange {
            measured_colour: (by_hand(before) != by_hand(after)).then(|| by_hand(before).cloned()),
            details: Details {
                name: differs(before.name != after.name, before.name.clone()),
                range: differs(
                    before.range != after.range,
                    before.range.clone().unwrap_or_default(),
                ),
                product_type: (before.product_type != after.product_type)
                    .then_some(before.product_type),
                ..Default::default()
            },
            ..Default::default()
        },
    }
}

impl State {
    /// Opens the form for the opened paint. Returns what to fill it with.
    pub fn start_correcting(&mut self) -> Option<PaintForm> {
        let paint = self.opened_paint()?.clone();
        let form = PaintForm::of(&paint);
        self.shelf.side = Some(Side::Correct(PaintId::of(&paint), None));
        self.shelf.seen = Some(Box::new(paint));
        self.shelf.said = None;
        Some(form)
    }

    pub fn stop_correcting(&mut self) {
        if let Some(Side::Correct(paint, _)) = &self.shelf.side {
            self.shelf.side = Some(Side::Paint(paint.clone()));
            self.shelf.seen = None;
        }
    }

    pub fn correction_problem(&mut self, new: Option<FormProblem>) {
        if let Some(Side::Correct(_, problem)) = &mut self.shelf.side {
            *problem = new;
        }
    }

    /// What to save now, if anything changed. Otherwise the form is closed, or says what is wrong.
    pub fn correct(&mut self, form: &PaintForm) -> Option<Correction> {
        let seen = self.shelf.seen.as_ref()?;
        if self.shelf.is_saving {
            return None;
        }
        match form.correction(seen) {
            Ok(Some(correction)) => {
                self.correction_problem(None);
                self.shelf.is_saving = true;
                self.shelf.takes_back = false;
                Some(correction)
            }
            Ok(None) => {
                self.stop_correcting();
                None
            }
            Err(problem) => {
                self.correction_problem(Some(problem));
                None
            }
        }
    }

    /// Takes the last correction back.
    pub fn undo_correction(&mut self) -> Option<Correction> {
        let Some(Said::Corrected(updated)) = &self.shelf.said else {
            return None;
        };
        if self.shelf.is_saving {
            return None;
        }
        let correction = back(updated);
        self.shelf.is_saving = true;
        self.shelf.takes_back = true;
        Some(correction)
    }

    pub fn paint_corrected(&mut self, outcome: Outcome<Option<Box<Updated>>>) {
        let takes_back = std::mem::take(&mut self.shelf.takes_back);
        let updated = match outcome {
            Ok(updated) => updated,
            Err(error) => return self.not_saved(error),
        };
        self.saved();
        match updated {
            Some(updated) if takes_back => {
                self.shelf.said = Some(Said::CorrectionUndone(updated.after.label()));
            }
            Some(updated) => {
                self.stop_correcting();
                self.shelf.said = Some(Said::Corrected(updated));
            }
            None if takes_back => {
                if let Some(Said::Corrected(updated)) = &self.shelf.said {
                    let name = self.paint(&PaintId::of(&updated.after));
                    let name = name.map_or_else(|| updated.after.label(), ResolvedPaint::label);
                    self.shelf.said = Some(Said::CorrectionStays(name));
                }
            }
            None => {
                if let Some(now) = self.opened_paint().cloned() {
                    self.correction_problem(Some(FormProblem::Changed(now.label())));
                    self.shelf.seen = Some(Box::new(now));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use paint_core::{catalogue::built_in, shelf::Shelf};

    use super::*;

    fn blue() -> ResolvedPaint {
        let paints = Shelf::default().resolve(built_in());
        let mut paints = paints.into_iter();
        paints.find(|p| p.is_same("Vallejo", "72.021")).unwrap()
    }

    #[test]
    fn only_what_differs_is_changed() {
        let paint = blue();
        let mut form = PaintForm::of(&paint);
        assert_eq!(form.colour, "", "the colour of the chart is not by hand");
        assert!(form.correction(&paint).unwrap().is_none());
        form.name = " Magic Blue ".into();
        assert!(form.correction(&paint).unwrap().is_none());
        form.range = "Game Color New".into();
        let change = form.correction(&paint).unwrap().unwrap().change;
        let range = Details {
            range: Some("Game Color New".into()),
            ..Default::default()
        };
        assert_eq!(change.details, range);
        assert_eq!((change.owned, change.measured_colour), (None, None));
    }

    #[test]
    fn a_colour_by_hand_is_given_changed_and_removed() {
        let mut paint = blue();
        let mut form = PaintForm::of(&paint);
        form.colour = "2A5FB0".into();
        let change = form.correction(&paint).unwrap().unwrap().change;
        let colour = change.measured_colour.unwrap().unwrap();
        assert_eq!(screen_hex(colour.lab()), "#2A5FB0");
        paint.measured_colour = Some(colour);
        paint.colour_used = Some(paint_core::catalogue::ColourUsed::Measured);
        let mut form = PaintForm::of(&paint);
        assert_eq!(form.colour, "#2A5FB0");
        form.colour = "  ".into();
        let change = form.correction(&paint).unwrap().unwrap().change;
        assert_eq!(change.measured_colour, Some(None));
        form.colour = "blue".into();
        assert_eq!(
            form.correction(&paint).unwrap_err(),
            FormProblem::InvalidColour
        );
    }

    #[test]
    fn taking_back_gives_only_the_former_parts() {
        let before = blue();
        let mut after = before.clone();
        after.name = "Other".into();
        let correction = back(&Updated {
            before,
            after: after.clone(),
            also_changed: 0,
        });
        assert_eq!(correction.seen, after);
        let name = Details {
            name: Some("Magic Blue".into()),
            ..Default::default()
        };
        assert_eq!(correction.change.details, name);
        assert_eq!(correction.change.measured_colour, None);
    }
}
