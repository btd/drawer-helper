//! Known vendor paints, and finding a paint by vendor, code or name.

use std::{collections::HashMap, sync::LazyLock};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::colour::{Colour, Lab};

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
    Contrast,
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
        Self::Contrast,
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
            Self::Contrast => "contrast",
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
    pub discontinued: bool,
}

static BUILT_IN: LazyLock<Vec<CataloguePaint>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../data/catalogue/vallejo.json"))
        .expect("the built-in catalogue is valid")
});

pub fn built_in() -> &'static [CataloguePaint] {
    &BUILT_IN
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ColourUsed {
    Chart,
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
    /// Given by hand, otherwise worked out from photos.
    pub measured_colour: Option<Colour>,
    pub colour_used: Option<ColourUsed>,
    /// How many photos the colour from photos comes from.
    pub photos: usize,
    /// The colour used comes only from photos whose neutral area was estimated.
    pub rough: bool,
    pub discontinued: bool,
}

impl ResolvedPaint {
    /// The measured colour if there is one, otherwise the chart colour.
    pub fn colour(&self) -> Option<&Colour> {
        self.measured_colour.as_ref().or(self.chart_colour.as_ref())
    }

    pub fn lab(&self) -> Option<Lab> {
        self.colour().map(Colour::lab)
    }

    pub fn is_same(&self, vendor: &str, code: &str) -> bool {
        same_vendor(&self.vendor, vendor) && simplify(&self.code) == simplify(code)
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

/// How a user names a paint: vendor with a code or a name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PaintRef {
    /// For example "Vallejo". May be left out if the rest matches one paint only.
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

pub fn look_up<'a>(paints: &'a [ResolvedPaint], wanted: &PaintRef) -> Lookup<'a> {
    let code = wanted.code.as_deref().map(simplify).unwrap_or_default();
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
        .filter(|p| code.is_empty() || simplify(&p.code) == code)
        .filter(|p| name.is_empty() || simplify(&p.name) == name)
        .collect();
    match found.as_slice() {
        [one] => Lookup::One(one),
        [] => Lookup::None(closest(paints.iter().filter(in_vendor), &code, &name)),
        _ => Lookup::Several(found),
    }
}

/// Finds a paint by its code or the end of it, at least two digits. Owned paints come first: the
/// others only count if no owned one fits.
pub fn by_last_digits<'a>(paints: &'a [ResolvedPaint], typed: &str) -> Lookup<'a> {
    const FEWEST: usize = 2;
    let end = simplify(typed);
    if end.chars().filter(char::is_ascii_digit).count() < FEWEST {
        return Lookup::None(Vec::new());
    }
    let codes = || paints.iter().map(|p| (p, simplify(&p.code)));
    let whole: Vec<_> = codes().filter(|(_, code)| *code == end).collect();
    let found = if whole.is_empty() {
        codes().filter(|(_, code)| code.ends_with(&end)).collect()
    } else {
        whole
    };
    let all: Vec<_> = found.into_iter().map(|(paint, _)| paint).collect();
    let owned: Vec<_> = all.iter().copied().filter(|p| p.owned).collect();
    let found = if owned.is_empty() { all } else { owned };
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
    let words: Vec<String> = query.split_whitespace().map(simplify).collect();
    let words: Vec<_> = words.into_iter().filter(|w| !w.is_empty()).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let whole = simplify(query);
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
            words.iter().all(|w| fields.clone().any(|f| f.contains(w)))
        })
        .collect();
    found.sort_by_key(|p| {
        let exact = simplify(&p.code) == whole || simplify(&p.name) == whole;
        (!exact, p.discontinued)
    });
    found
}

fn closest<'a>(
    paints: impl Iterator<Item = &'a ResolvedPaint>,
    code: &str,
    name: &str,
) -> Vec<&'a ResolvedPaint> {
    const SHOWN: usize = 5;
    let mut scored: Vec<_> = paints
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
