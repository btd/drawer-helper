//! Photos of printed pages, as a phone would take them. The same number gives the same photo.

use std::{
    f64::consts::{PI, TAU},
    path::{Path, PathBuf},
};

use image::{GrayImage, Rgb, RgbImage, codecs::jpeg::JpegEncoder, imageops};
use paint_core::sheet::{NOTE, SwatchSheet};

use super::{Random, encode, linear};

type Point = [f64; 2];
type Matrix = [[f64; 3]; 3];

pub const SIZE: [u32; 2] = [4032, 3024];
const PAGE: Point = [210.0, 297.0];
const BOX: f64 = 24.0;
/// What the cells of the grid in the corners of a page are.
pub const PRIMED: [usize; 4] = [0, 5, 30, 35];

/// The cell of the grid for a paint, by its place in the list.
pub fn cell_of(paint: usize) -> usize {
    (0..36).filter(|c| !PRIMED.contains(c)).nth(paint).unwrap()
}

pub fn middle(cell: usize) -> Point {
    let at = [cell % 6, cell / 6].map(|v| v as f64);
    [13.8 + at[0] * 31.68 + 12.0, 54.0 + at[1] * 39.0 + 12.0]
}

/// How a page is photographed.
#[derive(Clone, Debug)]
pub struct Shot {
    pub seed: u64,
    /// Share of the height or width of the photo that the page takes up.
    pub filled: f64,
    /// In degrees.
    pub turned: f64,
    pub tilted: f64,
    /// From which side it is seen when it is tilted.
    pub from: f64,
    /// Millimetres by which the middle of the page is off.
    pub bent: f64,
    /// Strength in the middle, and change to the right and downwards.
    pub light: [f64; 3],
    /// Of red, green and blue.
    pub tone: [f64; 3],
    /// In pixels.
    pub blurred: f64,
    pub noise: f64,
    /// Middle of a place on the page with a reflection, and its radius.
    pub glare: Option<(Point, f64)>,
    /// A coin or a thumb on the page.
    pub covered: Option<(Point, f64)>,
    /// Where the middle of the page is in the photo, from -1 to 1.
    pub at: Point,
}

impl Shot {
    /// Anything that FR-006 of feature 015 allows.
    pub fn new(seed: u64) -> Self {
        let mut random = Random::new(seed + 1);
        let mut from = |low: f64, high: f64| low + (high - low) * random.unit();
        Self {
            seed,
            filled: from(0.67, 0.95),
            turned: from(0.0, 360.0),
            tilted: from(0.0, 30.0),
            from: from(0.0, TAU),
            bent: from(-2.5, 2.5),
            light: [from(0.55, 0.85), from(-0.2, 0.2), from(-0.2, 0.2)],
            tone: [1.0, from(0.9, 1.0), from(0.65, 1.0)],
            blurred: from(0.5, 1.6),
            noise: 6.0,
            glare: None,
            covered: None,
            at: [0.0, 0.0],
        }
    }

    /// From straight above in even white light.
    pub fn plain(seed: u64) -> Self {
        Self {
            turned: 0.0,
            tilted: 0.0,
            bent: 0.0,
            light: [0.8, 0.0, 0.0],
            tone: [1.0; 3],
            blurred: 0.6,
            filled: 0.9,
            ..Self::new(seed)
        }
    }

    fn view_from(&self, distance: f64) -> Matrix {
        const FOCAL: f64 = 3000.0;
        let (sin, cos) = self.turned.to_radians().sin_cos();
        let (lean, upright) = self.tilted.to_radians().sin_cos();
        let (y, x) = self.from.sin_cos();
        let flat = 1.0 - upright;
        let tilt = [
            [upright + x * x * flat, x * y * flat, y * lean],
            [x * y * flat, upright + y * y * flat, -x * lean],
            [-y * lean, x * lean, upright],
        ];
        let turn = times(&tilt, &[[cos, -sin, 0.0], [sin, cos, 0.0], [0.0, 0.0, 1.0]]);
        let moved = [0, 1, 2].map(|i| [turn[i][0], turn[i][1], 0.0]);
        let mut moved = moved;
        moved[2][2] = distance;
        let [width, height] = SIZE.map(f64::from);
        let middle = [
            width / 2.0 * (1.0 + self.at[0]),
            height / 2.0 * (1.0 + self.at[1]),
        ];
        let lens = [
            [FOCAL, 0.0, middle[0]],
            [0.0, FOCAL, middle[1]],
            [0.0, 0.0, 1.0],
        ];
        let centred = [
            [1.0, 0.0, -PAGE[0] / 2.0],
            [0.0, 1.0, -PAGE[1] / 2.0],
            [0.0, 0.0, 1.0],
        ];
        times(&lens, &times(&moved, &centred))
    }

    /// From millimetres on a flat page to pixels.
    fn view(&self) -> Matrix {
        let [width, height] = SIZE.map(f64::from);
        let middle = [
            width / 2.0 * (1.0 + self.at[0]),
            height / 2.0 * (1.0 + self.at[1]),
        ];
        let corners = [[0.0, 0.0], [PAGE[0], 0.0], PAGE, [0.0, PAGE[1]]];
        let mut distance = 150.0;
        loop {
            let view = self.view_from(distance);
            let fits = corners.iter().all(|corner| {
                let [x, y] = through(&view, *corner);
                (x - middle[0]).abs() <= width / 2.0 * self.filled
                    && (y - middle[1]).abs() <= height / 2.0 * self.filled
            });
            if fits {
                return view;
            }
            distance *= 1.01;
        }
    }

    /// Where the middle of a cell is, as fractions of the photo.
    pub fn place_of(&self, cell: usize) -> Point {
        let [x, y] = middle(cell);
        let x = x - self.bend_at(y);
        let [x, y] = through(&self.view(), [x, y]);
        [x / f64::from(SIZE[0]), y / f64::from(SIZE[1])]
    }

    fn bend_at(&self, y: f64) -> f64 {
        self.bent * (y / PAGE[1] * PI).sin()
    }

    pub fn is_on_cell(&self, cell: usize, [x, y]: Point) -> bool {
        let back = inverse(&self.view());
        let [x, y] = through(&back, [x * f64::from(SIZE[0]), y * f64::from(SIZE[1])]);
        let [mx, my] = middle(cell);
        (x + self.bend_at(y) - mx).abs() < BOX / 2.0 && (y - my).abs() < BOX / 2.0
    }
}

fn times(a: &Matrix, b: &Matrix) -> Matrix {
    [0, 1, 2].map(|i| [0, 1, 2].map(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
}

fn through(m: &Matrix, [x, y]: Point) -> Point {
    let [u, v, w] = m.map(|[a, b, c]| a * x + b * y + c);
    [u / w, v / w]
}

fn inverse(m: &Matrix) -> Matrix {
    let minor = |i: usize, j: usize| {
        let (a, b, c, d) = ((i + 1) % 3, (i + 2) % 3, (j + 1) % 3, (j + 2) % 3);
        m[a][c] * m[b][d] - m[a][d] * m[b][c]
    };
    let size: f64 = (0..3).map(|j| m[0][j] * minor(0, j)).sum();
    [0, 1, 2].map(|i| [0, 1, 2].map(|j| minor(j, i) / size))
}

/// A page with the colours of its 36 cells. Cells without a colour are not painted.
pub struct Painted<'a> {
    pub page: &'a GrayImage,
    pub colours: [Option<[u8; 3]>; 36],
}

impl Painted<'_> {
    /// Light that the page reflects at this place. The brush does not follow the lines exactly.
    fn at(&self, [x, y]: Point, lines: &[f64; 256]) -> [f64; 3] {
        let (column, row) = ((x - 13.8) / 31.68, (y - 54.0) / 39.0);
        if (0.0..6.0).contains(&column) && (0.0..6.0).contains(&row) {
            let cell = row as usize * 6 + column as usize;
            let [mx, my] = middle(cell);
            let edge = BOX / 2.0 - 0.4;
            let inside = (x - mx).abs() < edge + 0.9 * (y * 1.7).sin()
                && (y - my).abs() < edge + 0.9 * (x * 1.3).sin();
            if let (true, Some(colour)) = (inside, self.colours[cell]) {
                return colour.map(linear);
            }
        }
        let (width, height) = self.page.dimensions();
        let px = (x / PAGE[0] * f64::from(width)) as u32;
        let py = (y / PAGE[1] * f64::from(height)) as u32;
        let printed = self.page.get_pixel(px.min(width - 1), py.min(height - 1)).0[0];
        [0.86, 0.87, 0.88].map(|paper| 0.02 + (paper - 0.02) * lines[usize::from(printed)])
    }
}

/// Pages on a wooden table with stripes. Later ones lie on top.
pub fn take(shots: &[(&Shot, &Painted)]) -> RgbImage {
    let first = shots[0].0;
    let lines: [f64; 256] = std::array::from_fn(|v| linear(v as u8));
    let views: Vec<_> = shots
        .iter()
        .map(|(s, p)| (inverse(&s.view()), *s, *p))
        .collect();
    let [width, height] = SIZE.map(f64::from);
    let screen: Vec<u8> = (0..=4096).map(|v| encode(f64::from(v) / 4096.0)).collect();
    let sharp = RgbImage::from_fn(SIZE[0], SIZE[1], |px, py| {
        let (x, y) = (f64::from(px) + 0.5, f64::from(py) + 0.5);
        let on_page = views.iter().rev().find_map(|(back, shot, painted)| {
            let [x, y] = through(back, [x, y]);
            let x = x + shot.bend_at(y);
            let inside = (0.0..PAGE[0]).contains(&x) && (0.0..PAGE[1]).contains(&y);
            inside.then(|| {
                let near = |(at, radius): &(Point, f64)| (x - at[0]).hypot(y - at[1]) < *radius;
                if shot.glare.as_ref().is_some_and(near) {
                    [3.0; 3]
                } else if shot.covered.as_ref().is_some_and(near) {
                    [0.45, 0.28, 0.2]
                } else {
                    painted.at([x, y], &lines)
                }
            })
        });
        let seen = on_page.unwrap_or_else(|| {
            let wave = (y * 0.11).sin() + (x * 0.016 + y * 0.006).sin();
            [0.18, 0.1, 0.045].map(|v| v * (1.0 + 0.25 * wave))
        });
        let [middle, right, down] = first.light;
        let light =
            middle * (1.0 + right * (2.0 * x / width - 1.0) + down * (2.0 * y / height - 1.0));
        Rgb(std::array::from_fn(|i| {
            let value = (seen[i] * light * first.tone[i]).min(1.0);
            screen[(value * 4096.0) as usize]
        }))
    });
    let mut photo = imageops::fast_blur(&sharp, first.blurred as f32);
    let mut random = Random::new(first.seed + 1000);
    for pixel in photo.pixels_mut() {
        let noise = (random.unit() + random.unit() - 1.0) * first.noise;
        for value in &mut pixel.0 {
            *value = (f64::from(*value) + noise).round().clamp(0.0, 255.0) as u8;
        }
    }
    photo
}

/// Writes it as a phone does.
pub fn save(photo: &RgbImage, dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    let mut bytes = Vec::new();
    let encoder = JpegEncoder::new_with_quality(&mut bytes, 88);
    photo.write_with_encoder(encoder).unwrap();
    std::fs::write(&path, bytes).unwrap();
    path
}

/// The colour of a correctly painted place for 74.601.
pub const GREY_PRIMER: [u8; 3] = [0xC0, 0xC0, 0xC2];

/// A photo of a printed page with these Vallejo paints and the primer 74.601. Boxes without a
/// colour are not painted.
pub fn photo_of_sheet(paints: &[(&str, Option<[u8; 3]>)], shot: &Shot) -> RgbImage {
    photo_with_primer(Some(GREY_PRIMER), paints, shot)
}

/// Paints with their drops, and the colour in the box.
pub type MixOnSheet<'a> = (&'a [(&'a str, u8)], Option<[u8; 3]>);

/// Like `photo_of_sheet`, with mixes after the paints.
pub fn photo_with_mixes(
    paints: &[(&str, Option<[u8; 3]>)],
    mixes: &[MixOnSheet],
    shot: &Shot,
) -> RgbImage {
    photo_of_all(Some(GREY_PRIMER), paints, mixes, shot)
}

/// Without a colour the corners are not primed.
pub fn photo_with_primer(
    primer: Option<[u8; 3]>,
    paints: &[(&str, Option<[u8; 3]>)],
    shot: &Shot,
) -> RgbImage {
    photo_of_all(primer, paints, &[], shot)
}

fn photo_of_all(
    primer: Option<[u8; 3]>,
    paints: &[(&str, Option<[u8; 3]>)],
    mixes: &[MixOnSheet],
    shot: &Shot,
) -> RgbImage {
    let dir = tempfile::tempdir().unwrap();
    let store = super::store_in(dir.path());
    let sheet = SwatchSheet {
        primer: super::paint(&store, "74.601"),
        paints: paints
            .iter()
            .map(|(code, _)| super::paint(&store, code))
            .collect(),
        mixes: mixes
            .iter()
            .map(|(parts, _)| super::ingredients(&store, parts))
            .collect(),
        added: Vec::new(),
        note: NOTE.into(),
    };
    let mut colours = [None; 36];
    for cell in PRIMED {
        colours[cell] = primer;
    }
    let of_paints = paints.iter().map(|(_, colour)| *colour);
    let of_mixes = mixes.iter().map(|(_, colour)| *colour);
    for (number, colour) in of_paints.chain(of_mixes).enumerate() {
        colours[cell_of(number)] = colour;
    }
    let page = sheet.page(0).unwrap();
    take(&[(
        shot,
        &Painted {
            page: &page,
            colours,
        },
    )])
}
