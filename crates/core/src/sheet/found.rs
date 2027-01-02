//! What a photo of a printed page says: which boxes are painted, and with what.

use std::sync::Arc;

use super::find::{self, Place};
use crate::{
    catalogue::{Lookup, PaintRef, ProductType, ResolvedPaint, look_up},
    colour::{Lab, delta_e},
    measure::{ReferenceInput, TileInput},
    message::Problem,
    photo::{Area, Picture, compared_with_white, reference_photo_problem},
    shelf::{ShelfError, ShelfStore},
    swatches::PaintId,
};

/// A box that differs less than this from the paper beside it looks like it is not painted.
const LIKE_PAPER: f64 = 6.0;
/// Lighter paints can look like paper.
const LIGHT_PAINT: f64 = 85.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxState {
    Painted,
    Empty,
    /// It looks like paper, but so would its paint. The user has to say.
    Unsure,
}

#[derive(Clone, Debug)]
pub struct FoundBox {
    /// As in the list of paints if it is known, otherwise as printed in the code.
    pub paint: PaintId,
    pub known: Option<ResolvedPaint>,
    pub area: Area,
    pub state: BoxState,
}

#[derive(Clone, Debug)]
pub struct FoundSheet {
    pub primer: PaintId,
    /// Those that are painted and can show the light.
    pub primer_places: Vec<Area>,
    pub boxes: Vec<FoundBox>,
}

pub(crate) fn reference_to(paint: &PaintId) -> PaintRef {
    PaintRef {
        vendor: Some(paint.vendor.clone()),
        code: Some(paint.code.clone()),
        name: None,
    }
}

impl FoundBox {
    pub fn tile(&self) -> TileInput {
        TileInput {
            paint: Some(reference_to(&self.paint)),
            area: self.area,
            ..Default::default()
        }
    }
}

impl FoundSheet {
    pub fn references(&self) -> Vec<ReferenceInput> {
        let reference = |area: &Area| ReferenceInput {
            paint: Some(reference_to(&self.primer)),
            area: *area,
            ..Default::default()
        };
        self.primer_places.iter().map(reference).collect()
    }

    pub fn with(&self, state: BoxState) -> impl Iterator<Item = &FoundBox> {
        self.boxes.iter().filter(move |b| b.state == state)
    }

    /// Takes the answers of the user: paints to skip, and paints whose boxes are painted.
    pub(crate) fn answered(
        mut self,
        leave_out: &[PaintRef],
        painted: &[PaintRef],
        paints: &[ResolvedPaint],
    ) -> Result<Self, Problem> {
        for wanted in painted {
            let at = self.position(wanted, paints)?;
            self.boxes[at].state = BoxState::Painted;
        }
        let skipped = leave_out.iter().map(|wanted| self.position(wanted, paints));
        let skipped = skipped.collect::<Result<Vec<_>, _>>()?;
        let mut at = 0;
        self.boxes.retain(|_| {
            at += 1;
            !skipped.contains(&(at - 1))
        });
        Ok(self)
    }

    fn position(&self, wanted: &PaintRef, paints: &[ResolvedPaint]) -> Result<usize, Problem> {
        let known = match look_up(paints, wanted) {
            Lookup::One(paint) => Some(PaintId::of(paint)),
            _ => None,
        };
        let is_wanted = |own: &FoundBox| match &known {
            Some(known) => own.paint == *known,
            None => wanted.code.as_deref().is_some_and(|code| {
                let vendor = wanted.vendor.as_deref();
                own.paint.code.eq_ignore_ascii_case(code)
                    && vendor.is_none_or(|v| own.paint.vendor.eq_ignore_ascii_case(v))
            }),
        };
        let position = self.boxes.iter().position(is_wanted);
        position.ok_or_else(|| Problem::Call(format!("{wanted} is not on the sheet in the photo")))
    }
}

impl ShelfStore {
    /// Searches a photo for a printed page. Says nothing about the colours.
    pub fn find_sheet(&self, picture: &Arc<Picture>) -> Result<FoundSheet, ShelfError> {
        find_sheet(picture, &self.paints()?).map_err(ShelfError::Request)
    }
}

pub(crate) fn find_sheet(
    picture: &Picture,
    paints: &[ResolvedPaint],
) -> Result<FoundSheet, Problem> {
    let page = find::find(&picture.image).map_err(Problem::Sheet)?;
    let known = |id: &PaintId| match look_up(paints, &reference_to(id)) {
        Lookup::One(paint) => Some(paint.clone()),
        _ => None,
    };
    let shows_light = |place: &&Place| {
        let sample = picture.sample(&place.area);
        sample.is_ok_and(|s| reference_photo_problem(&s).is_none())
            && !looks_like_paper(picture, place)
    };
    let places = page.primer_places.iter().filter(shows_light);
    let boxes = page.boxes.iter().map(|(printed, place)| {
        let known = known(printed);
        let state = if !looks_like_paper(picture, place) {
            BoxState::Painted
        } else if known.as_ref().is_none_or(can_look_like_paper) {
            BoxState::Unsure
        } else {
            BoxState::Empty
        };
        FoundBox {
            paint: known.as_ref().map_or_else(|| printed.clone(), PaintId::of),
            known,
            area: place.area,
            state,
        }
    });
    Ok(FoundSheet {
        primer: known(&page.primer).map_or_else(|| page.primer.clone(), |p| PaintId::of(&p)),
        primer_places: places.map(|p| p.area).collect(),
        boxes: boxes.collect(),
    })
}

fn can_look_like_paper(paint: &ResolvedPaint) -> bool {
    let is_clear = matches!(
        paint.product_type,
        ProductType::Wash
            | ProductType::Ink
            | ProductType::Varnish
            | ProductType::Effect
            | ProductType::Speedpaint
    );
    is_clear || paint.lab().is_none_or(|colour| colour.l >= LIGHT_PAINT)
}

fn looks_like_paper(picture: &Picture, place: &Place) -> bool {
    let values = |area: &Area| picture.sample(area).ok().map(|sample| sample.raw);
    let Some(own) = values(&place.area) else {
        return false;
    };
    let white = Lab::new(100.0, 0.0, 0.0);
    let differs = |own, paper| delta_e(compared_with_white(own, paper), white) > LIKE_PAPER;
    let paper: Vec<_> = place.beside.iter().filter_map(values).collect();
    let paper = match paper[..] {
        [] => return false,
        [only] => only,
        [left, right, ..] => {
            let is_left_darker = left[1] < right[1];
            let (dark, bright) = if is_left_darker {
                (left, right)
            } else {
                (right, left)
            };
            // Paint that went over the edge, not a slope of the light.
            if differs(dark, bright) {
                bright
            } else {
                std::array::from_fn(|i| (left[i] + right[i]) / 2.0)
            }
        }
    };
    !differs(own, paper)
}
