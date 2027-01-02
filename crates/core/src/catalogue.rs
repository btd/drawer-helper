//! Known vendor paints, and finding a paint by vendor, code or name.

use std::{
    borrow::Cow,
    collections::{HashMap, hash_map::Entry},
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock},
};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    colour::{Colour, Lab},
    file::{DataError, DataFile},
    learning::Learned,
    look::Look,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProductType {
    Matte,
    Satin,
    Metallic,
    Wash,
    Ink,
    Primer,
    Varnish,
    Effect,
    Speedpaint,
    Airbrush,
    Fluorescent,
    Other,
}

impl ProductType {
    pub const ALL: [Self; 12] = [
        Self::Matte,
        Self::Satin,
        Self::Metallic,
        Self::Wash,
        Self::Ink,
        Self::Primer,
        Self::Varnish,
        Self::Effect,
        Self::Speedpaint,
        Self::Airbrush,
        Self::Fluorescent,
        Self::Other,
    ];

    pub fn is_mixable(self) -> bool {
        matches!(self, Self::Matte | Self::Satin)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Matte => "matte",
            Self::Satin => "satin",
            Self::Metallic => "metallic",
            Self::Wash => "wash",
            Self::Ink => "ink",
            Self::Primer => "primer",
            Self::Varnish => "varnish",
            Self::Effect => "effect",
            Self::Speedpaint => "speedpaint",
            Self::Airbrush => "airbrush",
            Self::Fluorescent => "fluorescent",
            Self::Other => "other",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        Self::ALL
            .into_iter()
            .find(|t| t.name().eq_ignore_ascii_case(text))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CataloguePaint {
    pub vendor: String,
    pub code: String,
    pub name: String,
    pub range: String,
    pub product_type: ProductType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chart_colour: Option<Colour>,
    /// Used instead of the chart colour, where that is far from the real paint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimated_colour: Option<Colour>,
    /// What the estimate is based on, for example "Vallejo 72.752 Silver".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimated_from: Option<String>,
    /// Only if it is not that of its type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<Look>,
    #[serde(default)]
    pub discontinued: bool,
}

static BUILT_IN: LazyLock<Vec<CataloguePaint>> = LazyLock::new(|| {
    let lists: &[&str] = &include!(concat!(env!("OUT_DIR"), "/catalogue.rs"));
    let read = |text: &&str| -> Vec<CataloguePaint> {
        serde_json::from_str(text).expect("the built-in catalogue is valid")
    };
    lists.iter().flat_map(read).collect()
});

pub fn built_in() -> &'static [CataloguePaint] {
    &BUILT_IN
}

/// The user's own lists in the data folder, in the order of their names.
pub(crate) fn own_lists(data_folder: &Path) -> Result<Vec<PathBuf>, DataError> {
    let folder = data_folder.join("catalogue");
    let failed = |source| DataError::Read {
        file: folder.display().to_string(),
        source,
    };
    let files = match fs::read_dir(&folder) {
        Ok(files) => files,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(failed(e)),
    };
    let files = files.map(|file| Ok(file?.path()));
    let mut files: Vec<_> = files.collect::<io::Result<_>>().map_err(failed)?;
    files.retain(|file| file.extension().is_some_and(|e| e == "json"));
    files.sort();
    Ok(files)
}

/// The given paints together with the user's own lists. Of a paint in several lists, the last
/// one counts, so an own list corrects what is built in.
pub(crate) fn with_own_lists(
    known: &'static [CataloguePaint],
    data_folder: &Path,
) -> Result<Cow<'static, [CataloguePaint]>, DataError> {
    let files = own_lists(data_folder)?;
    if files.is_empty() {
        return Ok(Cow::Borrowed(known));
    }
    let mut paints = known.to_vec();
    let key = |p: &CataloguePaint| (p.vendor.trim().to_lowercase(), simple_code(&p.code));
    let mut places: HashMap<_, _> = paints.iter().map(key).zip(0..).collect();
    for path in files {
        let file = DataFile::new(path, "catalogue is");
        let Some(bytes) = file.read()? else {
            continue;
        };
        let own: Vec<CataloguePaint> =
            serde_json::from_slice(&bytes).map_err(|e| file.invalid(e.to_string()))?;
        for (index, paint) in own.into_iter().enumerate() {
            let key = key(&paint);
            if key.0.is_empty() || key.1.is_empty() {
                let problem = format!("paint {}: vendor and code must not be empty", index + 1);
                return Err(file.invalid(problem));
            }
            if paint.estimated_from.is_some() && paint.estimated_colour.is_none() {
                let name = format!("{} {}", paint.vendor, paint.code);
                let problem = format!("{name}: estimated_from needs estimated_colour");
                return Err(file.invalid(problem));
            }
            match places.entry(key) {
                Entry::Occupied(place) => paints[*place.get()] = paint,
                Entry::Vacant(place) => {
                    place.insert(paints.len());
                    paints.push(paint);
                }
            }
        }
    }
    Ok(Cow::Owned(paints))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ColourUsed {
    Chart,
    /// Of the catalogue, but not that of the maker.
    Estimated,
    /// Given by hand.
    Measured,
    Photo,
}

/// Everything known about a paint: catalogue, corrections and the user's shelf.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ResolvedPaint {
    pub vendor: String,
    pub code: String,
    pub name: String,
    pub range: Option<String>,
    pub product_type: ProductType,
    pub owned: bool,
    pub mixable: bool,
    pub chart_colour: Option<Colour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimated_colour: Option<Colour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimated_from: Option<String>,
    #[serde(skip_serializing_if = "Look::is_flat")]
    pub look: Look,
    /// Given by hand, otherwise worked out from photos.
    pub measured_colour: Option<Colour>,
    pub colour_used: Option<ColourUsed>,
    /// How many photos the colour from photos comes from.
    pub photos: usize,
    /// The colour used comes only from photos whose neutral area was estimated.
    pub rough: bool,
    pub discontinued: bool,
    /// The user uses paints of this type.
    pub in_use: bool,
    /// The user cannot get it.
    pub unavailable: bool,
    /// What measured mixes say about it.
    #[serde(skip)]
    pub learned: Option<Arc<Learned>>,
}

/// Paints that are made to be mixed with each other: a maker and its range.
#[derive(Clone, Debug)]
pub struct Series {
    pub vendor: String,
    pub range: String,
}

impl PartialEq for Series {
    fn eq(&self, other: &Self) -> bool {
        same_vendor(&self.vendor, &other.vendor) && simplify(&self.range) == simplify(&other.range)
    }
}

impl std::fmt::Display for Series {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", self.vendor, self.range)
    }
}

impl ResolvedPaint {
    /// Whether its colour was measured, by hand or in a photo.
    pub fn is_measured(&self) -> bool {
        let measured = [ColourUsed::Measured, ColourUsed::Photo];
        self.colour_used
            .is_some_and(|used| measured.contains(&used))
    }

    /// The measured colour if there is one, otherwise that of the catalogue.
    pub fn colour(&self) -> Option<&Colour> {
        let measured = self.measured_colour.as_ref();
        measured.or_else(|| self.catalogue_colour())
    }

    /// The best that is known without measuring: the estimate, or else the chart colour.
    pub fn catalogue_colour(&self) -> Option<&Colour> {
        let estimated = self.estimated_colour.as_ref();
        estimated.or(self.chart_colour.as_ref())
    }

    /// How a surface looks that is painted with this paint alone: measured or estimated. The chart
    /// of a paint that is not mixed says too little about it.
    pub fn painted(&self) -> Option<Lab> {
        let measured = self.measured_colour.as_ref();
        let known = measured.or(self.estimated_colour.as_ref());
        known.map(Colour::lab)
    }

    pub fn lab(&self) -> Option<Lab> {
        self.colour().map(Colour::lab)
    }

    /// `None` without a range. Such a paint is never mixed with another one.
    pub fn series(&self) -> Option<Series> {
        Some(Series {
            vendor: self.vendor.clone(),
            range: self.range.clone()?,
        })
    }

    /// Whether both can be in one mix.
    pub fn mixes_with(&self, other: &Self) -> bool {
        self.series().is_some_and(|own| other.series() == Some(own))
    }

    /// Leaves only what the catalogue and the shelf say.
    pub(crate) fn forget_photos(&mut self) {
        if self.colour_used == Some(ColourUsed::Photo) {
            self.measured_colour = None;
            self.colour_used = match (&self.estimated_colour, &self.chart_colour) {
                (Some(_), _) => Some(ColourUsed::Estimated),
                (None, Some(_)) => Some(ColourUsed::Chart),
                (None, None) => None,
            };
        }
        self.photos = 0;
        self.rough = false;
        self.learned = None;
    }

    /// Whether both are equal apart from what measured mixes say.
    pub(crate) fn is_equal_alone(&self, other: &Self) -> bool {
        let alone = |paint: &Self| Self {
            learned: None,
            ..paint.clone()
        };
        self == other || alone(self) == alone(other)
    }

    pub fn can_be_bought(&self) -> bool {
        !self.owned && !self.discontinued && !self.unavailable && self.in_use
    }

    pub fn is_same(&self, vendor: &str, code: &str) -> bool {
        same_vendor(&self.vendor, vendor) && simple_code(&self.code) == simple_code(code)
    }

    pub fn label(&self) -> String {
        format!("{} {} {}", self.vendor, self.code, self.name)
    }
}

pub(crate) fn same_vendor(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// Lower case letters and digits only, so "72.021" and "72 021" are equal.
pub(crate) fn simplify(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Like [`simplify`]. The Army Painter writes a "P" at the end of some codes in its shop.
pub(crate) fn simple_code(code: &str) -> String {
    let code = simplify(code);
    let number = code.strip_prefix("wp").and_then(|c| c.strip_suffix('p'));
    match number {
        Some(n) if n.chars().all(|c| c.is_ascii_digit()) && !n.is_empty() => format!("wp{n}"),
        _ => code,
    }
}

/// How a user names a paint: vendor with a code or a name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PaintRef {
    /// For example "Vallejo" or "The Army Painter". May be left out if the rest matches one paint only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vendor: Option<String>,
    /// Article code, for example "72.021".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// Full paint name, for example "Magic Blue".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl std::fmt::Display for PaintRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let parts: Vec<&str> = [&self.vendor, &self.code, &self.name]
            .into_iter()
            .flatten()
            .map(String::as_str)
            .collect();
        f.write_str(&parts.join(" "))
    }
}

#[derive(Debug, PartialEq)]
pub enum Lookup<'a> {
    One(&'a ResolvedPaint),
    Several(Vec<&'a ResolvedPaint>),
    /// No match, with the most similar paints.
    None(Vec<&'a ResolvedPaint>),
}

/// Owned paints if there are any, otherwise those of types that the user uses.
fn most_likely(found: Vec<&ResolvedPaint>) -> Vec<&ResolvedPaint> {
    for likely in [|p: &ResolvedPaint| p.owned, |p: &ResolvedPaint| p.in_use] {
        let some: Vec<_> = found.iter().copied().filter(|p| likely(p)).collect();
        if !some.is_empty() {
            return some;
        }
    }
    found
}

/// A code finds its paint always. Of several paints with one name, the most likely ones count.
pub fn look_up<'a>(paints: &'a [ResolvedPaint], wanted: &PaintRef) -> Lookup<'a> {
    let code = wanted.code.as_deref().map(simple_code).unwrap_or_default();
    let name = wanted.name.as_deref().map(simplify).unwrap_or_default();
    if code.is_empty() && name.is_empty() {
        return Lookup::None(Vec::new());
    }
    let in_vendor = |p: &&ResolvedPaint| match &wanted.vendor {
        Some(vendor) => same_vendor(&p.vendor, vendor),
        None => true,
    };
    let found: Vec<_> = paints
        .iter()
        .filter(in_vendor)
        .filter(|p| code.is_empty() || simple_code(&p.code) == code)
        .filter(|p| name.is_empty() || simplify(&p.name) == name)
        .collect();
    let found = if code.is_empty() {
        most_likely(found)
    } else {
        found
    };
    match found.as_slice() {
        [one] => Lookup::One(one),
        [] => Lookup::None(closest(paints.iter().filter(in_vendor), &code, &name)),
        _ => Lookup::Several(found),
    }
}

/// Finds a paint by its code or the end of it, at least two digits. Of several that fit, the most
/// likely ones count.
pub fn by_last_digits<'a>(paints: &'a [ResolvedPaint], typed: &str) -> Lookup<'a> {
    const FEWEST: usize = 2;
    let end = simple_code(typed);
    let number = end.strip_suffix('p');
    let number = number.filter(|n| n.chars().all(|c| c.is_ascii_digit()));
    let end = number.unwrap_or(&end);
    if end.chars().filter(char::is_ascii_digit).count() < FEWEST {
        return Lookup::None(Vec::new());
    }
    let codes = || paints.iter().map(|p| (p, simple_code(&p.code)));
    let is_whole = |code: &str| code == end || code.strip_prefix("wp") == Some(end);
    let whole: Vec<_> = codes().filter(|(_, code)| is_whole(code)).collect();
    let found = if whole.is_empty() {
        codes().filter(|(_, code)| code.ends_with(end)).collect()
    } else {
        whole
    };
    let found = most_likely(found.into_iter().map(|(paint, _)| paint).collect());
    match found.as_slice() {
        [] => Lookup::None(Vec::new()),
        [one] => Lookup::One(one),
        _ => Lookup::Several(found),
    }
}

/// Paints whose vendor, code, name, range or type contain every word of the query. Exact codes and
/// names come first, then current paints before discontinued ones.
pub fn search<'a>(paints: &'a [ResolvedPaint], query: &str) -> Vec<&'a ResolvedPaint> {
    search_with(paints, query, |_| String::new())
}

/// Like [`search`], with further words for each type, for example in another language.
pub fn search_with<'a>(
    paints: &'a [ResolvedPaint],
    query: &str,
    type_words: impl Fn(ProductType) -> String,
) -> Vec<&'a ResolvedPaint> {
    let words: Vec<String> = query.split_whitespace().map(simple_code).collect();
    let words: Vec<_> = words.into_iter().filter(|w| !w.is_empty()).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let whole = simple_code(query);
    let mut types: HashMap<ProductType, String> = HashMap::new();
    let mut found: Vec<_> = paints
        .iter()
        .filter(|p| {
            let range = p.range.as_deref().unwrap_or_default();
            let fields = [&p.vendor, &p.code, &p.name, range].map(simplify);
            let kind = types.entry(p.product_type).or_insert_with(|| {
                let kind = p.product_type;
                format!("{} {}", kind.name(), simplify(&type_words(kind)))
            });
            let fields = fields.iter().chain([&*kind]);
            simple_code(&p.code) == whole
                || words.iter().all(|w| fields.clone().any(|f| f.contains(w)))
        })
        .collect();
    found.sort_by_key(|p| {
        let exact = simple_code(&p.code) == whole || simplify(&p.name) == whole;
        (!exact, p.discontinued)
    });
    found
}

/// Those of types that the user uses, and how many others there are.
pub fn in_use_only(found: Vec<&ResolvedPaint>) -> (Vec<&ResolvedPaint>, usize) {
    let all = found.len();
    let used: Vec<_> = found.into_iter().filter(|p| p.in_use).collect();
    let left_out = all - used.len();
    (used, left_out)
}

fn closest<'a>(
    paints: impl Iterator<Item = &'a ResolvedPaint>,
    code: &str,
    name: &str,
) -> Vec<&'a ResolvedPaint> {
    const SHOWN: usize = 5;
    let mut scored: Vec<_> = paints
        .filter(|p| p.in_use || p.owned)
        .filter_map(|p| {
            let by_code = (!code.is_empty()).then(|| distance(code, &simplify(&p.code)));
            let by_name = (!name.is_empty()).then(|| {
                let own = simplify(&p.name);
                if own.contains(name) {
                    0.2
                } else {
                    distance(name, &own)
                }
            });
            let score = match (by_code, by_name) {
                (Some(a), Some(b)) => a.min(b),
                (Some(score), None) | (None, Some(score)) => score,
                (None, None) => return None,
            };
            (score <= 0.4).then_some((score, p))
        })
        .collect();
    scored.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.code.cmp(&b.1.code)));
    scored.into_iter().take(SHOWN).map(|(_, p)| p).collect()
}

/// Edit distance as a share of the longer text, from 0 (equal) to 1.
fn distance(a: &str, b: &str) -> f64 {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    let mut length = 0;
    for (i, x) in a.chars().enumerate() {
        length = i + 1;
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let replaced = diagonal + usize::from(x != *y);
            diagonal = row[j + 1];
            row[j + 1] = replaced.min(diagonal + 1).min(row[j] + 1);
        }
    }
    row[b.len()] as f64 / length.max(b.len()).max(1) as f64
}
