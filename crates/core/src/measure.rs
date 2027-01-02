//! Measures the paint tiles of a photo with a neutral reference. Saves nothing.

use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

use image::RgbImage;
use serde::Serialize;

use crate::{
    advice::{Ingredient, drops_of, in_drops, predict},
    catalogue::{Lookup, PaintRef, ProductType, ResolvedPaint, look_up},
    colour::{Colour, Difference, Direction, Lab, delta_e, difference},
    learning::{Fit, UNEXPLAINED, explained_to},
    message::{MeasureWarning, MixProblem, Problem, ReferenceProblem, SheetProblem, TileProblem},
    mixer::KubelkaMunk,
    photo::{Area, Light, Picture, reference_photo_problem, too_dark_to_measure},
    project::{OwnIngredient, two_series},
    sheet::found::{BoxState, FoundBox, FoundSheet, find_sheet},
    shelf::{ShelfError, ShelfStore, no_match},
    solver::{MAX_DROPS, MAX_PAINTS, Verdict},
    swatches::{
        MixedReading, PaintId, Part, Photo, Reading, Reference, Source, Swatches, Truth, apply,
        mean, reference_name,
    },
};

/// A hint that the reference has another colour than assumed needs at least this many paints.
const DRIFT_MIN_PAINTS: usize = 5;
/// How far a paint has to move to count.
const DRIFT_MOVED: f64 = 2.0;
/// Share of the paints that moved that far in the same direction.
const DRIFT_SHARE: f64 = 0.7;
/// Average shift of all paints in that direction.
const DRIFT_MEAN: f64 = 5.0;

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
    /// Instead of a paint. Empty if it is none.
    pub mix: Vec<OwnIngredient>,
    pub label: Option<String>,
    pub area: Area,
}

/// What is in a box of a printed sheet.
#[derive(Clone, Debug)]
pub enum BoxRef {
    Paint(PaintRef),
    Mix(Vec<OwnIngredient>),
}

impl From<PaintRef> for BoxRef {
    fn from(paint: PaintRef) -> Self {
        Self::Paint(paint)
    }
}

#[derive(Clone, Debug, Default)]
pub struct MeasureRequest {
    pub photo: PathBuf,
    /// Without them, the places for the primer on a printed sheet.
    pub references: Vec<ReferenceInput>,
    /// Without them, the photo is searched for a printed sheet.
    pub tiles: Vec<TileInput>,
    /// Boxes of a sheet to skip.
    pub leave_out: Vec<BoxRef>,
    /// Boxes of a sheet that are painted, although they look like paper.
    pub painted: Vec<BoxRef>,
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

/// A painted mix, with what was known before it was measured.
#[derive(Clone, Debug)]
pub struct MixTile {
    pub ingredients: Vec<Ingredient>,
    /// Calculated with everything that is known without the mixes of this photo. `None` if the
    /// tile is not measured.
    pub expected: Option<Lab>,
    pub delta_e: Option<f64>,
    /// `Fits` or `Alone`.
    pub fit: Option<Fit>,
    /// Paints whose colour nobody measured.
    pub not_measured: Vec<ResolvedPaint>,
}

/// `None` if the colours are close.
pub(crate) fn mix_difference(expected: Lab, colour: Lab) -> Option<Difference> {
    let is_far = Verdict::of(delta_e(expected, colour)) != Verdict::Close;
    is_far.then(|| difference(expected, colour))
}

#[derive(Clone, Debug)]
pub struct Tile {
    /// Number in the request, from 1.
    pub number: usize,
    pub outcome: Outcome,
    pub paint: Option<ResolvedPaint>,
    pub mix: Option<MixTile>,
    pub label: Option<String>,
    pub colour: Option<Lab>,
    pub catalogue_delta_e: Option<f64>,
    pub matches: Vec<ResolvedPaint>,
    pub message: Option<TileProblem>,
    pub warnings: Vec<TileWarning>,
    pub area: Area,
    pub(crate) raw: Option<[f64; 3]>,
}

impl Tile {
    /// The paint, the mix, what the caller called the tile, or its number.
    pub fn name(&self) -> String {
        if let Some(mix) = &self.mix {
            return in_drops(&mix.ingredients);
        }
        match (&self.paint, &self.label) {
            (Some(paint), _) => paint.label(),
            (None, Some(label)) => format!("tile {} ({label})", self.number),
            (None, None) => format!("tile {}", self.number),
        }
    }

    /// How a mix differs from what was expected. `None` if it does not.
    pub fn difference(&self) -> Option<Difference> {
        mix_difference(self.mix.as_ref()?.expected?, self.colour?)
    }

    pub(crate) fn mixed_reading(&self) -> Option<MixedReading> {
        let mix = self.mix.as_ref()?;
        let raw = self.raw.filter(|_| self.outcome == Outcome::Measured)?;
        Some(MixedReading {
            paints: mix.ingredients.iter().map(Part::of).collect(),
            area: self.area,
            raw,
        })
    }

    fn refuse(&mut self, problem: TileProblem) {
        self.outcome = Outcome::NotMeasured;
        self.message = Some(problem);
    }
}

#[derive(Clone, Debug)]
pub struct MeasuredReference {
    pub name: String,
    pub reference: Reference,
}

#[derive(Clone, Debug)]
pub struct Measurement {
    pub picture: Arc<Picture>,
    /// Revision of what is saved from this photo, if anything is.
    pub revision: Option<String>,
    pub references: Vec<MeasuredReference>,
    pub tiles: Vec<Tile>,
    pub warnings: Vec<MeasureWarning>,
    /// The printed sheet that was measured, without the boxes to skip.
    pub sheet: Option<FoundSheet>,
    pub(crate) light: Light,
}

impl Measurement {
    /// The picture as it looks in neutral light. It has to show the whole photo.
    pub fn corrected(&self, mut picture: RgbImage) -> RgbImage {
        self.light
            .correct_picture(&mut picture, &Area([0.0, 0.0, 1.0, 1.0]));
        picture
    }

    pub fn with(&self, outcome: Outcome) -> impl Iterator<Item = &Tile> {
        self.tiles.iter().filter(move |t| t.outcome == outcome)
    }
}

pub(crate) fn reasons(tiles: &[Tile]) -> String {
    let reasons: Vec<_> = tiles
        .iter()
        .map(|t| match &t.message {
            Some(problem) => format!("tile {}: {problem}", t.number),
            None => format!("tile {}: which paint is it?", t.number),
        })
        .collect();
    reasons.join("\n")
}

impl ShelfStore {
    pub fn measure(&self, request: &MeasureRequest) -> Result<Measurement, ShelfError> {
        let shelf = self.read()?;
        let swatches = self.read_swatches(&shelf)?;
        let paints = self.resolve(&shelf, &swatches)?;
        measure(&swatches, &paints, request).map_err(ShelfError::Request)
    }

    /// Like `measure`, for an open picture. May have no tiles, or only tiles that cannot be
    /// measured.
    pub fn measure_picture(
        &self,
        picture: Arc<Picture>,
        references: &[ReferenceInput],
        tiles: &[TileInput],
    ) -> Result<Measurement, ShelfError> {
        let shelf = self.read()?;
        let swatches = self.read_swatches(&shelf)?;
        let paints = self.resolve(&shelf, &swatches)?;
        measure_picture(&swatches, &paints, picture, references, tiles).map_err(ShelfError::Request)
    }
}

pub(crate) fn measure(
    swatches: &Swatches,
    paints: &[ResolvedPaint],
    request: &MeasureRequest,
) -> Result<Measurement, Problem> {
    if request.tiles.is_empty() {
        return measure_sheet(swatches, paints, request);
    }
    if !(request.leave_out.is_empty() && request.painted.is_empty()) {
        return Err(
            "leave_out and painted are only allowed without tiles, for a printed sheet".into(),
        );
    }
    if request.references.is_empty() {
        return Err(no_reference(swatches, paints).into());
    }
    let picture = Arc::new(Picture::open(&request.photo)?);
    let (references, tiles) = (&request.references, &request.tiles);
    let measurement = measure_picture(swatches, paints, picture, references, tiles)?;
    check_measured(&measurement)?;
    Ok(measurement)
}

/// May have no tiles, if no box is painted or the user has to say which ones are.
fn measure_sheet(
    swatches: &Swatches,
    paints: &[ResolvedPaint],
    request: &MeasureRequest,
) -> Result<Measurement, Problem> {
    let picture = Arc::new(Picture::open(&request.photo)?);
    let sheet = find_sheet(&picture, paints)?;
    let sheet = sheet.answered(&request.leave_out, &request.painted, paints)?;
    let references = if request.references.is_empty() {
        sheet.references()
    } else {
        request.references.clone()
    };
    if references.is_empty() {
        return Err(Problem::Sheet(SheetProblem::NoPrimer));
    }
    let tiles: Vec<_> = sheet.with(BoxState::Painted).map(FoundBox::tile).collect();
    let mut measurement = measure_picture(swatches, paints, picture, &references, &tiles)?;
    if !tiles.is_empty() {
        check_measured(&measurement)?;
    }
    measurement.sheet = Some(sheet);
    Ok(measurement)
}

pub(crate) fn check_measured(measurement: &Measurement) -> Result<(), Problem> {
    let mut tiles = measurement.tiles.iter();
    if tiles.all(|t| t.outcome == Outcome::NotMeasured) {
        return Err(Problem::NoTileMeasured(reasons(&measurement.tiles)));
    }
    Ok(())
}

pub(crate) fn measure_picture(
    swatches: &Swatches,
    paints: &[ResolvedPaint],
    picture: Arc<Picture>,
    references: &[ReferenceInput],
    tiles: &[TileInput],
) -> Result<Measurement, Problem> {
    if references.is_empty() {
        return Err(no_reference(swatches, paints).into());
    }
    let truth = Truth::new(swatches, paints);
    let mut warnings = Vec::new();
    if !picture.known_profile {
        warnings.push(MeasureWarning::OtherProfile);
    }

    let mut measured = Vec::new();
    let mut light = Vec::new();
    for (index, input) in references.iter().enumerate() {
        let number = index + 1;
        let refused = |name: Option<&String>, problem| Problem::Reference {
            number,
            name: name.cloned(),
            problem,
        };
        let mut reference = read_reference(input, paints).map_err(|e| refused(None, e))?;
        let paint = reference.paint.as_ref().and_then(|p| truth.paint(p));
        let name = reference_name(&reference, paint);
        let named = |problem| refused(Some(&name), problem);
        let sample = picture
            .sample(&input.area)
            .map_err(|e| named(ReferenceProblem::Area(e)))?;
        if let Some(problem) = reference_photo_problem(&sample) {
            return Err(named(problem));
        }
        reference.raw = sample.raw;
        let (colour, source) = truth.of(&reference).map_err(named)?;
        let warning = match source {
            Source::Chart => Some(MeasureWarning::ChartReference(name.clone())),
            Source::Given { estimated: true } => {
                Some(MeasureWarning::EstimatedReference(name.clone()))
            }
            _ => None,
        };
        warnings.extend(warning.filter(|w| !warnings.contains(w)));
        light.push((reference.area, reference.raw, colour));
        measured.push(MeasuredReference { name, reference });
    }
    let light_references = light.len();
    let light = Light::new(&light);
    if light.is_uneven() {
        warnings.push(MeasureWarning::UnevenLight);
    } else if light_references == 1 {
        warnings.push(MeasureWarning::OneReference);
    }

    let is_reference = |paint: &ResolvedPaint| {
        let mut used = measured.iter().filter_map(|r| r.reference.paint.as_ref());
        used.any(|r| paint.is_same(&r.vendor, &r.code))
    };
    let mut tiles: Vec<_> = tiles
        .iter()
        .enumerate()
        .map(|(index, input)| {
            let mut tile = settle(index + 1, input, paints);
            if tile.paint.as_ref().is_some_and(is_reference) {
                tile.refuse(TileProblem::IsReference);
            }
            if tile.outcome == Outcome::NotMeasured {
                return tile;
            }
            read_tile(tile, &picture, &light)
        })
        .collect();
    if tiles.iter().any(|t| t.mixed_reading().is_some()) {
        let known = known_with(swatches, paints, &picture, &measured, &tiles);
        (tiles.iter_mut().filter(|t| t.mixed_reading().is_some()))
            .for_each(|tile| compare(tile, &known));
    }
    if let Some((direction, moved, paints)) = drift(&shifts(&tiles)) {
        let mut names: Vec<_> = measured.iter().map(|r| r.name.as_str()).collect();
        names.dedup();
        warnings.push(MeasureWarning::Drift {
            direction,
            moved,
            paints,
            reference: names.join(", "),
        });
    }
    let saved = swatches.photos.iter().find(|p| p.id == picture.id);
    Ok(Measurement {
        revision: saved.map(Photo::revision),
        picture,
        references: measured,
        tiles,
        warnings,
        sheet: None,
        light,
    })
}

/// The paints with what the photo says about single paints, but not about mixes.
fn known_with(
    swatches: &Swatches,
    paints: &[ResolvedPaint],
    picture: &Picture,
    references: &[MeasuredReference],
    tiles: &[Tile],
) -> Vec<ResolvedPaint> {
    let reading = |tile: &Tile| {
        let paint = tile.paint.as_ref()?;
        Some(Reading {
            vendor: paint.vendor.clone(),
            code: paint.code.clone(),
            area: tile.area,
            raw: tile.raw?,
        })
    };
    let mut swatches = swatches.clone();
    swatches.photos.retain(|p| p.id != picture.id);
    swatches.photos.push(Photo {
        id: picture.id.clone(),
        file: picture.file.clone(),
        added: String::new(),
        references: references.iter().map(|r| r.reference.clone()).collect(),
        readings: tiles.iter().filter_map(reading).collect(),
        mixes: Vec::new(),
    });
    let mut paints = paints.to_vec();
    apply(&swatches, &mut paints);
    paints
}

/// Compares a measured mix with what these paints are expected to give.
fn compare(tile: &mut Tile, paints: &[ResolvedPaint]) {
    let (Some(mix), Some(colour)) = (&mut tile.mix, tile.colour) else {
        return;
    };
    for ingredient in &mut mix.ingredients {
        let own = &ingredient.paint;
        let known = paints.iter().find(|p| p.is_same(&own.vendor, &own.code));
        ingredient.paint = known.expect("the same paints").clone();
    }
    let parts: Result<Vec<_>, String> = (mix.ingredients.iter())
        .map(|i| {
            let lab = i.paint.lab().ok_or_else(|| i.paint.label())?;
            Ok((lab, i.drops))
        })
        .collect();
    let parts = match parts {
        Ok(parts) => parts,
        Err(paint) => return tile.refuse(TileProblem::Mix(MixProblem::NoColour(paint))),
    };
    let paints = mix.ingredients.iter().map(|i| &i.paint);
    mix.not_measured = paints.filter(|p| !p.is_measured()).cloned().collect();
    mix.expected = predict(&KubelkaMunk, &mix.ingredients);
    mix.delta_e = mix.expected.map(|expected| delta_e(expected, colour));
    mix.fit = Some(if explained_to(&parts, colour) > UNEXPLAINED {
        Fit::Alone
    } else {
        Fit::Fits
    });
}

/// Chart and measured colour of each paint. An estimate says nothing about the light. Several
/// tiles of a paint are averaged.
fn shifts(tiles: &[Tile]) -> Vec<(Lab, Lab)> {
    let mut paints: BTreeMap<_, (Lab, Vec<Lab>)> = BTreeMap::new();
    for tile in tiles {
        if let (Some(paint), Some(colour)) = (&tile.paint, tile.colour)
            && paint.estimated_colour.is_none()
            && let Some(chart) = &paint.chart_colour
        {
            let own = paints.entry((&paint.vendor, &paint.code));
            own.or_insert((chart.lab(), Vec::new())).1.push(colour);
        }
    }
    let paints = paints.into_values();
    paints.map(|(chart, own)| (chart, mean(&own))).collect()
}

/// The direction in which most colours moved from their chart, how many did, and of how many.
/// Takes pairs of chart and measured colour.
pub fn drift(paints: &[(Lab, Lab)]) -> Option<(Direction, usize, usize)> {
    if paints.len() < DRIFT_MIN_PAINTS {
        return None;
    }
    let count = paints.len() as f64;
    type Shift = fn(Lab, Lab) -> f64;
    let directions: [(Direction, Shift); 6] = [
        (Direction::Lighter, |chart, own| own.l - chart.l),
        (Direction::Darker, |chart, own| chart.l - own.l),
        (Direction::Redder, |chart, own| own.a - chart.a),
        (Direction::Greener, |chart, own| chart.a - own.a),
        (Direction::Yellower, |chart, own| own.b - chart.b),
        (Direction::Bluer, |chart, own| chart.b - own.b),
    ];
    directions
        .into_iter()
        .filter_map(|(direction, shift)| {
            let shifts: Vec<_> = paints
                .iter()
                .map(|(chart, own)| shift(*chart, *own))
                .collect();
            let moved = shifts.iter().filter(|s| **s >= DRIFT_MOVED).count();
            let mean = shifts.iter().sum::<f64>() / count;
            let drifted = moved as f64 >= DRIFT_SHARE * count && mean >= DRIFT_MEAN;
            drifted.then_some((mean, (direction, moved, paints.len())))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, found)| found)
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

fn read_reference(
    input: &ReferenceInput,
    paints: &[ResolvedPaint],
) -> Result<Reference, ReferenceProblem> {
    let paint = match (&input.paint, &input.colour) {
        (Some(wanted), None) => match look_up(paints, wanted) {
            Lookup::One(paint) => Some(PaintId::of(paint)),
            other => return Err(ReferenceProblem::NoMatch(no_match(wanted, &other))),
        },
        (None, Some(_)) => None,
        _ => {
            return Err(ReferenceProblem::Input(
                "give exactly one of paint and colour",
            ));
        }
    };
    if paint.is_some() && (input.label.is_some() || input.estimated.is_some()) {
        return Err(ReferenceProblem::Input(
            "label and estimated are only allowed with colour",
        ));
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

/// Finds out which paint or mix a tile is.
fn settle(number: usize, input: &TileInput, paints: &[ResolvedPaint]) -> Tile {
    let mut tile = Tile {
        number,
        outcome: Outcome::Unsure,
        paint: None,
        mix: None,
        label: input.label.clone(),
        colour: None,
        catalogue_delta_e: None,
        matches: Vec::new(),
        message: None,
        warnings: Vec::new(),
        area: input.area,
        raw: None,
    };
    if !input.mix.is_empty() {
        settle_mix(&mut tile, input, paints);
        return tile;
    }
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
            tile.message = Some(TileProblem::NoMatch(no_match(wanted, &lookup)));
        }
    }
    tile
}

/// The drops of a mix as the caller wrote them.
pub(crate) fn as_written(mix: &[OwnIngredient]) -> String {
    let part = |i: &OwnIngredient| drops_of(i.drops, &i.paint.to_string());
    let parts: Vec<_> = mix.iter().map(part).collect();
    parts.join(" + ")
}

/// The paints of a mix. With paints that are like one that was not found.
pub(crate) fn read_mix(
    mix: &[OwnIngredient],
    paints: &[ResolvedPaint],
) -> Result<Vec<Ingredient>, (TileProblem, Vec<ResolvedPaint>)> {
    let refused = |problem| (TileProblem::Mix(problem), Vec::new());
    if !(2..=MAX_PAINTS).contains(&mix.len()) {
        return Err(refused(MixProblem::Paints(mix.len())));
    }
    let mut ingredients: Vec<Ingredient> = Vec::new();
    for own in mix {
        let lookup = look_up(paints, &own.paint);
        let paint = match &lookup {
            Lookup::One(paint) => *paint,
            Lookup::Several(found) | Lookup::None(found) => {
                let like = found.iter().map(|p| (*p).clone()).collect();
                let problem = TileProblem::NoMatch(no_match(&own.paint, &lookup));
                return Err((problem, like));
            }
        };
        let label = paint.label();
        if !paint.mixable {
            return Err(refused(MixProblem::NotMixable {
                paint: label,
                product_type: paint.product_type.name(),
            }));
        }
        let mut others = ingredients.iter().map(|i| &i.paint);
        if others.any(|p| p.is_same(&paint.vendor, &paint.code)) {
            return Err(refused(MixProblem::Twice(label)));
        }
        if let Some(first) = ingredients.first()
            && !first.paint.mixes_with(paint)
        {
            let why = two_series(&first.paint, paint);
            return Err(refused(MixProblem::Series(why)));
        }
        if own.drops.fract() != 0.0 || !(1.0..=f64::from(MAX_DROPS)).contains(&own.drops) {
            return Err(refused(MixProblem::Drops));
        }
        ingredients.push(Ingredient {
            paint: paint.clone(),
            drops: own.drops as u8,
        });
    }
    if ingredients.iter().map(|i| i.drops).sum::<u8>() > MAX_DROPS {
        return Err(refused(MixProblem::Drops));
    }
    Ok(ingredients)
}

fn settle_mix(tile: &mut Tile, input: &TileInput, paints: &[ResolvedPaint]) {
    tile.label.get_or_insert_with(|| as_written(&input.mix));
    if input.paint.is_some() {
        return tile.refuse(TileProblem::Mix(MixProblem::PaintToo));
    }
    match read_mix(&input.mix, paints) {
        Ok(ingredients) => {
            tile.outcome = Outcome::Measured;
            tile.label = None;
            tile.mix = Some(MixTile {
                ingredients,
                expected: None,
                delta_e: None,
                fit: None,
                not_measured: Vec::new(),
            });
        }
        Err((problem @ TileProblem::NoMatch(_), like)) => {
            tile.matches = like;
            tile.message = Some(problem);
        }
        Err((problem, _)) => tile.refuse(problem),
    }
}

fn read_tile(mut tile: Tile, picture: &Picture, light: &Light) -> Tile {
    let sample = picture
        .sample(&tile.area)
        .map_err(TileProblem::Area)
        .and_then(|sample| {
            if sample.overexposed {
                Err(TileProblem::Overexposed)
            } else if too_dark_to_measure(sample.raw) {
                Err(TileProblem::TooDark)
            } else {
                Ok(sample)
            }
        });
    let sample = match sample {
        Ok(sample) => sample,
        Err(message) => {
            tile.refuse(message);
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
        tile.catalogue_delta_e = paint.catalogue_colour().map(|c| delta_e(c.lab(), colour));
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
            | ProductType::Speedpaint
            | ProductType::Fluorescent
    )
}
