#![allow(dead_code)]

use std::path::{Path, PathBuf};

use paint_core::{
    catalogue::{PaintRef, ResolvedPaint, built_in},
    colour::{Colour, Lab},
    measure::{MeasureRequest, ReferenceInput, TileInput},
    photo::Area,
    shelf::{NewPaint, ShelfStore},
};

/// Game Color paints the shelf tests use as the user's collection.
pub const SHELF: [&str; 11] = [
    "72.001", "72.005", "72.008", "72.021", "72.023", "72.051", "72.096", "72.098", "72.101",
    "72.118", "72.119",
];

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
