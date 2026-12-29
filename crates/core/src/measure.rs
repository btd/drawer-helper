//! Measures the paint tiles of a photo with a neutral reference. Saves nothing.

use std::path::PathBuf;

use serde::Serialize;

use crate::{
    catalogue::{Lookup, PaintRef, ProductType, ResolvedPaint, look_up},
    colour::{Colour, Lab, delta_e},
    photo::{Area, Light, Picture, reference_photo_problem, too_dark_to_measure},
    shelf::{ShelfError, ShelfStore, no_match_message},
    swatches::{PaintId, Reference, Source, Swatches, Truth, reference_name},
};

/// Exactly one of paint and colour is needed.
#[derive(Clone, Debug, Default)]
pub struct ReferenceInput {
    pub paint: Option<PaintRef>,
    pub colour: Option<Colour>,
    pub label: Option<String>,
    pub estimated: Option<bool>,
    pub area: Area,
}

#[derive(Clone, Debug, Default)]
pub struct TileInput {
    pub paint: Option<PaintRef>,
    pub label: Option<String>,
    pub area: Area,
}

#[derive(Clone, Debug, Default)]
pub struct MeasureRequest {
    pub photo: PathBuf,
    pub references: Vec<ReferenceInput>,
    pub tiles: Vec<TileInput>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Measured,
    /// It is not settled which paint this is.
    Unsure,
    NotMeasured,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TileWarning {
    Uneven,
    /// One colour cannot describe how this product type looks.
    SpecialFinish,
}

#[derive(Clone, Debug)]
pub struct Tile {
    /// Number in the request, from 1.
    pub number: usize,
    pub outcome: Outcome,
    pub paint: Option<ResolvedPaint>,
    pub label: Option<String>,
    pub colour: Option<Lab>,
    pub chart_delta_e: Option<f64>,
    pub matches: Vec<ResolvedPaint>,
    pub message: Option<String>,
    pub warnings: Vec<TileWarning>,
    pub(crate) area: Area,
    pub(crate) raw: Option<[f64; 3]>,
}

impl Tile {
    /// The paint, what the caller called the tile, or its number.
    pub fn name(&self) -> String {
        match (&self.paint, &self.label) {
            (Some(paint), _) => paint.label(),
            (None, Some(label)) => format!("tile {} ({label})", self.number),
            (None, None) => format!("tile {}", self.number),
        }
    }
}

#[derive(Clone, Debug)]
pub struct MeasuredReference {
    pub name: String,
    pub(crate) reference: Reference,
}

#[derive(Clone, Debug)]
pub struct Measurement {
    pub picture: Picture,
    pub saved_before: bool,
    pub references: Vec<MeasuredReference>,
    pub tiles: Vec<Tile>,
    pub warnings: Vec<String>,
}

impl Measurement {
    pub fn with(&self, outcome: Outcome) -> impl Iterator<Item = &Tile> {
        self.tiles.iter().filter(move |t| t.outcome == outcome)
    }
}

pub(crate) fn reasons(tiles: &[Tile]) -> String {
    let reasons: Vec<_> = tiles
        .iter()
        .map(|t| {
            let message = t.message.as_deref().unwrap_or("which paint is it?");
            format!("tile {}: {message}", t.number)
        })
        .collect();
    reasons.join("\n")
}

impl ShelfStore {
    pub fn measure(&self, request: &MeasureRequest) -> Result<Measurement, ShelfError> {
        let shelf = self.read()?;
        let swatches = self.read_swatches(&shelf)?;
        let paints = self.resolve(&shelf, &swatches);
        measure(&swatches, &paints, request).map_err(ShelfError::Request)
    }
}

pub(crate) fn measure(
    swatches: &Swatches,
    paints: &[ResolvedPaint],
    request: &MeasureRequest,
) -> Result<Measurement, String> {
    if request.references.is_empty() {
        return Err(no_reference(swatches, paints));
    }
    if request.tiles.is_empty() {
        return Err("no tiles given. Example: {\"paint\": {\"vendor\": \"Vallejo\", \"code\": \"72.021\"}, \"area\": [0.41, 0.49, 0.56, 0.55]}".into());
    }
    let picture = Picture::open(&request.photo)?;
    let truth = Truth::new(swatches, paints);
    let mut warnings = Vec::new();
    if !picture.known_profile {
        warnings.push(
            "The photo has another colour profile than sRGB, so colours can be off. Export it as sRGB next time."
                .to_owned(),
        );
    }

    let mut references = Vec::new();
    let mut light = Vec::new();
    for (index, input) in request.references.iter().enumerate() {
        let number = index + 1;
        let mut reference =
            read_reference(input, paints).map_err(|e| format!("reference {number}: {e}"))?;
        let paint = reference.paint.as_ref().and_then(|p| truth.paint(p));
        let name = reference_name(&reference, paint);
        let place = |e: String| format!("reference {number} ({name}) {e}");
        let sample = picture
            .sample(&input.area)
            .map_err(|e| format!("reference {number} ({name}): {e}"))?;
        if let Some(problem) = reference_photo_problem(&sample) {
            return Err(place(problem.into()));
        }
        reference.raw = sample.raw;
        let (colour, source) = truth.of(&reference).map_err(place)?;
        let warning = match source {
            Source::Chart => Some(format!(
                "The colour of {name} is only known from its chart. Measure it with a grey card, or set its measured_colour."
            )),
            Source::Given { estimated: true } => Some(format!(
                "The colour of the reference ({name}) is an estimate. A reference with a known colour helps next time."
            )),
            _ => None,
        };
        warnings.extend(warning.filter(|w| !warnings.contains(w)));
        light.push((reference.area, reference.raw, colour));
        references.push(MeasuredReference { name, reference });
    }
    let light_references = light.len();
    let light = Light::new(&light);
    if light.is_uneven() {
        warnings.push(
            "The light is uneven across the card. Turn the card or move the lamp away next time."
                .into(),
        );
    } else if light_references == 1 {
        warnings.push(
            "With one reference area, light that changes across the card is not seen. Name one at each end next time."
                .into(),
        );
    }

    let is_reference = |paint: &ResolvedPaint| {
        let mut used = references.iter().filter_map(|r| r.reference.paint.as_ref());
        used.any(|r| paint.is_same(&r.vendor, &r.code))
    };
    let tiles: Vec<_> = request
        .tiles
        .iter()
        .enumerate()
        .map(|(index, input)| {
            let mut tile = settle(index + 1, input, paints);
            if tile.paint.as_ref().is_some_and(is_reference) {
                tile.outcome = Outcome::NotMeasured;
                tile.message = Some(
                    "this paint is a reference of the photo, so it cannot be measured here".into(),
                );
                return tile;
            }
            read_tile(tile, &picture, &light)
        })
        .collect();
    if tiles.iter().all(|t| t.outcome == Outcome::NotMeasured) {
        return Err(format!("no tile can be measured.\n{}", reasons(&tiles)));
    }
    Ok(Measurement {
        saved_before: swatches.photos.iter().any(|p| p.id == picture.id),
        picture,
        references,
        tiles,
        warnings,
    })
}

fn no_reference(swatches: &Swatches, paints: &[ResolvedPaint]) -> String {
    let mut message = "no reference given. Name an area that is neutral grey, white or black: a known paint with {\"paint\": {\"vendor\": …, \"code\": …}, \"area\": […]}, or anything else with {\"colour\": \"#C0C0C0\", \"label\": \"grey card\", \"area\": […]}. Add \"estimated\": true if the colour is a guess".to_owned();
    if let Some(photo) = swatches.photos.last() {
        let truth = Truth::new(swatches, paints);
        let mut names: Vec<_> = photo
            .references
            .iter()
            .map(|r| reference_name(r, r.paint.as_ref().and_then(|p| truth.paint(p))))
            .collect();
        names.dedup();
        message += &format!(". The last photo used: {}", names.join(", "));
    }
    message
}

fn read_reference(input: &ReferenceInput, paints: &[ResolvedPaint]) -> Result<Reference, String> {
    let paint = match (&input.paint, &input.colour) {
        (Some(wanted), None) => match look_up(paints, wanted) {
            Lookup::One(paint) => Some(PaintId::of(paint)),
            other => return Err(no_match_message(wanted, &other)),
        },
        (None, Some(_)) => None,
        _ => return Err("give exactly one of paint and colour".into()),
    };
    if paint.is_some() && (input.label.is_some() || input.estimated.is_some()) {
        return Err("label and estimated are only allowed with colour".into());
    }
    Ok(Reference {
        paint,
        colour: input.colour.clone(),
        label: input.label.clone(),
        estimated: input.estimated.filter(|e| *e),
        area: input.area,
        raw: [0.0; 3],
    })
}

/// Finds out which paint a tile is.
fn settle(number: usize, input: &TileInput, paints: &[ResolvedPaint]) -> Tile {
    let mut tile = Tile {
        number,
        outcome: Outcome::Unsure,
        paint: None,
        label: input.label.clone(),
        colour: None,
        chart_delta_e: None,
        matches: Vec::new(),
        message: None,
        warnings: Vec::new(),
        area: input.area,
        raw: None,
    };
    let Some(wanted) = &input.paint else {
        return tile;
    };
    tile.label = tile.label.or_else(|| Some(wanted.to_string()));
    let lookup = look_up(paints, wanted);
    match &lookup {
        Lookup::One(paint) => {
            tile.outcome = Outcome::Measured;
            tile.label = None;
            tile.paint = Some((*paint).clone());
        }
        Lookup::Several(found) | Lookup::None(found) => {
            tile.matches = found.iter().map(|p| (*p).clone()).collect();
            tile.message = Some(no_match_message(wanted, &lookup));
        }
    }
    tile
}

fn read_tile(mut tile: Tile, picture: &Picture, light: &Light) -> Tile {
    let sample = picture.sample(&tile.area).and_then(|sample| {
        if sample.overexposed {
            Err("overexposed. Take the photo with less light, or avoid the glare".into())
        } else if too_dark_to_measure(sample.raw) {
            Err("too dark in the photo to measure. Take the photo with more light".into())
        } else {
            Ok(sample)
        }
    });
    let sample = match sample {
        Ok(sample) => sample,
        Err(message) => {
            tile.outcome = Outcome::NotMeasured;
            tile.message = Some(message);
            return tile;
        }
    };
    let colour = light.correct(&tile.area, sample.raw);
    tile.raw = Some(sample.raw);
    tile.colour = Some(colour);
    if light.is_tile_uneven(&sample) {
        tile.warnings.push(TileWarning::Uneven);
    }
    if let Some(paint) = &tile.paint {
        tile.chart_delta_e = paint
            .chart_colour
            .as_ref()
            .map(|c| delta_e(c.lab(), colour));
        if has_special_finish(paint.product_type) {
            tile.warnings.push(TileWarning::SpecialFinish);
        }
    }
    tile
}

fn has_special_finish(product_type: ProductType) -> bool {
    matches!(
        product_type,
        ProductType::Metallic
            | ProductType::Wash
            | ProductType::Ink
            | ProductType::Varnish
            | ProductType::Effect
            | ProductType::Contrast
            | ProductType::Fluorescent
    )
}
