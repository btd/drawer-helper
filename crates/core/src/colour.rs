//! Colour values as the user writes them, and comparisons in CIELAB.

use std::borrow::Cow;

use palette::{
    FromColor, LinSrgb, Oklab, Srgb, color_difference::Ciede2000, convert::FromColorUnclamped,
    white_point::D65,
};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error as _};
use serde_json::{Value, json};

/// CIELAB with a D65 white point. All comparisons use this form.
pub type Lab = palette::Lab<D65, f64>;

/// A colour in the form it was given.
#[derive(Clone, Debug, PartialEq)]
pub enum Colour {
    Hex(String),
    Rgb([u8; 3]),
    Lab([f64; 3]),
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error(
    "cannot read {0} as a colour. Use hex \"#133C7D\", {{\"rgb\": [19, 60, 125]}} or {{\"lab\": [26.1, 11.0, -41.5]}}"
)]
pub struct ColourError(String);

impl Colour {
    pub fn parse(value: &Value) -> Result<Self, ColourError> {
        Self::read(value).ok_or_else(|| ColourError(value.to_string()))
    }

    fn read(value: &Value) -> Option<Self> {
        if let Some(text) = value.as_str() {
            return hex_channels(text).map(|_| Self::Hex(text.to_owned()));
        }
        let object = value.as_object().filter(|o| o.len() == 1)?;
        let (form, parts) = object.iter().next()?;
        let parts = parts.as_array().filter(|p| p.len() == 3)?;
        match form.as_str() {
            "rgb" => {
                let mut rgb = [0; 3];
                for (channel, part) in rgb.iter_mut().zip(parts) {
                    *channel = u8::try_from(part.as_u64()?).ok()?;
                }
                Some(Self::Rgb(rgb))
            }
            "lab" => {
                let mut lab = [0.0; 3];
                for (channel, part) in lab.iter_mut().zip(parts) {
                    *channel = part.as_f64()?;
                }
                let valid = (0.0..=100.0).contains(&lab[0])
                    && lab[1..].iter().all(|v| (-200.0..=200.0).contains(v));
                valid.then_some(Self::Lab(lab))
            }
            _ => None,
        }
    }

    pub fn lab(&self) -> Lab {
        match self {
            Self::Hex(text) => rgb_to_lab(hex_channels(text).expect("checked when parsed")),
            Self::Rgb(rgb) => rgb_to_lab(*rgb),
            Self::Lab([l, a, b]) => Lab::new(*l, *a, *b),
        }
    }

    fn to_value(&self) -> Value {
        match self {
            Self::Hex(text) => json!(text),
            Self::Rgb(rgb) => json!({ "rgb": rgb }),
            Self::Lab(lab) => json!({ "lab": lab }),
        }
    }
}

impl Serialize for Colour {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_value().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Colour {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::parse(&Value::deserialize(deserializer)?).map_err(D::Error::custom)
    }
}

impl JsonSchema for Colour {
    fn schema_name() -> Cow<'static, str> {
        "Colour".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "Hex \"#133C7D\", {\"rgb\": [19, 60, 125]} or CIELAB D65 {\"lab\": [26.1, 11.0, -41.5]}",
            "anyOf": [
                { "type": "string" },
                {
                    "type": "object",
                    "properties": { "rgb": { "type": "array", "items": { "type": "integer" } } },
                    "required": ["rgb"]
                },
                {
                    "type": "object",
                    "properties": { "lab": { "type": "array", "items": { "type": "number" } } },
                    "required": ["lab"]
                }
            ]
        })
    }
}

fn hex_channels(text: &str) -> Option<[u8; 3]> {
    let digits = text.trim();
    let digits = digits.strip_prefix('#').unwrap_or(digits);
    if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let wide = match digits.len() {
        3 => digits.chars().flat_map(|c| [c, c]).collect(),
        6 => digits.to_owned(),
        _ => return None,
    };
    let channel = |i: usize| u8::from_str_radix(&wide[i..i + 2], 16).ok();
    Some([channel(0)?, channel(2)?, channel(4)?])
}

fn rgb_to_lab([r, g, b]: [u8; 3]) -> Lab {
    Lab::from_color(Srgb::new(r, g, b).into_format::<f64>().into_linear())
}

/// CIEDE2000 colour difference.
pub fn delta_e(a: Lab, b: Lab) -> f64 {
    a.difference(b)
}

/// How far apart colours are that do not match. CIEDE2000 is made for small differences, and puts
/// strong blue in the wrong order. In Oklab, lightness counts too much for dark colours, so the
/// other two parts count twice.
pub fn large_difference(a: Lab, b: Lab) -> f64 {
    Uniform::of(a).distance(Uniform::of(b))
}

/// A colour in the form that `large_difference` compares.
#[derive(Clone, Copy)]
pub(crate) struct Uniform([f64; 3]);

impl Uniform {
    pub fn of(colour: Lab) -> Self {
        let colour = Oklab::<f64>::from_color_unclamped(colour);
        Self([100.0 * colour.l, 200.0 * colour.a, 200.0 * colour.b])
    }

    pub fn distance(self, other: Self) -> f64 {
        let parts = self.0.iter().zip(other.0);
        parts.map(|(a, b)| (a - b).powi(2)).sum::<f64>().sqrt()
    }
}

pub(crate) fn chroma(colour: Lab) -> f64 {
    colour.a.hypot(colour.b)
}

/// In degrees.
fn hue(colour: Lab) -> f64 {
    colour.b.atan2(colour.a).to_degrees().rem_euclid(360.0)
}

/// From one hue to another, the short way round, in degrees.
pub(crate) fn hue_turn(from: Lab, to: Lab) -> f64 {
    (hue(to) - hue(from) + 540.0).rem_euclid(360.0) - 180.0
}

/// Below this chroma a colour is a grey without a clear hue.
pub(crate) const GREY: f64 = 6.0;

/// The nearest colour a screen can show.
pub(crate) fn screen_rgb(lab: Lab) -> [u8; 3] {
    let rgb: Srgb<u8> = Srgb::<f64>::from_linear(LinSrgb::from_color(lab)).into_format();
    [rgb.red, rgb.green, rgb.blue]
}

/// The nearest colour a screen can show, as `#RRGGBB`.
pub fn screen_hex(lab: Lab) -> String {
    let [r, g, b] = screen_rgb(lab);
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Linear sRGB without limiting it to what a screen can show.
pub(crate) fn linear_rgb(lab: Lab) -> [f64; 3] {
    let rgb: LinSrgb<f64> = LinSrgb::from_color_unclamped(lab);
    [rgb.red, rgb.green, rgb.blue]
}

/// Whether a screen can show the colour. Allows for rounding at the edge.
pub fn fits_screen(lab: Lab) -> bool {
    linear_rgb(lab)
        .iter()
        .all(|v| (-1e-4..=1.0 + 1e-4).contains(v))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strength {
    Slightly,
    Plain,
    Much,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Lighter,
    Darker,
    MoreColourful,
    Duller,
    Pinker,
    Redder,
    MoreOrange,
    Yellower,
    Greener,
    Bluer,
    MorePurple,
}

impl Direction {
    pub const ALL: [Self; 11] = [
        Self::Lighter,
        Self::Darker,
        Self::MoreColourful,
        Self::Duller,
        Self::Pinker,
        Self::Redder,
        Self::MoreOrange,
        Self::Yellower,
        Self::Greener,
        Self::Bluer,
        Self::MorePurple,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Lighter => "lighter",
            Self::Darker => "darker",
            Self::MoreColourful => "more colourful",
            Self::Duller => "duller",
            Self::Pinker => "pinker",
            Self::Redder => "redder",
            Self::MoreOrange => "more orange",
            Self::Yellower => "yellower",
            Self::Greener => "greener",
            Self::Bluer => "bluer",
            Self::MorePurple => "more purple",
        }
    }
}

/// How a colour differs from another one: one to three parts, the largest first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Difference(pub Vec<(Strength, Direction)>);

impl std::fmt::Display for Difference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let words = self.0.iter().map(|(strength, direction)| {
            let word = direction.name();
            match strength {
                Strength::Slightly => format!("slightly {word}"),
                Strength::Plain => word.to_owned(),
                Strength::Much => format!("much {word}"),
            }
        });
        let words: Vec<String> = words.collect();
        match words.as_slice() {
            [rest @ .., last] if !rest.is_empty() => {
                write!(f, "{} and {last}", rest.join(", "))
            }
            _ => f.write_str(&words.join("")),
        }
    }
}

/// How `mix` differs from `target`, for example "duller and slightly darker".
pub fn describe_difference(target: Lab, mix: Lab) -> String {
    difference(target, mix).to_string()
}

/// How `mix` differs from `target`.
pub fn difference(target: Lab, mix: Lab) -> Difference {
    // Smaller steps than this are hard to see.
    const VISIBLE: f64 = 1.0;
    let lightness = mix.l - target.l;
    let colourfulness = chroma(mix) - chroma(target);
    let turn = hue_turn(target, mix);
    let hue_shift = if chroma(target) < GREY || chroma(mix) < GREY {
        0.0
    } else {
        2.0 * (chroma(mix) * chroma(target)).sqrt() * (turn / 2.0).to_radians().sin()
    };

    let mut parts = [
        (
            lightness.abs(),
            if lightness > 0.0 {
                Direction::Lighter
            } else {
                Direction::Darker
            },
        ),
        (
            colourfulness.abs(),
            if colourfulness > 0.0 {
                Direction::MoreColourful
            } else {
                Direction::Duller
            },
        ),
        (hue_shift.abs(), next_hue(hue(target), turn > 0.0)),
    ];
    parts.sort_by(|a, b| b.0.total_cmp(&a.0));
    let seen = parts
        .into_iter()
        .enumerate()
        .filter(|(i, (size, _))| *i == 0 || *size >= VISIBLE);
    let part = |(_, (size, direction))| {
        let strength = match size {
            s if s < 4.0 => Strength::Slightly,
            s if s < 12.0 => Strength::Plain,
            _ => Strength::Much,
        };
        (strength, direction)
    };
    Difference(seen.map(part).collect())
}

/// The hue a colour moves towards when its CIELAB hue angle grows or shrinks.
fn next_hue(hue: f64, grows: bool) -> Direction {
    const HUES: [(f64, Direction); 7] = [
        (0.0, Direction::Pinker),
        (35.0, Direction::Redder),
        (65.0, Direction::MoreOrange),
        (95.0, Direction::Yellower),
        (150.0, Direction::Greener),
        (265.0, Direction::Bluer),
        (315.0, Direction::MorePurple),
    ];
    // A hue that is almost reached already does not describe the direction.
    const REACHED: f64 = 12.0;
    let away = |angle: f64| {
        let turn = if grows { angle - hue } else { hue - angle };
        (turn - REACHED).rem_euclid(360.0)
    };
    HUES.iter()
        .min_by(|a, b| away(a.0).total_cmp(&away(b.0)))
        .map_or(Direction::Pinker, |(_, direction)| *direction)
}
