//! The user's shelf: one readable JSON file with the paints they own and their corrections.

use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    catalogue::{
        CataloguePaint, ColourUsed, Lookup, PaintRef, ProductType, ResolvedPaint, look_up,
        same_vendor, simple_code, simplify, with_own_lists,
    },
    colour::Colour,
    file::DataFile,
    look::Look,
    message::{Missing, NoMatch},
    swatches::{self, Swatches},
};

const VERSION: u64 = 1;

pub use crate::file::DataError as ShelfError;

/// Corrected or added facts about a paint.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Details {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The vendor's range, for example "Game Color".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<String>,
    /// matte, satin, metallic, wash, ink, primer, varnish, effect, speedpaint, airbrush, fluorescent or other
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product_type: Option<ProductType>,
    /// The colour the vendor states.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chart_colour: Option<Colour>,
}

impl Details {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn update(&mut self, changes: Details) {
        self.name = changes.name.or(self.name.take());
        self.range = changes.range.or(self.range.take());
        self.range.take_if(|r| r.trim().is_empty());
        self.product_type = changes.product_type.or(self.product_type);
        self.chart_colour = changes.chart_colour.or(self.chart_colour.take());
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShelfEntry {
    pub vendor: String,
    pub code: String,
    pub owned: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measured_colour: Option<Colour>,
    /// The user cannot get it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unavailable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<Details>,
}

/// The same for every way of writing one paint's vendor and code.
pub(crate) fn key(vendor: &str, code: &str) -> (String, String) {
    (vendor.trim().to_lowercase(), simple_code(code))
}

impl ShelfEntry {
    fn is_paint(&self, vendor: &str, code: &str) -> bool {
        same_vendor(&self.vendor, vendor) && simple_code(&self.code) == simple_code(code)
    }

    fn says_nothing(&self) -> bool {
        let nothing_known = self.measured_colour.is_none() && self.details.is_none();
        nothing_known && !self.owned && !self.unavailable
    }
}

/// Types that are not used until the user says otherwise.
pub const OFF_AT_FIRST: [ProductType; 2] = [ProductType::Speedpaint, ProductType::Airbrush];

#[derive(Clone, Debug, PartialEq)]
pub struct Shelf {
    pub entries: Vec<ShelfEntry>,
    /// Types of paint that the user does not use, in the order of `ProductType::ALL`.
    pub kinds_off: Vec<ProductType>,
}

impl Default for Shelf {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            kinds_off: OFF_AT_FIRST.to_vec(),
        }
    }
}

impl Shelf {
    fn parse(bytes: &[u8], catalogue: &[CataloguePaint]) -> Result<Self, String> {
        let file: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        let file = file.as_object().ok_or("it must be a JSON object")?;
        match file.get("version") {
            Some(v) if v.as_u64() == Some(VERSION) => {}
            Some(v) => return Err(format!("version is {v}, but only {VERSION} is supported")),
            None => return Err(format!("\"version\": {VERSION} is missing")),
        }
        if let Some(field) = file
            .keys()
            .find(|k| !["version", "kinds_off", "paints"].contains(&k.as_str()))
        {
            return Err(format!("unknown field {field}"));
        }
        let paints = file
            .get("paints")
            .and_then(Value::as_array)
            .ok_or("\"paints\" must be a list")?;

        let known: HashSet<_> = catalogue.iter().map(|p| key(&p.vendor, &p.code)).collect();
        let mut shelf = Self::default();
        if let Some(kinds) = file.get("kinds_off") {
            let off = Vec::<ProductType>::deserialize(kinds)
                .map_err(|e| format!("\"kinds_off\" must be a list of types: {e}"))?;
            shelf.set_kinds(&off, &ProductType::ALL);
        }
        for (index, value) in paints.iter().enumerate() {
            let text = |key| value.get(key).and_then(Value::as_str).unwrap_or("?");
            let place = format!("paint {} ({} {})", index + 1, text("vendor"), text("code"));
            let entry = ShelfEntry::deserialize(value).map_err(|e| format!("{place}: {e}"))?;
            if entry.vendor.trim().is_empty() || simplify(&entry.code).is_empty() {
                return Err(format!("{place}: vendor and code must not be empty"));
            }
            if shelf
                .entries
                .iter()
                .any(|e| e.is_paint(&entry.vendor, &entry.code))
            {
                return Err(format!("{place}: the paint is listed twice"));
            }
            let known = known.contains(&key(&entry.vendor, &entry.code));
            let details = entry.details.as_ref();
            let complete = details.is_some_and(|d| d.name.is_some() && d.product_type.is_some());
            if !known && !complete {
                return Err(format!(
                    "{place}: not in the catalogue, so details need name and product_type"
                ));
            }
            shelf.entries.push(entry);
        }
        Ok(shelf)
    }

    fn to_json(&self) -> String {
        let mut file = json!({ "version": VERSION });
        if self.kinds_off != OFF_AT_FIRST {
            file["kinds_off"] = json!(self.kinds_off);
        }
        file["paints"] = json!(self.entries);
        serde_json::to_string_pretty(&file).expect("a shelf is always valid JSON") + "\n"
    }

    /// Switches types of paint off and on. Those that are in both are off.
    pub fn set_kinds(&mut self, off: &[ProductType], on: &[ProductType]) {
        let is_off = |kind: &ProductType| {
            off.contains(kind) || (self.kinds_off.contains(kind) && !on.contains(kind))
        };
        self.kinds_off = ProductType::ALL.into_iter().filter(is_off).collect();
    }

    /// Catalogue paints with the user's changes, followed by paints only the user has.
    pub fn resolve(&self, catalogue: &[CataloguePaint]) -> Vec<ResolvedPaint> {
        let mut entries: HashMap<_, _> = self
            .entries
            .iter()
            .map(|e| (key(&e.vendor, &e.code), e))
            .collect();
        let mut paints: Vec<_> = catalogue
            .iter()
            .map(|p| resolve(Some(p), entries.remove(&key(&p.vendor, &p.code))))
            .collect();
        paints.extend(entries.into_values().map(|e| resolve(None, Some(e))));
        for paint in &mut paints {
            paint.in_use = !self.kinds_off.contains(&paint.product_type);
        }
        paints.sort_by(|a, b| (&a.vendor, &a.code).cmp(&(&b.vendor, &b.code)));
        paints
    }

    fn entry_mut(&mut self, vendor: &str, code: &str) -> &mut ShelfEntry {
        let index = self.entries.iter().position(|e| e.is_paint(vendor, code));
        let index = index.unwrap_or_else(|| {
            self.entries.push(ShelfEntry {
                vendor: vendor.to_owned(),
                code: code.to_owned(),
                owned: false,
                measured_colour: None,
                unavailable: false,
                details: None,
            });
            self.entries.len() - 1
        });
        &mut self.entries[index]
    }
}

fn resolve(paint: Option<&CataloguePaint>, entry: Option<&ShelfEntry>) -> ResolvedPaint {
    let details = entry.and_then(|e| e.details.clone()).unwrap_or_default();
    let measured_colour = entry.and_then(|e| e.measured_colour.clone());
    // A chart colour given by the user is meant to be used.
    let (estimated_colour, estimated_from) = match paint {
        Some(paint) if details.chart_colour.is_none() => {
            (paint.estimated_colour.clone(), paint.estimated_from.clone())
        }
        _ => (None, None),
    };
    let chart_colour = details
        .chart_colour
        .or_else(|| paint.and_then(|p| p.chart_colour.clone()));
    let product_type = details
        .product_type
        .or(paint.map(|p| p.product_type))
        .unwrap_or(ProductType::Other);
    let look = paint
        .filter(|p| p.product_type == product_type)
        .and_then(|p| p.look)
        .unwrap_or(Look::of(product_type));
    let own = |from_catalogue: fn(&CataloguePaint) -> &String,
               from_entry: fn(&ShelfEntry) -> &String| {
        paint
            .map(from_catalogue)
            .or(entry.map(from_entry))
            .cloned()
            .unwrap_or_default()
    };
    ResolvedPaint {
        vendor: own(|p| &p.vendor, |e| &e.vendor),
        code: own(|p| &p.code, |e| &e.code),
        name: details
            .name
            .or(paint.map(|p| p.name.clone()))
            .unwrap_or_default(),
        range: details.range.or(paint.map(|p| p.range.clone())),
        product_type,
        owned: entry.is_some_and(|e| e.owned),
        mixable: product_type.is_mixable(),
        colour_used: match (&measured_colour, &estimated_colour, &chart_colour) {
            (Some(_), _, _) => Some(ColourUsed::Measured),
            (None, Some(_), _) => Some(ColourUsed::Estimated),
            (None, None, Some(_)) => Some(ColourUsed::Chart),
            (None, None, None) => None,
        },
        chart_colour,
        estimated_colour,
        estimated_from,
        look,
        measured_colour,
        photos: 0,
        rough: false,
        discontinued: paint.is_some_and(|p| p.discontinued),
        in_use: true,
        unavailable: entry.is_some_and(|e| e.unavailable),
        learned: None,
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NewPaint {
    pub paint: PaintRef,
    pub details: Details,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum AddOutcome {
    Added {
        paint: ResolvedPaint,
    },
    AlreadyOwned {
        paint: ResolvedPaint,
    },
    Ambiguous {
        matches: Vec<ResolvedPaint>,
    },
    /// Not in the catalogue, and `missing` details are needed to add it.
    Unknown {
        missing: Vec<Missing>,
        closest: Vec<ResolvedPaint>,
    },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PaintChange {
    pub owned: Option<bool>,
    /// `Some(None)` removes the measured colour.
    pub measured_colour: Option<Option<Colour>>,
    pub unavailable: Option<bool>,
    pub details: Details,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Change {
    pub before: ResolvedPaint,
    pub after: ResolvedPaint,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Updated {
    pub before: ResolvedPaint,
    pub after: ResolvedPaint,
    /// How many other paints changed, because this one is a reference of their photos.
    pub also_changed: usize,
}

/// Why the paint is not settled.
pub fn no_match(wanted: &PaintRef, lookup: &Lookup<'_>) -> NoMatch {
    let list = |paints: &[&ResolvedPaint]| {
        paints
            .iter()
            .map(|p| match &p.range {
                Some(range) => format!("{} ({range})", p.label()),
                None => p.label(),
            })
            .collect()
    };
    let wanted = wanted.to_string();
    match lookup {
        Lookup::Several(matches) => NoMatch::Several {
            wanted,
            paints: list(matches),
        },
        Lookup::None(closest) => NoMatch::Unknown {
            wanted,
            closest: list(closest),
        },
        Lookup::One(_) => NoMatch::Unknown {
            wanted,
            closest: Vec::new(),
        },
    }
}

#[derive(Clone, Debug)]
pub struct ShelfStore {
    file: DataFile,
    pub(crate) swatch_file: DataFile,
    built_in: &'static [CataloguePaint],
    folder: PathBuf,
}

impl ShelfStore {
    /// The user's own lists of paints in the folder are added to those that are built in.
    pub fn new(dir: impl Into<PathBuf>, built_in: &'static [CataloguePaint]) -> Self {
        let dir = dir.into();
        Self {
            file: DataFile::new(dir.join("shelf.json"), "shelf is"),
            swatch_file: DataFile::new(dir.join("swatches.json"), "readings are"),
            built_in,
            folder: dir,
        }
    }

    fn catalogue(&self) -> Result<Cow<'static, [CataloguePaint]>, ShelfError> {
        with_own_lists(self.built_in, &self.folder)
    }

    pub(crate) fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn path(&self) -> PathBuf {
        self.file.path().to_owned()
    }

    fn parse(&self, bytes: Option<&[u8]>) -> Result<Shelf, ShelfError> {
        let Some(bytes) = bytes else {
            return Ok(Shelf::default());
        };
        Shelf::parse(bytes, &self.catalogue()?).map_err(|problem| self.file.invalid(problem))
    }

    pub fn read(&self) -> Result<Shelf, ShelfError> {
        self.parse(self.file.read()?.as_deref())
    }

    /// All known paints with the current shelf and the readings from photos applied.
    pub fn paints(&self) -> Result<Vec<ResolvedPaint>, ShelfError> {
        let shelf = self.read()?;
        let swatches = self.read_swatches(&shelf)?;
        self.resolve(&shelf, &swatches)
    }

    pub(crate) fn resolve(
        &self,
        shelf: &Shelf,
        swatches: &Swatches,
    ) -> Result<Vec<ResolvedPaint>, ShelfError> {
        let mut paints = shelf.resolve(&self.catalogue()?);
        swatches::apply(swatches, &mut paints);
        Ok(paints)
    }

    pub(crate) fn read_swatches(&self, shelf: &Shelf) -> Result<Swatches, ShelfError> {
        self.parse_swatches(self.swatch_file.read()?.as_deref(), shelf)
    }

    pub(crate) fn parse_swatches(
        &self,
        bytes: Option<&[u8]>,
        shelf: &Shelf,
    ) -> Result<Swatches, ShelfError> {
        let Some(bytes) = bytes else {
            return Ok(Swatches::default());
        };
        Swatches::parse(bytes, &shelf.resolve(&self.catalogue()?))
            .map_err(|problem| self.swatch_file.invalid(problem))
    }

    /// Changes the latest shelf and saves it, or saves nothing at all.
    pub fn edit<T>(
        &self,
        change: impl FnOnce(&mut Shelf) -> Result<T, ShelfError>,
    ) -> Result<T, ShelfError> {
        let _lock = self.file.lock()?;
        let original = self.file.read()?;
        let mut shelf = self.parse(original.as_deref())?;
        let before = shelf.clone();
        let result = change(&mut shelf)?;
        if shelf != before {
            self.file.save(original.as_deref(), &shelf.to_json())?;
        }
        Ok(result)
    }

    /// Switches types of paint off and on. Returns those that are off.
    pub fn set_kinds(
        &self,
        off: &[ProductType],
        on: &[ProductType],
    ) -> Result<Vec<ProductType>, ShelfError> {
        if let Some(both) = off.iter().find(|kind| on.contains(kind)) {
            return Err(ShelfError::Request(
                format!("{} is in off and in on. Give it once", both.name()).into(),
            ));
        }
        self.edit(|shelf| {
            shelf.set_kinds(off, on);
            Ok(shelf.kinds_off.clone())
        })
    }

    pub fn add(&self, new: Vec<NewPaint>) -> Result<Vec<AddOutcome>, ShelfError> {
        self.edit(|shelf| {
            let swatches = self.read_swatches(shelf)?;
            let add = |n| self.add_one(shelf, &swatches, n);
            new.into_iter().map(add).collect()
        })
    }

    fn add_one(
        &self,
        shelf: &mut Shelf,
        swatches: &Swatches,
        new: NewPaint,
    ) -> Result<AddOutcome, ShelfError> {
        let paints = self.resolve(shelf, swatches)?;
        let owned = |found: &[&ResolvedPaint]| found.iter().map(|p| (*p).clone()).collect();
        let (vendor, code) = match look_up(&paints, &new.paint) {
            Lookup::One(paint) if paint.owned => {
                return Ok(AddOutcome::AlreadyOwned {
                    paint: paint.clone(),
                });
            }
            Lookup::One(paint) => (paint.vendor.clone(), paint.code.clone()),
            Lookup::Several(found) => {
                return Ok(AddOutcome::Ambiguous {
                    matches: owned(&found),
                });
            }
            Lookup::None(closest) => {
                let taken = match (&new.paint.vendor, &new.paint.code) {
                    (Some(v), Some(c)) => paints.iter().find(|p| p.is_same(v, c)),
                    _ => None,
                };
                if let Some(paint) = taken {
                    // The code exists under another name, so one of the two is wrong.
                    return Ok(AddOutcome::Unknown {
                        missing: vec![],
                        closest: vec![paint.clone()],
                    });
                }
                let missing = missing_details(&new);
                match (new.paint.vendor.clone(), new.paint.code.clone()) {
                    (Some(vendor), Some(code)) if missing.is_empty() => (vendor, code),
                    _ => {
                        return Ok(AddOutcome::Unknown {
                            missing,
                            closest: owned(&closest),
                        });
                    }
                }
            }
        };
        let mut details = new.details;
        if !self
            .catalogue()?
            .iter()
            .any(|p| same_vendor(&p.vendor, &vendor) && p.code == code)
        {
            details.name = details.name.or(new.paint.name);
        }
        let entry = shelf.entry_mut(vendor.trim(), code.trim());
        entry.owned = true;
        if !details.is_empty() {
            entry.details.get_or_insert_default().update(details);
        }
        Ok(AddOutcome::Added {
            paint: self.find(shelf, swatches, &vendor, &code)?,
        })
    }

    pub fn update(&self, wanted: &PaintRef, change: PaintChange) -> Result<Updated, ShelfError> {
        if change == PaintChange::default() {
            return Err(ShelfError::Request(
                "nothing to change. Give owned, measured_colour, unavailable or details".into(),
            ));
        }
        self.edit(|shelf| {
            let swatches = self.read_swatches(shelf)?;
            let paints = self.resolve(shelf, &swatches)?;
            let before = match look_up(&paints, wanted) {
                Lookup::One(paint) => paint.clone(),
                other => return Err(ShelfError::Request(no_match(wanted, &other).into())),
            };
            let entry = shelf.entry_mut(&before.vendor, &before.code);
            entry.owned = change.owned.unwrap_or(entry.owned);
            entry.unavailable = change.unavailable.unwrap_or(entry.unavailable);
            if let Some(measured) = change.measured_colour {
                entry.measured_colour = measured;
            }
            if !change.details.is_empty() {
                entry.details.get_or_insert_default().update(change.details);
            }
            if change.unavailable == Some(false) {
                shelf.entries.retain(|e| !e.says_nothing());
            }
            let after = self.find(shelf, &swatches, &before.vendor, &before.code)?;
            let now = self.resolve(shelf, &swatches)?;
            let changed = swatches::differences(&paints, &now);
            let others = changed
                .iter()
                .filter(|c| !c.after.is_same(&before.vendor, &before.code));
            Ok(Updated {
                also_changed: others.count(),
                before,
                after,
            })
        })
    }

    fn find(
        &self,
        shelf: &Shelf,
        swatches: &Swatches,
        vendor: &str,
        code: &str,
    ) -> Result<ResolvedPaint, ShelfError> {
        let mut paints = self.resolve(shelf, swatches)?;
        let index = paints.iter().position(|p| p.is_same(vendor, code));
        Ok(paints.swap_remove(index.expect("the entry was just written")))
    }
}

fn missing_details(new: &NewPaint) -> Vec<Missing> {
    let given = |text: &Option<String>| text.as_deref().is_some_and(|t| !simplify(t).is_empty());
    let kind = new.details.product_type;
    let mut missing = Vec::new();
    if !given(&new.paint.vendor) {
        missing.push(Missing::Vendor);
    }
    if !given(&new.paint.code) {
        missing.push(Missing::Code);
    }
    if !given(&new.details.name) && !given(&new.paint.name) {
        missing.push(Missing::Name);
    }
    if kind.is_none() {
        missing.push(Missing::ProductType);
    }
    if kind.is_none_or(ProductType::is_mixable) && new.details.chart_colour.is_none() {
        missing.push(Missing::ChartColour);
    }
    missing
}
