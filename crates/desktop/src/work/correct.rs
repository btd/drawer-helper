//! A paint gets another name, range, type or colour.

use paint_core::{
    catalogue::{ColourUsed, ResolvedPaint},
    colour::Colour,
    projects::DataError,
    shelf::{PaintChange, Updated},
};

use super::{Core, PaintId};

/// A change of a paint, and the paint as the user saw it.
#[derive(Clone, Debug)]
pub struct Correction {
    pub seen: ResolvedPaint,
    pub change: PaintChange,
}

/// The colour that was given by hand.
pub fn by_hand(paint: &ResolvedPaint) -> Option<&Colour> {
    let own = paint.measured_colour.as_ref();
    own.filter(|_| paint.colour_used == Some(ColourUsed::Measured))
}

impl Correction {
    /// Whether what it changes is not as the user saw it.
    fn is_outdated(&self, now: &ResolvedPaint) -> bool {
        let (seen, change) = (&self.seen, &self.change);
        let details = &change.details;
        (details.name.is_some() && seen.name != now.name)
            || (details.range.is_some() && seen.range != now.range)
            || (details.product_type.is_some() && seen.product_type != now.product_type)
            || (change.measured_colour.is_some() && by_hand(seen) != by_hand(now))
    }
}

impl Core {
    pub(super) fn correct(&self, correction: Correction) -> Result<Option<Updated>, DataError> {
        let id = PaintId::of(&correction.seen);
        let paints = self.shelf.paints()?;
        if id
            .find(&paints)
            .is_some_and(|now| correction.is_outdated(now))
        {
            return Ok(None);
        }
        self.shelf.update(&id.to_ref(), correction.change).map(Some)
    }
}
