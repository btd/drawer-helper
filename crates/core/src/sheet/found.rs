//! What a photo of a printed page says: which boxes are painted, and with what.

use std::sync::Arc;

use super::{
    Content,
    find::{self, Place},
};
use crate::{
    advice::{Ingredient, drops_of, predict},
    catalogue::{Lookup, PaintRef, ProductType, ResolvedPaint, look_up},
    colour::{Lab, delta_e},
    measure::{BoxRef, ReferenceInput, TileInput, as_written, read_mix},
    message::Problem,
    mixer::KubelkaMunk,
    photo::{Area, Picture, compared_with_white, reference_photo_problem},
    project::OwnIngredient,
    shelf::{ShelfError, ShelfStore},
    swatches::{PaintId, Part, mix_key},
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
    /// Paints are as in the list of paints if they are known, otherwise as printed in the code.
    pub content: Content,
    /// Those of its paints that are known.
    pub known: Vec<ResolvedPaint>,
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
    /// `None` for a mix.
    pub fn paint(&self) -> Option<&PaintId> {
        match &self.content {
            Content::Paint(paint) => Some(paint),
            Content::Mix(_) => None,
        }
    }

    /// Empty for a paint.
    pub fn mix(&self) -> &[Part] {
        match &self.content {
            Content::Paint(_) => &[],
            Content::Mix(parts) => parts,
        }
    }

    pub fn known(&self, vendor: &str, code: &str) -> Option<&ResolvedPaint> {
        self.known.iter().find(|p| p.is_same(vendor, code))
    }

    /// Such as "Vallejo 72.051 Black", or a mix with its drops.
    pub fn name(&self) -> String {
        let unknown = |vendor: &str, code: &str| format!("{vendor} {code} (not known)");
        match &self.content {
            Content::Paint(PaintId { vendor, code }) => self
                .known(vendor, code)
                .map_or_else(|| unknown(vendor, code), ResolvedPaint::label),
            Content::Mix(parts) => {
                let part = |p: &Part| {
                    let known = self.known(&p.vendor, &p.code);
                    let name = known.map(|known| known.name.clone());
                    let name = name.unwrap_or_else(|| unknown(&p.vendor, &p.code));
                    drops_of(p.drops.into(), &name)
                };
                parts.iter().map(part).collect::<Vec<_>>().join(" + ")
            }
        }
    }

    pub fn tile(&self) -> TileInput {
        let ingredient = |p: &Part| OwnIngredient {
            paint: PaintRef {
                vendor: Some(p.vendor.clone()),
                code: Some(p.code.clone()),
                name: None,
            },
            drops: p.drops.into(),
        };
        TileInput {
            paint: self.paint().map(reference_to),
            mix: self.mix().iter().map(ingredient).collect(),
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

    /// Takes the answers of the user: boxes to skip, and boxes that are painted.
    pub(crate) fn answered(
        mut self,
        leave_out: &[BoxRef],
        painted: &[BoxRef],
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

    fn position(&self, wanted: &BoxRef, paints: &[ResolvedPaint]) -> Result<usize, Problem> {
        match wanted {
            BoxRef::Paint(paint) => self.position_of_paint(paint, paints),
            BoxRef::Mix(mix) => self.position_of_mix(mix, paints),
        }
    }

    fn position_of_mix(
        &self,
        wanted: &[OwnIngredient],
        paints: &[ResolvedPaint],
    ) -> Result<usize, Problem> {
        let name = as_written(wanted);
        let mix =
            read_mix(wanted, paints).map_err(|(e, _)| Problem::Call(format!("{name}: {e}")))?;
        let key = mix_key(&mix.iter().map(Part::of).collect::<Vec<_>>());
        let position = self.boxes.iter().position(|own| mix_key(own.mix()) == key);
        position.ok_or_else(|| Problem::Call(format!("{name} is not on the sheet in the photo")))
    }

    fn position_of_paint(
        &self,
        wanted: &PaintRef,
        paints: &[ResolvedPaint],
    ) -> Result<usize, Problem> {
        let known = match look_up(paints, wanted) {
            Lookup::One(paint) => Some(PaintId::of(paint)),
            _ => None,
        };
        let is_wanted = |own: &PaintId| match &known {
            Some(known) => own == known,
            None => wanted.code.as_deref().is_some_and(|code| {
                let vendor = wanted.vendor.as_deref();
                own.code.eq_ignore_ascii_case(code)
                    && vendor.is_none_or(|v| own.vendor.eq_ignore_ascii_case(v))
            }),
        };
        let mut boxes = self.boxes.iter();
        let position = boxes.position(|own| own.paint().is_some_and(is_wanted));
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
        let (content, known, can_look_like_paper) = match printed {
            Content::Paint(paint) => {
                let known = known(paint);
                let as_listed = known.as_ref().map_or_else(|| paint.clone(), PaintId::of);
                let is_light = known.as_ref().is_none_or(can_look_like_paper);
                let known = known.into_iter().collect();
                (Content::Paint(as_listed), known, is_light)
            }
            Content::Mix(parts) => read_printed(parts, known),
        };
        let state = if !looks_like_paper(picture, place) {
            BoxState::Painted
        } else if can_look_like_paper {
            BoxState::Unsure
        } else {
            BoxState::Empty
        };
        FoundBox {
            content,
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

/// A printed mix with its known paints, and whether it can look like paper.
fn read_printed(
    parts: &[Part],
    known: impl Fn(&PaintId) -> Option<ResolvedPaint>,
) -> (Content, Vec<ResolvedPaint>, bool) {
    let mut parts = parts.to_vec();
    let mut ingredients = Vec::new();
    for part in &mut parts {
        let printed = PaintId {
            vendor: part.vendor.clone(),
            code: part.code.clone(),
        };
        if let Some(paint) = known(&printed) {
            let drops = part.drops;
            let ingredient = Ingredient { paint, drops };
            *part = Part::of(&ingredient);
            ingredients.push(ingredient);
        }
    }
    let colour = (ingredients.len() == parts.len())
        .then(|| predict(&KubelkaMunk, &ingredients))
        .flatten();
    let is_light = colour.is_none_or(|colour| colour.l >= LIGHT_PAINT);
    let known = ingredients.into_iter().map(|i| i.paint).collect();
    (Content::Mix(parts), known, is_light)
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
