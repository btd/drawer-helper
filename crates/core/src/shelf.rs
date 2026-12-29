//! The user's shelf: one readable JSON file with the paints they own and their corrections.

use std::{
    collections::{HashMap, HashSet},
    fs::{self, File, OpenOptions, TryLockError},
    io::{self, Write},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    catalogue::{
        CataloguePaint, ColourUsed, Lookup, PaintRef, ProductType, ResolvedPaint, look_up,
        same_vendor, simplify,
    },
    colour::Colour,
};

const VERSION: u64 = 1;
const LOCK_WAIT: Duration = Duration::from_secs(5);

#[derive(Debug, thiserror::Error)]
pub enum ShelfError {
    #[error("{file} is not valid: {problem}. Correct the file and try again")]
    Invalid { file: String, problem: String },
    #[error("cannot read {file}: {source}")]
    Read { file: String, source: io::Error },
    #[error("{file} was changed by someone else during the edit. Nothing was saved. Try again")]
    Changed { file: String },
    #[error("could not save {file}: {source}. The previous shelf is intact")]
    Save { file: String, source: io::Error },
    #[error("{0}")]
    Request(String),
}

/// Corrected or added facts about a paint.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Details {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// matte, satin, metallic, wash, ink, primer, varnish, effect, contrast, airbrush, fluorescent or other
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<Details>,
}

/// The same for every way of writing one paint's vendor and code.
fn key(vendor: &str, code: &str) -> (String, String) {
    (vendor.trim().to_lowercase(), simplify(code))
}

impl ShelfEntry {
    fn is_paint(&self, vendor: &str, code: &str) -> bool {
        same_vendor(&self.vendor, vendor) && simplify(&self.code) == simplify(code)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shelf {
    pub entries: Vec<ShelfEntry>,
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
            .find(|k| !["version", "paints"].contains(&k.as_str()))
        {
            return Err(format!("unknown field {field}"));
        }
        let paints = file
            .get("paints")
            .and_then(Value::as_array)
            .ok_or("\"paints\" must be a list")?;

        let known: HashSet<_> = catalogue.iter().map(|p| key(&p.vendor, &p.code)).collect();
        let mut shelf = Self::default();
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
        let file = json!({ "version": VERSION, "paints": self.entries });
        serde_json::to_string_pretty(&file).expect("a shelf is always valid JSON") + "\n"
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
    let chart_colour = details
        .chart_colour
        .or_else(|| paint.and_then(|p| p.chart_colour.clone()));
    let product_type = details
        .product_type
        .or(paint.map(|p| p.product_type))
        .unwrap_or(ProductType::Other);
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
        range: paint.map(|p| p.range.clone()),
        product_type,
        owned: entry.is_some_and(|e| e.owned),
        mixable: product_type.is_mixable(),
        colour_used: match (&measured_colour, &chart_colour) {
            (Some(_), _) => Some(ColourUsed::Measured),
            (None, Some(_)) => Some(ColourUsed::Chart),
            (None, None) => None,
        },
        chart_colour,
        measured_colour,
        discontinued: paint.is_some_and(|p| p.discontinued),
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
        missing: Vec<&'static str>,
        closest: Vec<ResolvedPaint>,
    },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PaintChange {
    pub owned: Option<bool>,
    /// `Some(None)` removes the measured colour.
    pub measured_colour: Option<Option<Colour>>,
    pub details: Details,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Updated {
    pub before: ResolvedPaint,
    pub after: ResolvedPaint,
}

pub fn no_match_message(wanted: &PaintRef, lookup: &Lookup<'_>) -> String {
    let list = |paints: &[&ResolvedPaint]| {
        let labels: Vec<String> = paints
            .iter()
            .map(|p| match &p.range {
                Some(range) => format!("{} ({range})", p.label()),
                None => p.label(),
            })
            .collect();
        labels.join("; ")
    };
    match lookup {
        Lookup::Several(matches) => format!(
            "\"{wanted}\" matches {} paints: {}. Give the code",
            matches.len(),
            list(matches)
        ),
        Lookup::None(closest) if !closest.is_empty() => format!(
            "no paint matches \"{wanted}\". Closest: {}. To add a paint that is not in the catalogue, use shelf_add with details",
            list(closest)
        ),
        _ => format!(
            "no paint matches \"{wanted}\". Search with paint_search, or add it with shelf_add and details"
        ),
    }
}

#[derive(Clone, Debug)]
pub struct ShelfStore {
    dir: PathBuf,
    catalogue: &'static [CataloguePaint],
}

impl ShelfStore {
    pub fn new(dir: impl Into<PathBuf>, catalogue: &'static [CataloguePaint]) -> Self {
        Self {
            dir: dir.into(),
            catalogue,
        }
    }

    pub fn path(&self) -> PathBuf {
        self.dir.join("shelf.json")
    }

    fn file(&self) -> String {
        self.path().display().to_string()
    }

    fn read_bytes(&self) -> Result<Option<Vec<u8>>, ShelfError> {
        match fs::read(self.path()) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(source) => Err(ShelfError::Read {
                file: self.file(),
                source,
            }),
        }
    }

    fn parse(&self, bytes: Option<&[u8]>) -> Result<Shelf, ShelfError> {
        let Some(bytes) = bytes else {
            return Ok(Shelf::default());
        };
        Shelf::parse(bytes, self.catalogue).map_err(|problem| ShelfError::Invalid {
            file: self.file(),
            problem,
        })
    }

    pub fn read(&self) -> Result<Shelf, ShelfError> {
        self.parse(self.read_bytes()?.as_deref())
    }

    /// All known paints with the current shelf applied.
    pub fn paints(&self) -> Result<Vec<ResolvedPaint>, ShelfError> {
        Ok(self.read()?.resolve(self.catalogue))
    }

    /// Changes the latest shelf and saves it, or saves nothing at all.
    pub fn edit<T>(
        &self,
        change: impl FnOnce(&mut Shelf) -> Result<T, ShelfError>,
    ) -> Result<T, ShelfError> {
        let failed = |source| ShelfError::Save {
            file: self.file(),
            source,
        };
        fs::create_dir_all(&self.dir).map_err(failed)?;
        let _lock = lock(&self.dir.join("shelf.lock")).map_err(failed)?;

        let original = self.read_bytes()?;
        let mut shelf = self.parse(original.as_deref())?;
        let before = shelf.clone();
        let result = change(&mut shelf)?;
        if shelf == before {
            return Ok(result);
        }

        let mut file = tempfile::NamedTempFile::new_in(&self.dir).map_err(failed)?;
        file.write_all(shelf.to_json().as_bytes()).map_err(failed)?;
        file.as_file().sync_all().map_err(failed)?;
        // The lock stops other clients, but not an editor saving the file by hand.
        if self.read_bytes()? != original {
            return Err(ShelfError::Changed { file: self.file() });
        }
        file.persist(self.path()).map_err(|e| failed(e.error))?;
        Ok(result)
    }

    pub fn add(&self, new: Vec<NewPaint>) -> Result<Vec<AddOutcome>, ShelfError> {
        self.edit(|shelf| Ok(new.into_iter().map(|n| self.add_one(shelf, n)).collect()))
    }

    fn add_one(&self, shelf: &mut Shelf, new: NewPaint) -> AddOutcome {
        let paints = shelf.resolve(self.catalogue);
        let owned = |found: &[&ResolvedPaint]| found.iter().map(|p| (*p).clone()).collect();
        let (vendor, code) = match look_up(&paints, &new.paint) {
            Lookup::One(paint) if paint.owned => {
                return AddOutcome::AlreadyOwned {
                    paint: paint.clone(),
                };
            }
            Lookup::One(paint) => (paint.vendor.clone(), paint.code.clone()),
            Lookup::Several(found) => {
                return AddOutcome::Ambiguous {
                    matches: owned(&found),
                };
            }
            Lookup::None(closest) => {
                let taken = match (&new.paint.vendor, &new.paint.code) {
                    (Some(v), Some(c)) => paints.iter().find(|p| p.is_same(v, c)),
                    _ => None,
                };
                if let Some(paint) = taken {
                    // The code exists under another name, so one of the two is wrong.
                    return AddOutcome::Unknown {
                        missing: vec![],
                        closest: vec![paint.clone()],
                    };
                }
                let missing = missing_details(&new);
                match (new.paint.vendor.clone(), new.paint.code.clone()) {
                    (Some(vendor), Some(code)) if missing.is_empty() => (vendor, code),
                    _ => {
                        return AddOutcome::Unknown {
                            missing,
                            closest: owned(&closest),
                        };
                    }
                }
            }
        };
        let mut details = new.details;
        if !self
            .catalogue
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
        AddOutcome::Added {
            paint: self.find(shelf, &vendor, &code),
        }
    }

    pub fn update(&self, wanted: &PaintRef, change: PaintChange) -> Result<Updated, ShelfError> {
        if change == PaintChange::default() {
            return Err(ShelfError::Request(
                "nothing to change. Give owned, measured_colour or details".into(),
            ));
        }
        self.edit(|shelf| {
            let paints = shelf.resolve(self.catalogue);
            let before = match look_up(&paints, wanted) {
                Lookup::One(paint) => paint.clone(),
                other => return Err(ShelfError::Request(no_match_message(wanted, &other))),
            };
            let entry = shelf.entry_mut(&before.vendor, &before.code);
            entry.owned = change.owned.unwrap_or(entry.owned);
            if let Some(measured) = change.measured_colour {
                entry.measured_colour = measured;
            }
            if !change.details.is_empty() {
                entry.details.get_or_insert_default().update(change.details);
            }
            let after = self.find(shelf, &before.vendor, &before.code);
            Ok(Updated { before, after })
        })
    }

    fn find(&self, shelf: &Shelf, vendor: &str, code: &str) -> ResolvedPaint {
        let mut paints = shelf.resolve(self.catalogue);
        let index = paints.iter().position(|p| p.is_same(vendor, code));
        paints.swap_remove(index.expect("the entry was just written"))
    }
}

fn missing_details(new: &NewPaint) -> Vec<&'static str> {
    let given = |text: &Option<String>| text.as_deref().is_some_and(|t| !simplify(t).is_empty());
    let kind = new.details.product_type;
    let mut missing = Vec::new();
    if !given(&new.paint.vendor) {
        missing.push("vendor");
    }
    if !given(&new.paint.code) {
        missing.push("code");
    }
    if !given(&new.details.name) && !given(&new.paint.name) {
        missing.push("name");
    }
    if kind.is_none() {
        missing.push("product_type");
    }
    if kind.is_none_or(ProductType::is_mixable) && new.details.chart_colour.is_none() {
        missing.push("chart_colour");
    }
    missing
}

/// Holds the lock until the returned file is dropped.
fn lock(path: &Path) -> io::Result<File> {
    let file = OpenOptions::new().create(true).append(true).open(path)?;
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(TryLockError::Error(e)) => return Err(e),
            Err(TryLockError::WouldBlock) if start.elapsed() > LOCK_WAIT => {
                return Err(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    "another program is saving the shelf",
                ));
            }
            Err(TryLockError::WouldBlock) => thread::sleep(Duration::from_millis(20)),
        }
    }
}
