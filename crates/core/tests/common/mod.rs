#![allow(dead_code)]

pub mod knight;

use std::path::{Path, PathBuf};

use paint_core::{
    catalogue::{PaintRef, ResolvedPaint, built_in},
    colour::{Colour, Lab},
    measure::{MeasureRequest, ReferenceInput, TileInput},
    photo::Area,
    shelf::{NewPaint, ShelfStore},
    solver::Mixable,
};

/// Game Color paints the shelf tests use as the user's collection.
pub const SHELF: [&str; 11] = [
    "72.001", "72.005", "72.008", "72.021", "72.023", "72.051", "72.096", "72.098", "72.101",
    "72.118", "72.119",
];

/// A shelf of the size that a painter has after some miniatures: dark browns, oranges, reds and
/// greys, metallics and washes, but no paint made for weathering and no gloss varnish.
pub const PAINTER: [&str; 46] = [
    "72.001", "72.003", "72.004", "72.005", "72.008", "72.011", "72.013", "72.014", "72.015",
    "72.016", "72.019", "72.021", "72.023", "72.024", "72.025", "72.026", "72.028", "72.029",
    "72.030", "72.032", "72.035", "72.039", "72.043", "72.044", "72.045", "72.050", "72.051",
    "72.096", "72.098", "72.099", "72.101", "72.106", "72.112", "72.116", "72.118", "72.119",
    "72.120", "72.121", "72.052", "72.056", "72.059", "72.060", "73.200", "73.201", "70.520",
    "74.601",
];
pub const METALLICS: [&str; 4] = ["72.052", "72.056", "72.059", "72.060"];
pub const GLOSS_VARNISH: &str = "70.510";

pub fn painter() -> Vec<ResolvedPaint> {
    paints_with(&PAINTER)
}

pub fn painter_without_metallics() -> Vec<ResolvedPaint> {
    let mut codes = PAINTER.to_vec();
    codes.retain(|code| !METALLICS.contains(code));
    paints_with(&codes)
}

pub fn painter_with_gloss() -> Vec<ResolvedPaint> {
    let mut codes = PAINTER.to_vec();
    codes.push(GLOSS_VARNISH);
    paints_with(&codes)
}

pub fn paints_with(codes: &[&str]) -> Vec<ResolvedPaint> {
    let dir = tempfile::tempdir().unwrap();
    let store = ShelfStore::new(dir.path(), built_in());
    let new = |code: &&str| NewPaint {
        paint: PaintRef {
            code: Some((*code).into()),
            ..Default::default()
        },
        ..Default::default()
    };
    store.add(codes.iter().map(new).collect()).unwrap();
    store.paints().unwrap()
}

/// 60 fixed colours spread over the whole screen range, including greys.
pub fn test_colours() -> Vec<[u8; 3]> {
    let mut colours: Vec<[u8; 3]> = (0..8).map(|n| [n * 36; 3]).collect();
    let mut seed: u32 = 7;
    let mut next = || {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (seed >> 16) as u8
    };
    colours.extend((0..52).map(|_| [next(), next(), next()]));
    colours
}

pub fn lab(rgb: [u8; 3]) -> Lab {
    Colour::Rgb(rgb).lab()
}

/// Colours as paints of one series.
pub fn one_series(colours: &[Lab]) -> Vec<Mixable> {
    let mixable = |colour: &Lab| Mixable {
        colour: *colour,
        series: 0,
    };
    colours.iter().map(mixable).collect()
}

pub type Rgb = [u8; 3];

/// A photo of a card with a 5 × 5 grid of patches, made pixel by pixel.
pub struct Card {
    pub size: (u32, u32),
    background: Rgb,
    patches: Vec<([f64; 4], Rgb)>,
    light: Box<dyn Fn(f64, f64) -> [f64; 3]>,
}

/// The patch in one of the 5 × 5 cells.
pub fn cell(column: u32, row: u32) -> [f64; 4] {
    let (x, y) = (f64::from(column) * 0.2, f64::from(row) * 0.2);
    [x + 0.02, y + 0.02, x + 0.18, y + 0.18]
}

impl Card {
    pub fn new() -> Self {
        Self {
            size: (500, 500),
            background: [225; 3],
            patches: Vec::new(),
            light: Box::new(|_, _| [1.0; 3]),
        }
    }

    pub fn patch(mut self, area: [f64; 4], colour: Rgb) -> Self {
        self.patches.push((area, colour));
        self
    }

    /// Light in linear values for a place in the photo, for example a lamp with a yellow cast.
    pub fn light(mut self, light: impl Fn(f64, f64) -> [f64; 3] + 'static) -> Self {
        self.light = Box::new(light);
        self
    }

    pub fn draw(&self) -> image::RgbImage {
        image::RgbImage::from_fn(self.size.0, self.size.1, |px, py| {
            let x = (f64::from(px) + 0.5) / f64::from(self.size.0);
            let y = (f64::from(py) + 0.5) / f64::from(self.size.1);
            let inside = |a: &[f64; 4]| (a[0]..a[2]).contains(&x) && (a[1]..a[3]).contains(&y);
            let patch = self.patches.iter().rev().find(|(a, _)| inside(a));
            let colour = patch.map_or(self.background, |(_, c)| *c);
            let light = (self.light)(x, y);
            image::Rgb(std::array::from_fn(|i| {
                encode(linear(colour[i]) * light[i])
            }))
        })
    }

    pub fn save(&self, dir: &Path, name: &str) -> PathBuf {
        let path = dir.join(name);
        self.draw().save(&path).unwrap();
        path
    }
}

fn linear(value: u8) -> f64 {
    let v = f64::from(value) / 255.0;
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn encode(linear: f64) -> u8 {
    let v = linear.clamp(0.0, 1.0);
    let v = if v <= 0.003_130_8 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (v * 255.0).round() as u8
}

pub fn vallejo(code: &str) -> PaintRef {
    PaintRef {
        vendor: Some("Vallejo".into()),
        code: Some(code.into()),
        name: None,
    }
}

pub fn grey_reference(area: [f64; 4], value: u8) -> ReferenceInput {
    ReferenceInput {
        colour: Some(Colour::Rgb([value; 3])),
        area: Area(area),
        ..Default::default()
    }
}

pub fn paint_reference(area: [f64; 4], code: &str) -> ReferenceInput {
    ReferenceInput {
        paint: Some(vallejo(code)),
        area: Area(area),
        ..Default::default()
    }
}

pub fn tile(area: [f64; 4], code: &str) -> TileInput {
    TileInput {
        paint: Some(vallejo(code)),
        label: None,
        area: Area(area),
    }
}

pub fn request(
    photo: &Path,
    references: Vec<ReferenceInput>,
    tiles: Vec<TileInput>,
) -> MeasureRequest {
    MeasureRequest {
        photo: photo.to_owned(),
        references,
        tiles,
    }
}

pub fn store_in(dir: &Path) -> ShelfStore {
    ShelfStore::new(dir, built_in())
}

pub fn paint(store: &ShelfStore, code: &str) -> ResolvedPaint {
    let paints = store.paints().unwrap();
    paints.into_iter().find(|p| p.code == code).unwrap()
}

/// The colour of a pixel, from a random number source of its own.
pub type Fill = Box<dyn Fn(&mut Random) -> Lab>;

pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        let mut random = Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        random.unit();
        random.unit();
        random
    }

    /// From 0 to 1.
    pub fn unit(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }

    fn noise(&mut self, size: f64) -> f64 {
        ((0..6).map(|_| self.unit()).sum::<f64>() - 3.0) * size
    }
}

pub fn even(colour: Lab) -> Fill {
    tones(vec![(colour, 1.0)], 0.5)
}

/// Several colours in the given shares, mixed at random.
pub fn tones(colours: Vec<(Lab, f64)>, noise: f64) -> Fill {
    Box::new(move |random| {
        let mut place = random.unit();
        let hit = colours.iter().find(|(_, share)| {
            place -= share;
            place < 0.0
        });
        let c = hit.unwrap_or(&colours[colours.len() - 1]).0;
        Lab::new(
            c.l + random.noise(noise),
            c.a + random.noise(noise),
            c.b + random.noise(noise),
        )
    })
}

/// Light that changes gradually, as on a rendered cloak.
pub fn smooth(base: Lab) -> Fill {
    Box::new(move |random| {
        let light = random.unit();
        let colour = 0.7 + 0.3 * light;
        Lab::new(
            base.l - 20.0 + 40.0 * light.powf(1.3) + random.noise(1.0),
            base.a * colour + random.noise(1.0),
            base.b * colour + random.noise(1.0),
        )
    })
}

/// Lines, reflections or a neighbouring area: a share of the pixels has another colour.
pub fn dirty(fill: Fill, dirt: Lab, share: f64) -> Fill {
    Box::new(move |random| {
        if random.unit() < share {
            dirt
        } else {
            fill(random)
        }
    })
}

/// A picture made of filled boxes on light grey, later ones on top.
pub fn picture(dir: &Path, name: &str, size: (u32, u32), parts: &[([f64; 4], Fill)]) -> PathBuf {
    let image = image::RgbImage::from_fn(size.0, size.1, |px, py| {
        let x = (f64::from(px) + 0.5) / f64::from(size.0);
        let y = (f64::from(py) + 0.5) / f64::from(size.1);
        let inside = |a: &[f64; 4]| (a[0]..a[2]).contains(&x) && (a[1]..a[3]).contains(&y);
        let mut random = Random::new(u64::from(py) * u64::from(size.0) + u64::from(px) + 1);
        let colour = match parts.iter().rev().find(|(area, _)| inside(area)) {
            Some((_, fill)) => fill(&mut random),
            None => Lab::new(80.0, 0.0, 0.0),
        };
        let hex = paint_core::colour::screen_hex(colour);
        let channel = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).unwrap();
        image::Rgb([channel(1), channel(3), channel(5)])
    });
    let path = dir.join(name);
    image.save(&path).unwrap();
    path
}

/// The corners of a box as an outline.
pub fn outline([left, top, right, bottom]: [f64; 4]) -> Vec<Vec<f64>> {
    vec![
        vec![left, top],
        vec![right, top],
        vec![right, bottom],
        vec![left, bottom],
    ]
}
