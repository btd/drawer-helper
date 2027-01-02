//! Readings of paint colours from photos: the file, the colours that follow from it, and edits.
//! Readings are stored uncorrected, so a better reference colour corrects them all.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::Arc,
};

use jiff::civil::Date;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

use crate::{
    advice::{Ingredient, in_drops, predict},
    catalogue::{ColourUsed, Lookup, PaintRef, ResolvedPaint, look_up},
    colour::{Colour, Difference, Lab, delta_e},
    learning::{Fit, MeasuredMix, learn},
    measure::{
        MeasureRequest, Measurement, Outcome, ReferenceInput, Tile, TileInput, as_written,
        check_measured, measure, measure_picture, mix_difference, reasons,
    },
    message::{Problem, ReadingProblem, ReferenceProblem},
    mixer::KubelkaMunk,
    photo::{Area, Light, Picture, reference_problem, sha256},
    project::OwnIngredient,
    shelf::{Change, ShelfError, ShelfStore, key, no_match},
    solver::{MAX_DROPS, MAX_PAINTS, gcd},
};

const VERSION: u64 = 1;
/// A reading further than this from the paint's colour is pointed out.
const ODD_READING: f64 = 10.0;

type Key = (String, String);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaintId {
    pub vendor: String,
    pub code: String,
}

impl PaintId {
    pub fn of(paint: &ResolvedPaint) -> Self {
        Self {
            vendor: paint.vendor.clone(),
            code: paint.code.clone(),
        }
    }

    fn key(&self) -> Key {
        key(&self.vendor, &self.code)
    }
}

/// A neutral area: either a paint, or anything else with its colour.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paint: Option<PaintId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<Colour>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimated: Option<bool>,
    pub area: Area,
    pub raw: [f64; 3],
}

impl Reference {
    /// Without a place in a photo.
    pub(crate) fn of_paint(paint: PaintId) -> Self {
        Self {
            paint: Some(paint),
            colour: None,
            label: None,
            estimated: None,
            area: Area::default(),
            raw: [0.0; 3],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reading {
    pub vendor: String,
    pub code: String,
    pub area: Area,
    pub raw: [f64; 3],
}

impl Reading {
    fn key(&self) -> Key {
        key(&self.vendor, &self.code)
    }
}

/// A paint with its drops.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub vendor: String,
    pub code: String,
    pub drops: u8,
}

impl Part {
    pub fn of(ingredient: &Ingredient) -> Self {
        Self {
            vendor: ingredient.paint.vendor.clone(),
            code: ingredient.paint.code.clone(),
            drops: ingredient.drops,
        }
    }
}

/// A painted mix in a photo.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MixedReading {
    /// In the order given.
    pub paints: Vec<Part>,
    pub area: Area,
    pub raw: [f64; 3],
}

impl MixedReading {
    fn key(&self) -> MixKey {
        mix_key(&self.paints)
    }
}

/// The same for every order of the paints, and for 2 and 2 drops as for 1 and 1.
pub(crate) type MixKey = Vec<(Key, u8)>;

pub(crate) fn mix_key(parts: &[Part]) -> MixKey {
    let common = parts.iter().map(|p| p.drops).fold(0, gcd).max(1);
    let part = |p: &Part| (key(&p.vendor, &p.code), p.drops / common);
    let mut parts: Vec<_> = parts.iter().map(part).collect();
    parts.sort();
    parts
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Photo {
    pub id: String,
    pub file: String,
    pub added: String,
    pub references: Vec<Reference>,
    pub readings: Vec<Reading>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mixes: Vec<MixedReading>,
}

impl Photo {
    /// Changes with everything that is saved from the photo.
    pub fn revision(&self) -> String {
        let content = serde_json::to_vec(self).expect("always valid JSON");
        sha256(&content)[..12].to_owned()
    }
}

/// Readings that were removed, in the form of the file with their places in it, to put them back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Removed {
    /// Place of the photo in the list of photos.
    pub place: usize,
    pub id: String,
    pub file: String,
    pub added: String,
    pub references: Vec<Reference>,
    pub readings: Vec<RemovedReading>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mixes: Vec<RemovedMix>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemovedReading {
    /// Place in the readings of the photo.
    pub place: usize,
    pub vendor: String,
    pub code: String,
    pub area: Area,
    pub raw: [f64; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemovedMix {
    /// Place in the mixes of the photo.
    pub place: usize,
    pub paints: Vec<Part>,
    pub area: Area,
    pub raw: [f64; 3],
}

impl Removed {
    /// All readings and mixes of the photo that the functions say yes to.
    fn new(
        place: usize,
        photo: &Photo,
        own: impl Fn(&Reading) -> bool,
        own_mix: impl Fn(&MixedReading) -> bool,
    ) -> Self {
        let readings = photo.readings.iter().enumerate().filter(|(_, r)| own(r));
        let mixes = photo.mixes.iter().enumerate();
        Self {
            place,
            id: photo.id.clone(),
            file: photo.file.clone(),
            added: photo.added.clone(),
            references: photo.references.clone(),
            readings: readings
                .map(|(place, r)| RemovedReading {
                    place,
                    vendor: r.vendor.clone(),
                    code: r.code.clone(),
                    area: r.area,
                    raw: r.raw,
                })
                .collect(),
            mixes: mixes
                .filter(|(_, m)| own_mix(m))
                .map(|(place, m)| RemovedMix {
                    place,
                    paints: m.paints.clone(),
                    area: m.area,
                    raw: m.raw,
                })
                .collect(),
        }
    }

    pub fn photo(&self) -> Photo {
        let mut readings: Vec<_> = self.readings.iter().collect();
        readings.sort_by_key(|r| r.place);
        let mut mixes: Vec<_> = self.mixes.iter().collect();
        mixes.sort_by_key(|m| m.place);
        Photo {
            id: self.id.clone(),
            file: self.file.clone(),
            added: self.added.clone(),
            references: self.references.clone(),
            readings: readings
                .into_iter()
                .map(|r| Reading {
                    vendor: r.vendor.clone(),
                    code: r.code.clone(),
                    area: r.area,
                    raw: r.raw,
                })
                .collect(),
            mixes: mixes
                .into_iter()
                .map(|m| MixedReading {
                    paints: m.paints.clone(),
                    area: m.area,
                    raw: m.raw,
                })
                .collect(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Swatches {
    pub photos: Vec<Photo>,
}

// The file

fn item<T: DeserializeOwned>(value: &Value) -> Result<T, String> {
    serde_json::from_value(value.clone()).map_err(|e| e.to_string())
}

fn check_place(area: &Area, raw: [f64; 3]) -> Result<(), String> {
    area.check()?;
    if raw.iter().all(|v| (0.0..=255.0).contains(v)) {
        Ok(())
    } else {
        Err("raw must be three numbers from 0 to 255".into())
    }
}

fn check_reference(reference: &Reference, known: &HashSet<Key>) -> Result<(), String> {
    match (&reference.paint, &reference.colour) {
        (Some(paint), None) => {
            if reference.label.is_some() || reference.estimated.is_some() {
                return Err("label and estimated are only allowed with colour".into());
            }
            if !known.contains(&paint.key()) {
                return Err("the paint is neither in the catalogue nor on the shelf".into());
            }
        }
        (None, Some(_)) => {}
        _ => return Err("exactly one of paint and colour is needed".into()),
    }
    check_place(&reference.area, reference.raw)
}

fn check_parts(parts: &[Part], known: &HashSet<Key>) -> Result<(), String> {
    if !(2..=MAX_PAINTS).contains(&parts.len()) {
        return Err(format!("a mix has 2 or {MAX_PAINTS} paints"));
    }
    let keys: Vec<_> = parts.iter().map(|p| key(&p.vendor, &p.code)).collect();
    for (index, (part, key)) in parts.iter().zip(&keys).enumerate() {
        let name = format!("{} {}", part.vendor, part.code);
        if !known.contains(key) {
            return Err(format!(
                "the paint {name} is neither in the catalogue nor on the shelf"
            ));
        }
        if keys[..index].contains(key) {
            return Err(format!("the paint {name} is in the mix twice"));
        }
    }
    let drops: u32 = parts.iter().map(|p| u32::from(p.drops)).sum();
    if parts.iter().any(|p| p.drops == 0) || drops > u32::from(MAX_DROPS) {
        return Err(format!(
            "each paint needs at least 1 drop, and together at most {MAX_DROPS} drops"
        ));
    }
    Ok(())
}

fn parse_photo(value: &Value, known: &HashSet<Key>) -> Result<Photo, String> {
    let photo = value.as_object().ok_or("it must be a JSON object")?;
    const FIELDS: [&str; 6] = ["id", "file", "added", "references", "readings", "mixes"];
    if let Some(field) = photo.keys().find(|k| !FIELDS.contains(&k.as_str())) {
        return Err(format!("unknown field {field}"));
    }
    let text = |field: &str| {
        let text = value.get(field).and_then(Value::as_str);
        text.map(str::to_owned)
            .ok_or_else(|| format!("{field} must be a text"))
    };
    let list = |field: &str| {
        let list = value.get(field).and_then(Value::as_array);
        list.ok_or_else(|| format!("{field} must be a list"))
    };
    let filled = |field: &str| format!("{field} must be a list with at least one entry");

    let id = text("id")?;
    let is_hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
    if id.len() != 64 || !id.bytes().all(is_hex) {
        return Err("id must be the SHA-256 of the photo as 64 lower-case hex digits".into());
    }
    let file = text("file")?;
    if file.is_empty() || file.contains(['/', '\\']) {
        return Err("file must be a file name without folder".into());
    }
    let added = text("added")?;
    if added.len() != 10 || added.parse::<Date>().is_err() {
        return Err("added must be a date such as 2026-12-29".into());
    }

    let mut references = Vec::new();
    for (index, value) in list("references")?.iter().enumerate() {
        let place = |e| format!("reference {}: {e}", index + 1);
        let reference: Reference = item(value).map_err(place)?;
        if let Err(problem) = check_reference(&reference, known) {
            let name = reference_name(&reference, None);
            return Err(format!("reference {} ({name}): {problem}", index + 1));
        }
        references.push(reference);
    }
    if references.is_empty() {
        return Err(filled("references"));
    }
    let mut readings = Vec::new();
    for (index, value) in list("readings")?.iter().enumerate() {
        let part = |field| value.get(field).and_then(Value::as_str).unwrap_or("?");
        let name = format!("{} {}", part("vendor"), part("code"));
        let place = |e| format!("reading {} ({name}): {e}", index + 1);
        let reading: Reading = item(value).map_err(place)?;
        let is_reference =
            |r: &Reference| r.paint.as_ref().is_some_and(|p| p.key() == reading.key());
        if !known.contains(&reading.key()) {
            return Err(place(
                "the paint is neither in the catalogue nor on the shelf".into(),
            ));
        }
        if references.iter().any(is_reference) {
            return Err(place("the paint is a reference of the same photo".into()));
        }
        check_place(&reading.area, reading.raw).map_err(place)?;
        readings.push(reading);
    }
    let mut mixes = Vec::new();
    let saved = photo.get("mixes").map(|_| list("mixes")).transpose()?;
    for (index, value) in saved.into_iter().flatten().enumerate() {
        let place = |e| format!("mix {}: {e}", index + 1);
        let mix: MixedReading = item(value).map_err(place)?;
        check_parts(&mix.paints, known).map_err(place)?;
        check_place(&mix.area, mix.raw).map_err(place)?;
        mixes.push(mix);
    }
    if readings.is_empty() && mixes.is_empty() {
        return Err(format!("{}, or there must be mixes", filled("readings")));
    }
    Ok(Photo {
        id,
        file,
        added,
        references,
        readings,
        mixes,
    })
}

impl Swatches {
    pub(crate) fn parse(bytes: &[u8], paints: &[ResolvedPaint]) -> Result<Self, String> {
        let file: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        let fields = file.as_object().ok_or("it must be a JSON object")?;
        match fields.get("version") {
            Some(v) if v.as_u64() == Some(VERSION) => {}
            Some(v) => return Err(format!("version is {v}, but only {VERSION} is supported")),
            None => return Err(format!("\"version\": {VERSION} is missing")),
        }
        if let Some(field) = fields
            .keys()
            .find(|k| !["version", "photos"].contains(&k.as_str()))
        {
            return Err(format!("unknown field {field}"));
        }
        let photos = fields
            .get("photos")
            .and_then(Value::as_array)
            .ok_or("\"photos\" must be a list")?;

        let known: HashSet<_> = paints.iter().map(|p| key(&p.vendor, &p.code)).collect();
        let mut swatches = Self::default();
        for (index, value) in photos.iter().enumerate() {
            let name = value.get("file").and_then(Value::as_str).unwrap_or("?");
            let place = |e| format!("photo {} ({name}): {e}", index + 1);
            let photo = parse_photo(value, &known).map_err(place)?;
            if swatches.photos.iter().any(|p| p.id == photo.id) {
                return Err(place("the photo is listed twice".into()));
            }
            swatches.photos.push(photo);
        }
        Ok(swatches)
    }

    /// JSON with one line for each reference, reading and mix.
    pub(crate) fn to_json(&self) -> String {
        fn line(value: &impl Serialize) -> String {
            serde_json::to_string(value).expect("always valid JSON")
        }
        fn list(values: &[impl Serialize]) -> String {
            if values.is_empty() {
                return "[]".into();
            }
            let lines: Vec<_> = values
                .iter()
                .map(|v| format!("        {}", line(v)))
                .collect();
            format!("[\n{}\n      ]", lines.join(",\n"))
        }
        let photos: Vec<_> = self
            .photos
            .iter()
            .map(|p| {
                let mixes = if p.mixes.is_empty() {
                    String::new()
                } else {
                    format!(",\n      \"mixes\": {}", list(&p.mixes))
                };
                format!(
                    "    {{\n      \"id\": {},\n      \"file\": {},\n      \"added\": {},\n      \"references\": {},\n      \"readings\": {}{mixes}\n    }}",
                    line(&p.id),
                    line(&p.file),
                    line(&p.added),
                    list(&p.references),
                    list(&p.readings)
                )
            })
            .collect();
        let photos = if photos.is_empty() {
            "[]".to_owned()
        } else {
            format!("[\n{}\n  ]", photos.join(",\n"))
        };
        format!("{{\n  \"version\": {VERSION},\n  \"photos\": {photos}\n}}\n")
    }

    /// The photo with this id, start of an id, or file name.
    pub fn find_photo(&self, wanted: &str) -> Result<&Photo, String> {
        let wanted = wanted.trim();
        let named = |p: &&Photo| p.file == wanted;
        let numbered = |p: &&Photo| !wanted.is_empty() && p.id.starts_with(&wanted.to_lowercase());
        let found: Vec<_> = self
            .photos
            .iter()
            .filter(|p| named(p) || numbered(p))
            .collect();
        let list = |photos: &[&Photo]| {
            let names: Vec<_> = photos
                .iter()
                .map(|p| format!("{} ({}, {})", &p.id[..12], p.file, p.added))
                .collect();
            names.join("; ")
        };
        match found.as_slice() {
            [one] => Ok(one),
            [] if self.photos.is_empty() => Err(format!(
                "no photo matches \"{wanted}\". No photo is saved yet"
            )),
            [] => {
                let all: Vec<_> = self.photos.iter().collect();
                Err(format!(
                    "no photo matches \"{wanted}\". Saved photos: {}",
                    list(&all)
                ))
            }
            _ => Err(format!(
                "\"{wanted}\" matches {} photos. Give the id of one: {}",
                found.len(),
                list(&found)
            )),
        }
    }
}

// Colours that follow from the readings

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Source {
    Given { estimated: bool },
    ByHand,
    Photos { rough: bool },
    Chart,
}

pub(crate) fn reference_name(reference: &Reference, paint: Option<&ResolvedPaint>) -> String {
    match (paint, &reference.paint, &reference.label) {
        (Some(paint), ..) => paint.label(),
        (None, Some(id), _) => format!("{} {}", id.vendor, id.code),
        (None, None, Some(label)) => label.clone(),
        (None, None, None) => "colour given".into(),
    }
}

/// What is known about the true colours of references.
pub(crate) struct Truth<'a> {
    paints: HashMap<Key, &'a ResolvedPaint>,
    /// The colour, and whether it comes only from rough readings.
    from_photos: HashMap<Key, (Lab, bool)>,
}

impl<'a> Truth<'a> {
    pub fn new(swatches: &Swatches, paints: &'a [ResolvedPaint]) -> Self {
        let used = swatches.photos.iter().flat_map(|p| {
            let references = p.references.iter().filter_map(|r| r.paint.as_ref());
            references.map(PaintId::key)
        });
        let used: HashSet<_> = used.collect();
        let mut truth = Self {
            paints: paints
                .iter()
                .map(|p| (key(&p.vendor, &p.code), p))
                .collect(),
            from_photos: HashMap::new(),
        };
        // Only photos with a directly known reference count here. So no colour depends on itself.
        let direct = |photo: &Photo| {
            let mut references = photo.references.iter();
            references.all(|r| {
                r.paint
                    .as_ref()
                    .is_none_or(|p| truth.by_hand(&p.key()).is_some())
            })
        };
        let photos = swatches.photos.iter().filter(|p| direct(p));
        let mut colours: HashMap<Key, Vec<(Lab, bool)>> = HashMap::new();
        for photo in photos {
            let rough = truth.is_rough(photo);
            for (paint, colour) in truth.colours(photo) {
                if let Ok(colour) = colour
                    && used.contains(&paint)
                {
                    colours.entry(paint).or_default().push((colour, rough));
                }
            }
        }
        truth.from_photos = colours
            .into_iter()
            .filter_map(|(paint, colours)| Some((paint, best(&colours)?)))
            .collect();
        truth
    }

    pub fn paint(&self, id: &PaintId) -> Option<&'a ResolvedPaint> {
        self.paints.get(&id.key()).copied()
    }

    fn by_hand(&self, paint: &Key) -> Option<Lab> {
        let paint = self.paints.get(paint)?;
        (paint.colour_used == Some(ColourUsed::Measured))
            .then(|| paint.measured_colour.as_ref().map(Colour::lab))?
    }

    /// The true colour of a reference, or why it cannot be used.
    pub fn of(&self, reference: &Reference) -> Result<(Lab, Source), ReferenceProblem> {
        let known = match (&reference.colour, &reference.paint) {
            (Some(colour), _) => {
                let estimated = reference.estimated == Some(true);
                Some((colour.lab(), Source::Given { estimated }))
            }
            (None, Some(paint)) => {
                let paint = paint.key();
                let chart = || {
                    let known = self.paints.get(&paint)?;
                    let is_estimated = known.estimated_colour.is_some();
                    known.chart_colour.as_ref().filter(|_| !is_estimated)
                };
                self.by_hand(&paint)
                    .map(|c| (c, Source::ByHand))
                    .or_else(|| {
                        let (colour, rough) = *self.from_photos.get(&paint)?;
                        Some((colour, Source::Photos { rough }))
                    })
                    .or_else(|| chart().map(|c| (c.lab(), Source::Chart)))
            }
            (None, None) => None,
        };
        let (colour, source) = known.ok_or(ReferenceProblem::NoColour)?;
        match reference_problem(colour) {
            Some(problem) => Err(problem),
            None => Ok((colour, source)),
        }
    }

    /// Whether a reference of the photo is only estimated, or known only from such photos.
    fn is_rough(&self, photo: &Photo) -> bool {
        photo.references.iter().any(|r| {
            matches!(
                self.of(r),
                Ok((
                    _,
                    Source::Given { estimated: true } | Source::Photos { rough: true }
                ))
            )
        })
    }

    fn light(&self, photo: &Photo) -> Result<Light, ReadingProblem> {
        let references: Result<Vec<_>, _> = photo
            .references
            .iter()
            .map(|r| {
                let paint = r.paint.as_ref().and_then(|p| self.paint(p));
                let (colour, _) = self.of(r).map_err(|problem| ReadingProblem {
                    reference: reference_name(r, paint),
                    problem,
                })?;
                Ok((r.area, r.raw, colour))
            })
            .collect();
        references.map(|r| Light::new(&r))
    }

    /// One colour for each paint in the photo. Several tiles of a paint are averaged.
    fn colours(&self, photo: &Photo) -> BTreeMap<Key, Result<Lab, ReadingProblem>> {
        let tiles = photo.readings.iter().map(|r| (r.key(), r.area, r.raw));
        self.averaged(photo, tiles)
    }

    /// One colour for each mix in the photo.
    fn mixed(&self, photo: &Photo) -> BTreeMap<MixKey, Result<Lab, ReadingProblem>> {
        let places = photo.mixes.iter().map(|m| (m.key(), m.area, m.raw));
        self.averaged(photo, places)
    }

    fn averaged<K: Ord>(
        &self,
        photo: &Photo,
        places: impl Iterator<Item = (K, Area, [f64; 3])>,
    ) -> BTreeMap<K, Result<Lab, ReadingProblem>> {
        let light = self.light(photo);
        let mut all: BTreeMap<K, Vec<_>> = BTreeMap::new();
        for (what, area, raw) in places {
            all.entry(what).or_default().push((area, raw));
        }
        let colour = |places: Vec<(Area, [f64; 3])>| {
            let light = light.as_ref().map_err(Clone::clone)?;
            let colours = places.iter().map(|(area, raw)| light.correct(area, *raw));
            Ok(mean(&colours.collect::<Vec<_>>()))
        };
        all.into_iter().map(|(k, p)| (k, colour(p))).collect()
    }
}

/// Of at least one colour.
pub(crate) fn mean(colours: &[Lab]) -> Lab {
    let count = colours.len() as f64;
    let sum = colours
        .iter()
        .fold([0.0; 3], |s, c| [s[0] + c.l, s[1] + c.a, s[2] + c.b]);
    Lab::new(sum[0] / count, sum[1] / count, sum[2] / count)
}

fn median(colours: &[Lab]) -> Lab {
    let middle = |channel: fn(&Lab) -> f64| {
        let mut values: Vec<_> = colours.iter().map(channel).collect();
        values.sort_by(f64::total_cmp);
        let half = values.len() / 2;
        if values.len() % 2 == 1 {
            values[half]
        } else {
            (values[half - 1] + values[half]) / 2.0
        }
    };
    Lab::new(middle(|c| c.l), middle(|c| c.a), middle(|c| c.b))
}

/// The median of the readings that are not rough, or of the rough ones if there are no others.
/// Also says whether it is rough.
fn best(readings: &[(Lab, bool)]) -> Option<(Lab, bool)> {
    let rough = readings.iter().all(|(_, rough)| *rough);
    let used: Vec<_> = readings.iter().filter(|(_, r)| *r == rough).collect();
    let colours: Vec<_> = used.into_iter().map(|(colour, _)| *colour).collect();
    (!colours.is_empty()).then(|| (median(&colours), rough))
}

/// What one photo says about a paint.
#[derive(Clone, Debug, PartialEq)]
pub struct PhotoReading {
    pub photo: String,
    pub file: String,
    pub added: String,
    /// `None` when the reference cannot be used. Then `message` says why.
    pub colour: Option<Lab>,
    pub message: Option<ReadingProblem>,
    /// A reference of the photo is only estimated, or known only from such photos.
    pub rough: bool,
    /// Whether it counts for the colour of the paint.
    pub used: bool,
    pub odd: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PaintReadings {
    pub paint: ResolvedPaint,
    /// The colour from the used readings, also when a colour given by hand wins.
    pub colour: Option<Lab>,
    /// The largest delta E between a used reading and `colour`.
    pub spread: Option<f64>,
    pub readings: Vec<PhotoReading>,
}

fn all_readings(swatches: &Swatches, truth: &Truth<'_>) -> Vec<PaintReadings> {
    let mut readings: BTreeMap<Key, Vec<PhotoReading>> = BTreeMap::new();
    for photo in &swatches.photos {
        let rough = truth.is_rough(photo);
        for (paint, colour) in truth.colours(photo) {
            readings.entry(paint).or_default().push(PhotoReading {
                photo: photo.id.clone(),
                file: photo.file.clone(),
                added: photo.added.clone(),
                colour: colour.as_ref().ok().copied(),
                message: colour.err(),
                rough,
                used: false,
                odd: false,
            });
        }
    }
    readings
        .into_iter()
        .filter_map(|(paint, mut readings)| {
            let paint = (*truth.paints.get(&paint)?).clone();
            let colours: Vec<_> = readings
                .iter()
                .filter_map(|r| Some((r.colour?, r.rough)))
                .collect();
            let (colour, rough) = best(&colours).unzip();
            let mut spread = None;
            for reading in &mut readings {
                reading.used = reading.colour.is_some() && Some(reading.rough) == rough;
                if let (true, Some(own), Some(colour)) = (reading.used, reading.colour, colour) {
                    let distance = delta_e(own, colour);
                    reading.odd = distance > ODD_READING;
                    spread = Some(distance.max(spread.unwrap_or(0.0)));
                }
            }
            Some(PaintReadings {
                paint,
                colour,
                spread,
                readings,
            })
        })
        .collect()
}

/// What one photo says about a mix.
#[derive(Clone, Debug)]
pub struct MixReading {
    pub ingredients: Vec<Ingredient>,
    pub photo: String,
    pub file: String,
    pub added: String,
    /// `None` when the reference cannot be used. Then `message` says why.
    pub colour: Option<Lab>,
    pub message: Option<ReadingProblem>,
    /// Calculated as if all paints were equally strong.
    pub expected: Option<Lab>,
    /// A reference of the photo is only estimated, or known only from such photos.
    pub rough: bool,
    /// Whether it counts for the colour of the mix.
    pub used: bool,
    /// `None` if the mix says nothing, because it has no colour or its paints cannot be mixed now.
    pub fit: Option<Fit>,
}

impl MixReading {
    pub fn has(&self, paint: &PaintId) -> bool {
        let mut paints = self.ingredients.iter().map(|i| &i.paint);
        paints.any(|p| p.is_same(&paint.vendor, &paint.code))
    }

    pub fn delta_e(&self) -> Option<f64> {
        Some(delta_e(self.expected?, self.colour?))
    }

    /// How it differs from what was expected. `None` if it does not.
    pub fn difference(&self) -> Option<Difference> {
        mix_difference(self.expected?, self.colour?)
    }
}

fn all_mixes(swatches: &Swatches, truth: &Truth<'_>, paints: &[ResolvedPaint]) -> Vec<MixReading> {
    let best = mixed_colours(swatches, truth);
    let rough: HashMap<_, _> = (best.iter())
        .map(|(mix, (_, rough))| (mix.clone(), *rough))
        .collect();
    let (keys, mixes) = usable(paints, best);
    let colours: Vec<_> = paints.iter().map(ResolvedPaint::lab).collect();
    let fits = learn(&colours, &mixes).fits;
    let fits: HashMap<_, _> = keys.into_iter().zip(fits).collect();

    let mut all = Vec::new();
    for photo in &swatches.photos {
        let is_rough = truth.is_rough(photo);
        let mut mixed = truth.mixed(photo);
        for mix in &photo.mixes {
            let key = mix.key();
            // Several places with the same mix are one reading.
            let Some(colour) = mixed.remove(&key) else {
                continue;
            };
            let part = |part: &Part| {
                let paint = truth.paints.get(&self::key(&part.vendor, &part.code))?;
                Some(Ingredient {
                    paint: (*paint).clone(),
                    drops: part.drops,
                })
            };
            let Some(ingredients) = mix.paints.iter().map(part).collect::<Option<Vec<_>>>() else {
                continue;
            };
            let fit = colour.as_ref().ok().and_then(|_| fits.get(&key).copied());
            let mut equal = ingredients.clone();
            equal.iter_mut().for_each(|i| i.paint.learned = None);
            all.push(MixReading {
                expected: fit.and_then(|_| predict(&KubelkaMunk, &equal)),
                ingredients,
                photo: photo.id.clone(),
                file: photo.file.clone(),
                added: photo.added.clone(),
                used: colour.is_ok() && rough.get(&key) == Some(&is_rough),
                colour: colour.as_ref().ok().copied(),
                message: colour.err(),
                rough: is_rough,
                fit,
            });
        }
    }
    all
}

/// The best colour of each measured mix, and whether it is rough.
fn mixed_colours(swatches: &Swatches, truth: &Truth<'_>) -> BTreeMap<MixKey, (Lab, bool)> {
    let mut all: BTreeMap<MixKey, Vec<(Lab, bool)>> = BTreeMap::new();
    for photo in &swatches.photos {
        let rough = truth.is_rough(photo);
        for (mix, colour) in truth.mixed(photo) {
            all.entry(mix)
                .or_default()
                .extend(colour.ok().map(|c| (c, rough)));
        }
    }
    let colour = |(mix, colours): (MixKey, Vec<_>)| Some((mix, best(&colours)?));
    all.into_iter().filter_map(colour).collect()
}

/// The mixes that can be made with the paints as they are now.
fn usable(
    paints: &[ResolvedPaint],
    mixes: BTreeMap<MixKey, (Lab, bool)>,
) -> (Vec<MixKey>, Vec<MeasuredMix>) {
    let places: HashMap<_, _> = (paints.iter().enumerate())
        .map(|(index, p)| (key(&p.vendor, &p.code), index))
        .collect();
    let mix = |(key, (colour, _)): (MixKey, (Lab, bool))| {
        let part = |(paint, drops): &(Key, u8)| {
            let place = *places.get(paint)?;
            let paint = &paints[place];
            (paint.mixable && paint.lab().is_some()).then_some((place, *drops))
        };
        let parts: Vec<_> = key.iter().map(part).collect::<Option<_>>()?;
        let first = &paints[parts[0].0];
        let one_series = parts[1..]
            .iter()
            .all(|(p, _)| first.mixes_with(&paints[*p]));
        let colour = short(colour);
        one_series.then_some((key, MeasuredMix { parts, colour }))
    };
    mixes.into_iter().filter_map(mix).unzip()
}

/// Adds what the mixes say. Those that cannot be made say nothing.
fn teach(paints: &mut [ResolvedPaint], mixes: BTreeMap<MixKey, (Lab, bool)>) {
    let (_, mixes) = usable(paints, mixes);
    if mixes.is_empty() {
        return;
    }
    let colours: Vec<_> = paints.iter().map(ResolvedPaint::lab).collect();
    let taught = learn(&colours, &mixes);
    for (paint, learned) in paints.iter_mut().zip(taught.paints) {
        paint.learned = learned;
    }
}

fn short(colour: Lab) -> Lab {
    let short = |v: f64| (v * 100.0).round() / 100.0;
    Lab::new(short(colour.l), short(colour.a), short(colour.b))
}

/// Gives paints the colours from these photos, and what the mixes in them say. What they had from
/// other photos is forgotten.
pub(crate) fn apply(swatches: &Swatches, paints: &mut [ResolvedPaint]) {
    paints.iter_mut().for_each(ResolvedPaint::forget_photos);
    if swatches.photos.is_empty() {
        return;
    }
    let truth = Truth::new(swatches, paints);
    let mixes = mixed_colours(swatches, &truth);
    let mut known: HashMap<_, _> = all_readings(swatches, &truth)
        .into_iter()
        .map(|r| (key(&r.paint.vendor, &r.paint.code), r))
        .collect();
    for paint in paints.iter_mut() {
        let Some(readings) = known.remove(&key(&paint.vendor, &paint.code)) else {
            continue;
        };
        paint.photos = readings.readings.iter().filter(|r| r.used).count();
        if let Some(colour) = readings.colour
            && paint.measured_colour.is_none()
        {
            let colour = short(colour);
            paint.measured_colour = Some(Colour::Lab([colour.l, colour.a, colour.b]));
            paint.colour_used = Some(ColourUsed::Photo);
            paint.rough = readings.readings.iter().any(|r| r.used && r.rough);
        }
    }
    teach(paints, mixes);
}

// Edits

#[derive(Clone, Debug)]
pub struct SavedPhoto {
    pub id: String,
    pub file: String,
    pub revision: String,
    pub saved: Vec<Change>,
    /// Paints that had a reading from this photo before and have none now.
    pub removed: Vec<ResolvedPaint>,
    pub not_saved: Vec<Tile>,
    /// How many paints outside the photo changed, because one in it is their reference.
    pub also_changed: usize,
    /// The saved mixes.
    pub mixes: Vec<Tile>,
    /// Paints that count as more or fewer drops in a mix than before.
    pub learned: Vec<Change>,
    /// What was saved from this photo before.
    pub before: Option<Removed>,
}

impl SavedPhoto {
    pub fn saving(&self) -> Saving {
        Saving {
            id: self.id.clone(),
            file: self.file.clone(),
            revision: self.revision.clone(),
            before: self.before.clone(),
        }
    }
}

/// What is needed to take back that a photo was saved.
#[derive(Clone, Debug, PartialEq)]
pub struct Saving {
    pub id: String,
    pub file: String,
    /// After saving.
    pub revision: String,
    pub before: Option<Removed>,
}

#[derive(Clone, Debug)]
pub struct RemovedReadings {
    /// Every paint that changed.
    pub changed: Vec<Change>,
    /// Paints that count as more or fewer drops in a mix than before.
    pub learned: Vec<Change>,
    pub removed: Removed,
}

#[derive(Clone, Debug)]
pub struct Restored {
    pub changed: Vec<Change>,
    pub learned: Vec<Change>,
    /// Paints that were left as they are, because the photo has another reading of them by now or
    /// uses them as reference.
    pub not_restored: Vec<ResolvedPaint>,
    /// Mixes that were left as they are, because the photo has them again by now.
    pub mixes_not_restored: Vec<MixedReading>,
}

/// Paints that are not the same in both lists, apart from what mixes say about them. Both have the same paints in the same order.
pub(crate) fn differences(before: &[ResolvedPaint], after: &[ResolvedPaint]) -> Vec<Change> {
    let pairs = before.iter().zip(after);
    changes(pairs.filter(|(b, a)| !b.is_equal_alone(a)))
}

/// Paints about which mixes say something else than before.
fn newly_learned(before: &[ResolvedPaint], after: &[ResolvedPaint]) -> Vec<Change> {
    let pairs = before.iter().zip(after);
    changes(pairs.filter(|(b, a)| has_learned(b, a)))
}

fn changes<'a>(pairs: impl Iterator<Item = (&'a ResolvedPaint, &'a ResolvedPaint)>) -> Vec<Change> {
    pairs
        .map(|(before, after)| Change {
            before: before.clone(),
            after: after.clone(),
        })
        .collect()
}

/// Whether mixes say something else about the paint than before.
fn has_learned(before: &ResolvedPaint, after: &ResolvedPaint) -> bool {
    /// Smaller changes of the logarithm of a strength are not worth a word.
    const CHANGED: f64 = 0.01;
    let strength = |paint: &ResolvedPaint| {
        let learned = paint.learned.as_ref()?;
        learned.group.map(|_| learned.strength.ln())
    };
    match (strength(before), strength(after)) {
        (Some(before), Some(after)) => (after - before).abs() > CHANGED,
        (before, after) => before.is_some() != after.is_some(),
    }
}

impl ShelfStore {
    pub fn swatches(&self) -> Result<Swatches, ShelfError> {
        self.read_swatches(&self.read()?)
    }

    pub fn readings(&self) -> Result<Vec<PaintReadings>, ShelfError> {
        let shelf = self.read()?;
        let swatches = self.read_swatches(&shelf)?;
        let paints = self.resolve(&shelf, &swatches)?;
        Ok(all_readings(&swatches, &Truth::new(&swatches, &paints)))
    }

    /// The saved mixes, from the oldest photo to the newest.
    pub fn mixes(&self) -> Result<Vec<MixReading>, ShelfError> {
        let shelf = self.read()?;
        let swatches = self.read_swatches(&shelf)?;
        let paints = self.resolve(&shelf, &swatches)?;
        let truth = Truth::new(&swatches, &paints);
        Ok(all_mixes(&swatches, &truth, &paints))
    }

    /// Changes the latest readings and saves them, or saves nothing at all. Returns the result
    /// with all paints before and after.
    fn edit_swatches<T>(
        &self,
        change: impl FnOnce(&mut Swatches, &[ResolvedPaint]) -> Result<T, ShelfError>,
    ) -> Result<(T, Vec<ResolvedPaint>, Vec<ResolvedPaint>), ShelfError> {
        let _lock = self.swatch_file.lock()?;
        let shelf = self.read()?;
        let original = self.swatch_file.read()?;
        let mut swatches = self.parse_swatches(original.as_deref(), &shelf)?;
        let before = self.resolve(&shelf, &swatches)?;
        let old = swatches.clone();
        let result = change(&mut swatches, &before)?;
        if swatches != old {
            self.swatch_file
                .save(original.as_deref(), &swatches.to_json())?;
        }
        let after = self.resolve(&shelf, &swatches)?;
        Ok((result, before, after))
    }

    /// Measures the photo and saves the settled tiles. They replace everything saved from it, so
    /// a photo that was saved before needs its current revision.
    pub fn save_photo(
        &self,
        request: &MeasureRequest,
        revision: Option<&str>,
    ) -> Result<SavedPhoto, ShelfError> {
        self.save_measured(revision, |swatches, paints| {
            measure(swatches, paints, request)
        })
    }

    /// Like `save_photo`, for an open picture.
    pub fn save_picture(
        &self,
        picture: Arc<Picture>,
        references: &[ReferenceInput],
        tiles: &[TileInput],
        revision: Option<&str>,
    ) -> Result<SavedPhoto, ShelfError> {
        self.save_measured(revision, |swatches, paints| {
            let measurement = measure_picture(swatches, paints, picture, references, tiles)?;
            check_measured(&measurement)?;
            Ok(measurement)
        })
    }

    fn save_measured(
        &self,
        revision: Option<&str>,
        measure: impl FnOnce(&Swatches, &[ResolvedPaint]) -> Result<Measurement, Problem>,
    ) -> Result<SavedPhoto, ShelfError> {
        let ((new, old, mixes, not_saved), before, after) =
            self.edit_swatches(|swatches, paints| {
                let measurement = measure(swatches, paints).map_err(ShelfError::Request)?;
                if measurement.revision.as_deref() != revision.map(str::trim) {
                    let file = measurement.picture.file.clone();
                    return Err(ShelfError::Request(Problem::PhotoChanged(file)));
                }
                let mut readings = Vec::new();
                let mut mixed = Vec::new();
                let mut mixes = Vec::new();
                let mut not_saved = Vec::new();
                for tile in measurement.tiles {
                    if let Some(reading) = tile.mixed_reading() {
                        mixed.push(reading);
                        mixes.push(tile);
                        continue;
                    }
                    match (tile.outcome, &tile.paint, tile.raw) {
                        (Outcome::Measured, Some(paint), Some(raw)) => readings.push(Reading {
                            vendor: paint.vendor.clone(),
                            code: paint.code.clone(),
                            area: tile.area,
                            raw,
                        }),
                        _ => not_saved.push(tile),
                    }
                }
                if readings.is_empty() && mixes.is_empty() {
                    let why = if not_saved.is_empty() {
                        "No box of the sheet is painted".into()
                    } else {
                        reasons(&not_saved)
                    };
                    return Err(ShelfError::Request(Problem::NothingToSave(why)));
                }
                let id = measurement.picture.id.clone();
                let index = swatches.photos.iter().position(|p| p.id == id);
                let old = index.map(|i| {
                    let old = swatches.photos.remove(i);
                    Removed::new(i, &old, |_| true, |_| true)
                });
                let new = Photo {
                    id,
                    file: measurement.picture.file.clone(),
                    added: jiff::ZonedDateTime::now().date().to_string(),
                    references: measurement
                        .references
                        .into_iter()
                        .map(|r| r.reference)
                        .collect(),
                    readings,
                    mixes: mixed,
                };
                swatches.photos.push(new.clone());
                Ok((new, old, mixes, not_saved))
            })?;

        let keys = |photo: &Photo| {
            photo
                .readings
                .iter()
                .map(Reading::key)
                .collect::<HashSet<_>>()
        };
        let former = old.as_ref().map(|old| keys(&old.photo()));
        let former = former.unwrap_or_default();
        let saved = keys(&new);
        let mut result = SavedPhoto {
            revision: new.revision(),
            id: new.id,
            file: new.file,
            saved: Vec::new(),
            removed: Vec::new(),
            not_saved,
            also_changed: 0,
            mixes,
            learned: newly_learned(&before, &after),
            before: old,
        };
        for (before, after) in before.into_iter().zip(after) {
            let paint = key(&after.vendor, &after.code);
            if saved.contains(&paint) {
                result.saved.push(Change { before, after });
            } else if former.contains(&paint) {
                result.removed.push(after);
            } else if !before.is_equal_alone(&after) {
                result.also_changed += 1;
            }
        }
        Ok(result)
    }

    /// Takes back that a photo was saved: what was saved from it before is there again. Changes
    /// nothing if the photo was changed since.
    pub fn undo_saving(&self, saving: &Saving) -> Result<Vec<Change>, ShelfError> {
        let ((), before, after) = self.edit_swatches(|swatches, _| {
            let place = (swatches.photos.iter())
                .position(|p| p.id == saving.id && p.revision() == saving.revision);
            let changed = || ShelfError::Request(Problem::PhotoChanged(saving.file.clone()));
            swatches.photos.remove(place.ok_or_else(changed)?);
            if let Some(before) = &saving.before {
                let place = before.place.min(swatches.photos.len());
                swatches.photos.insert(place, before.photo());
            }
            Ok(())
        })?;
        Ok(differences(&before, &after))
    }

    /// Removes a photo, or only its readings of one paint.
    pub fn remove_readings(
        &self,
        photo: &str,
        paint: Option<&PaintRef>,
    ) -> Result<RemovedReadings, ShelfError> {
        self.remove(photo, |swatches, paints, place| {
            let Some(wanted) = paint else {
                let photo = swatches.photos.remove(place);
                return Ok(Removed::new(place, &photo, |_| true, |_| true));
            };
            let paint = match look_up(paints, wanted) {
                Lookup::One(paint) => paint,
                other => return Err(ShelfError::Request(no_match(wanted, &other).into())),
            };
            let photo = &mut swatches.photos[place];
            let own = key(&paint.vendor, &paint.code);
            if !photo.readings.iter().any(|r| r.key() == own) {
                let mut codes: Vec<_> = photo
                    .readings
                    .iter()
                    .map(|r| format!("{} {}", r.vendor, r.code))
                    .collect();
                codes.dedup();
                return Err(ShelfError::Request(Problem::Call(format!(
                    "{} has no reading in {}. It has: {}",
                    paint.label(),
                    photo.file,
                    codes.join(", ")
                ))));
            }
            let removed = Removed::new(place, photo, |r| r.key() == own, |_| false);
            photo.readings.retain(|r| r.key() != own);
            Ok(removed)
        })
    }

    /// Removes one mix from a photo, in any order of its paints and with any equal proportions.
    pub fn remove_mix(
        &self,
        photo: &str,
        mix: &[OwnIngredient],
    ) -> Result<RemovedReadings, ShelfError> {
        self.remove(photo, |swatches, paints, place| {
            let mut parts = Vec::new();
            for own in mix {
                let paint = match look_up(paints, &own.paint) {
                    Lookup::One(paint) => paint,
                    other => {
                        return Err(ShelfError::Request(no_match(&own.paint, &other).into()));
                    }
                };
                parts.push(Part {
                    vendor: paint.vendor.clone(),
                    code: paint.code.clone(),
                    drops: own.drops as u8,
                });
            }
            let is_whole = mix.iter().all(|own| own.drops.fract() == 0.0);
            let wanted = mix_key(&parts);
            let photo = &mut swatches.photos[place];
            if !is_whole || !photo.mixes.iter().any(|m| m.key() == wanted) {
                let named = |part: &Part| {
                    let paint = key(&part.vendor, &part.code);
                    let same = paints.iter().find(|p| key(&p.vendor, &p.code) == paint);
                    Some(Ingredient {
                        paint: same?.clone(),
                        drops: part.drops,
                    })
                };
                let saved = photo.mixes.iter().map(|m| {
                    let parts: Vec<_> = m.paints.iter().filter_map(named).collect();
                    in_drops(&parts)
                });
                let saved: Vec<_> = saved.collect();
                let has = match saved.is_empty() {
                    true => "It has no mixes".into(),
                    false => format!("It has: {}", saved.join("; ")),
                };
                return Err(ShelfError::Request(Problem::Call(format!(
                    "{} is not in {}. {has}",
                    as_written(mix),
                    photo.file,
                ))));
            }
            let removed = Removed::new(place, photo, |_| false, |m| m.key() == wanted);
            photo.mixes.retain(|m| m.key() != wanted);
            Ok(removed)
        })
    }

    /// Removes something from the photo at the given place, and the photo if nothing is left.
    fn remove(
        &self,
        photo: &str,
        part: impl FnOnce(&mut Swatches, &[ResolvedPaint], usize) -> Result<Removed, ShelfError>,
    ) -> Result<RemovedReadings, ShelfError> {
        let (removed, before, after) = self.edit_swatches(|swatches, paints| {
            let photo = swatches.find_photo(photo);
            let id = &photo.map_err(|e| ShelfError::Request(e.into()))?.id;
            let place = swatches.photos.iter().position(|p| p.id == *id);
            let removed = part(swatches, paints, place.expect("found above"))?;
            let is_empty = |p: &Photo| p.readings.is_empty() && p.mixes.is_empty();
            swatches.photos.retain(|p| !is_empty(p));
            Ok(removed)
        })?;
        Ok(RemovedReadings {
            changed: differences(&before, &after),
            learned: newly_learned(&before, &after),
            removed,
        })
    }

    /// Puts back what `remove_readings` or `remove_mix` removed.
    pub fn restore_readings(&self, removed: &Removed) -> Result<Restored, ShelfError> {
        let (left, before, after) = self.edit_swatches(|swatches, paints| {
            let known: HashSet<_> = paints.iter().map(|p| key(&p.vendor, &p.code)).collect();
            let old = json!(removed.photo());
            let old = parse_photo(&old, &known).map_err(|e| {
                ShelfError::Request(Problem::Call(format!(
                    "removed: {e}. A paint that is not known has to be added with shelf_add first"
                )))
            })?;
            let Some(photo) = swatches.photos.iter_mut().find(|p| p.id == old.id) else {
                let place = removed.place.min(swatches.photos.len());
                swatches.photos.insert(place, old);
                return Ok((Vec::new(), Vec::new()));
            };
            let own = |photo: &Photo, paint: &Key| -> Vec<Reading> {
                let readings = photo.readings.iter().filter(|r| r.key() == *paint);
                readings.cloned().collect()
            };
            let references = photo.references.iter().filter_map(|r| r.paint.as_ref());
            let references: HashSet<_> = references.map(PaintId::key).collect();
            let wanted: HashSet<_> = old.readings.iter().map(Reading::key).collect();
            let (missing, taken): (HashSet<_>, HashSet<_>) = wanted
                .into_iter()
                .partition(|k| own(photo, k).is_empty() && !references.contains(k));
            let mut places: Vec<_> = removed.readings.iter().map(|r| r.place).collect();
            places.sort_unstable();
            for (place, reading) in places.into_iter().zip(&old.readings) {
                if missing.contains(&reading.key()) {
                    let place = place.min(photo.readings.len());
                    photo.readings.insert(place, reading.clone());
                }
            }
            let left = taken.into_iter().filter(|k| own(photo, k) != own(&old, k));
            let left: Vec<_> = left.collect();

            let own = |photo: &Photo, mix: &MixKey| -> Vec<MixedReading> {
                let mixes = photo.mixes.iter().filter(|m| m.key() == *mix);
                mixes.cloned().collect()
            };
            let (missing, taken): (Vec<_>, Vec<_>) = (old.mixes.iter())
                .map(MixedReading::key)
                .partition(|k| own(photo, k).is_empty());
            let mixes_left = (old.mixes.iter())
                .filter(|m| taken.contains(&m.key()) && own(photo, &m.key()) != own(&old, &m.key()))
                .cloned()
                .collect();
            let mut places: Vec<_> = removed.mixes.iter().map(|m| m.place).collect();
            places.sort_unstable();
            for (place, mix) in places.into_iter().zip(&old.mixes) {
                if missing.contains(&mix.key()) {
                    let place = place.min(photo.mixes.len());
                    photo.mixes.insert(place, mix.clone());
                }
            }
            Ok((left, mixes_left))
        })?;
        let (left, mixes_not_restored) = left;
        let left = after
            .iter()
            .filter(|p| left.contains(&key(&p.vendor, &p.code)));
        Ok(Restored {
            not_restored: left.cloned().collect(),
            mixes_not_restored,
            changed: differences(&before, &after),
            learned: newly_learned(&before, &after),
        })
    }
}
