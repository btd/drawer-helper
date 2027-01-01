//! Where light falls on a miniature, and where its edges, raised parts and hollows are: from the
//! shape of a model, or guessed from light and dark in any other picture.

use std::{
    borrow::Cow,
    f32::consts::{PI, TAU},
};

use image::{RgbImage, RgbaImage, imageops};

use crate::{
    model::{Shape, cores, on_threads},
    reference::{Outline, each_pixel},
    stl::{Point, dot},
};

/// To the light, seen by the viewer: right, up, towards the viewer.
const LIGHT: Point = [-0.35, 0.80, 0.48];

// Distances are pixels of a shape at zoom 1.
const LEAST_DISTANCE: f32 = 1.5;
/// A neighbour that lies further in front or behind, as a multiple of the distance, belongs to
/// something else.
const JUMP: f32 = 4.0;
/// Paint does not run down over a larger step from one pixel to the next.
const STEP_DOWN: f32 = 6.0;
const EDGE_NEAR: f32 = 3.0;
const EDGE_WIDE: f32 = 9.0;
/// This share of the wide bend is not an edge, so that round fingertips have no line.
const ROUND: f32 = 0.30;
const EDGE: [f32; 2] = [0.22, 0.42];
const RAISED_NEAR: f32 = 6.0;
const RAISED_WIDE: f32 = 16.0;
const RAISED_BEND: f32 = 5.0;
const HOLLOW_NEAR: f32 = 7.0;
const HOLLOW_WIDE: f32 = 22.0;

// Radius of the soft copies, in pixels of a picture whose longer side has this many.
const SOFT_SIDE: f32 = 1600.0;
const SOFT: [f32; 3] = [1.0, 6.0, 16.0];

/// All from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub edge: f32,
    /// How far it stands out. More does not matter to a brush.
    pub raised: f32,
    pub hollow: f32,
    /// How much light it gets. Hollows get less.
    pub light: f32,
}

impl Place {
    pub(crate) fn saved(self) -> [u8; 4] {
        [self.edge, self.raised, self.hollow, self.light]
            .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
    }

    pub(crate) fn read(saved: [u8; 4]) -> Self {
        let [edge, raised, hollow, light] = saved.map(|v| f32::from(v) / 255.0);
        Self {
            edge,
            raised,
            hollow,
            light,
        }
    }
}

/// The relief of a picture, or of a rectangle in it.
#[derive(Clone, Debug)]
pub struct Relief {
    left: u32,
    top: u32,
    /// Belongs to an area of a picture of one size.
    is_guessed: bool,
    values: RgbaImage,
    /// Whether a pixel lies clearly in front of or behind the one above it. Empty without a shape.
    breaks: Vec<bool>,
}

/// A relief at the size of a picture.
pub(crate) struct SeenIn<'a> {
    relief: Cow<'a, Relief>,
    /// Size of a pixel of the picture in the relief, unless they are the same.
    by: Option<[f32; 2]>,
}

impl SeenIn<'_> {
    /// Whether the pixel belongs to another surface than the one above it.
    pub fn is_apart(&self, x: u32, y: u32) -> bool {
        let Some([across, down]) = self.by else {
            return self.relief.is_apart(x, y);
        };
        let row = |y: u32| ((y as f32 + 0.5) * down) as u32;
        let x = ((x as f32 + 0.5) * across) as u32;
        let above = y.checked_sub(1).map_or(0, row);
        (above + 1..=row(y)).any(|y| self.relief.is_apart(x, y))
    }

    pub fn at(&self, x: u32, y: u32) -> Option<Place> {
        let Some(by) = self.by else {
            return self.relief.at(x, y);
        };
        let (width, height) = self.relief.values.dimensions();
        let place = |v: u32, by: f32, size: u32| {
            let at = ((v as f32 + 0.5) * by - 0.5).clamp(0.0, (size - 1) as f32);
            (at as u32, (at as u32 + 1).min(size - 1), at.fract())
        };
        let (left, right, across) = place(x, by[0], width);
        let (top, bottom, down) = place(y, by[1], height);
        let mut sums = [0.0; 4];
        for (x, y, share) in [
            (left, top, (1.0 - across) * (1.0 - down)),
            (right, top, across * (1.0 - down)),
            (left, bottom, (1.0 - across) * down),
            (right, bottom, across * down),
        ] {
            let values = self.relief.values.get_pixel(x, y).0;
            for (sum, value) in sums.iter_mut().zip(values) {
                *sum += share * f32::from(value) / 255.0;
            }
        }
        let [edge, raised, hollow, light] = sums;
        Some(Place {
            edge,
            raised,
            hollow,
            light,
        })
    }
}

/// From 0 to 1 while `v` goes from `from` to `to`.
pub(crate) fn rise(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Relief {
    pub fn at(&self, x: u32, y: u32) -> Option<Place> {
        let (x, y) = (x.checked_sub(self.left)?, y.checked_sub(self.top)?);
        let saved = self.values.get_pixel_checked(x, y)?;
        Some(Place::read(saved.0))
    }

    fn is_apart(&self, x: u32, y: u32) -> bool {
        let at = y as usize * self.values.width() as usize + x as usize;
        self.breaks.get(at).is_some_and(|is_apart| *is_apart)
    }

    /// From the content of a shape file. `None` if there is none or it is damaged.
    pub fn read(shape: Option<&[u8]>, zoom: f64) -> Option<Self> {
        Some(Self::of_shape(&Shape::read(shape?).ok()?, zoom))
    }

    pub fn of_shape(shape: &Shape, zoom: f64) -> Self {
        const ROWS: usize = 16;
        let seen = Seen { shape, zoom };
        let bands: Vec<usize> = (0..shape.height).step_by(ROWS).collect();
        let values = on_threads(&bands, cores(), |first| {
            let rows = *first..(first + ROWS).min(shape.height);
            let places = rows.flat_map(|y| (0..shape.width).map(move |x| (x, y)));
            places
                .flat_map(|(x, y)| seen.place(x, y).map_or([0; 4], Place::saved))
                .collect::<Vec<u8>>()
        });
        let (width, height) = (shape.width as u32, shape.height as u32);
        let most = STEP_DOWN * zoom as f32;
        let apart = |(above, own): (&Option<f32>, &Option<f32>)| match (above, own) {
            (Some(above), Some(own)) => (above - own).abs() > most,
            _ => own.is_some(),
        };
        let first = vec![true; shape.width.min(shape.depths.len())];
        let below = shape.depths.iter().skip(shape.width);
        let pairs = shape.depths.iter().zip(below);
        Self {
            left: 0,
            top: 0,
            is_guessed: false,
            breaks: first.into_iter().chain(pairs.map(apart)).collect(),
            values: RgbaImage::from_raw(width, height, values.concat())
                .expect("every pixel has a value"),
        }
    }

    /// The same for a picture of another size.
    pub fn sized(&self, width: u32, height: u32) -> Cow<'_, Self> {
        if (width, height) == self.values.dimensions() {
            return Cow::Borrowed(self);
        }
        let filter = imageops::FilterType::Triangle;
        let seen = SeenIn {
            relief: Cow::Borrowed(self),
            by: Some([
                self.values.width() as f32 / width as f32,
                self.values.height() as f32 / height as f32,
            ]),
        };
        let rows = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
        let breaks = rows.map(|(x, y)| seen.is_apart(x, y));
        Cow::Owned(Self {
            left: 0,
            top: 0,
            is_guessed: false,
            breaks: if self.breaks.is_empty() {
                Vec::new()
            } else {
                breaks.collect()
            },
            values: imageops::resize(&self.values, width, height, filter),
        })
    }

    /// How it is seen in a picture of this size.
    pub(crate) fn seen_in(&self, width: u32, height: u32) -> SeenIn<'_> {
        let whole = self.values.dimensions();
        let is_part = self.left > 0 || self.top > 0 || self.is_guessed;
        let (relief, by) = if is_part || whole == (width, height) {
            (Cow::Borrowed(self), None)
        } else if 4 * width < 3 * whole.0 {
            (self.sized(width, height), None)
        } else {
            let by = [
                whole.0 as f32 / width as f32,
                whole.1 as f32 / height as f32,
            ];
            (Cow::Borrowed(self), Some(by))
        };
        SeenIn { relief, by }
    }

    /// Guessed for the inside of the outlines. `None` if they are empty.
    pub fn of_light(picture: &RgbImage, outlines: &[Outline]) -> Option<Self> {
        let (width, height) = picture.dimensions();
        let mut inside = Vec::new();
        each_pixel(outlines, (width, height), |at| inside.push(at as u32));
        let columns = || inside.iter().map(|at| at % width);
        let rows = || inside.iter().map(|at| at / width);
        let (left, right) = (columns().min()?, columns().max()?);
        let (top, bottom) = (rows().min()?, rows().max()?);
        let size = [right - left + 1, bottom - top + 1].map(|v| v as usize);
        let mut own = vec![0.0; size[0] * size[1]];
        let mut light = own.clone();
        for at in &inside {
            let (x, y) = (at % width, at / width);
            let place = (y - top) as usize * size[0] + (x - left) as usize;
            let [r, g, b] = picture.get_pixel(x, y).0.map(f32::from);
            own[place] = 1.0;
            light[place] = (0.30 * r + 0.59 * g + 0.11 * b) / 255.0;
        }
        stretch(&mut light, &own);
        let by = width.max(height) as f32 / SOFT_SIDE;
        let [near, soft, wide] = SOFT.map(|radius| {
            let radius = ((radius * by).round() as usize).max(1);
            let border = blur(&own, size, radius);
            let mut soft = blur(&light, size, radius);
            for (v, border) in soft.iter_mut().zip(border) {
                *v /= border.max(0.001);
            }
            soft
        });
        let places = own.iter().enumerate().flat_map(|(at, own)| {
            if *own == 0.0 {
                return [0; 4];
            }
            let v = near[at];
            let (ridge, wide) = (v - soft[at], v - wide[at]);
            Place {
                edge: rise(0.05, 0.13, ridge),
                raised: 2.4 * ridge.max(0.0) + 1.8 * wide.max(0.0) + 0.18 * v,
                hollow: rise(0.03, 0.20, -wide),
                // The middle of the light in a picture is the middle of the light on a shape.
                light: if v < 0.42 {
                    0.15 + (v - 0.05) * 1.14
                } else {
                    0.60 + (v - 0.42) * 0.66
                },
            }
            .saved()
        });
        Some(Self {
            left,
            top,
            is_guessed: true,
            breaks: Vec::new(),
            values: RgbaImage::from_raw(size[0] as u32, size[1] as u32, places.collect())
                .expect("every pixel has a value"),
        })
    }
}

/// Spreads the lightness of an area over the whole range, without its few darkest and lightest
/// pixels.
fn stretch(light: &mut [f32], own: &[f32]) {
    let mut sorted: Vec<f32> = light
        .iter()
        .zip(own)
        .filter(|(_, own)| **own > 0.0)
        .map(|(v, _)| *v)
        .collect();
    let mut at = |share: f32| {
        let at = (share * (sorted.len() - 1) as f32) as usize;
        *sorted.select_nth_unstable_by(at, f32::total_cmp).1
    };
    let (low, high) = (at(0.02), at(0.98));
    // An even area stays in the middle.
    let range = (high - low).max(0.1);
    let low = f32::midpoint(low, high) - range / 2.0;
    for (v, own) in light.iter_mut().zip(own) {
        *v = own * ((*v - low) / range).clamp(0.0, 1.0);
    }
}

/// Two passes of a running mean. The radius does not cost time.
fn blur(values: &[f32], [width, height]: [usize; 2], radius: usize) -> Vec<f32> {
    let share = 1.0 / (2 * radius + 1) as f32;
    let mut values = values.to_vec();
    let mut rows = values.clone();
    for _ in 0..2 {
        for (row, out) in values.chunks(width).zip(rows.chunks_mut(width)) {
            let mut sum: f32 = row.iter().take(radius).sum();
            for x in 0..width {
                sum += row.get(x + radius).unwrap_or(&0.0);
                if x > radius {
                    sum -= row[x - radius - 1];
                }
                out[x] = sum * share;
            }
        }
        let mut sums = vec![0.0; width];
        let change = |sums: &mut [f32], y: usize, by: f32| {
            for (sum, v) in sums.iter_mut().zip(&rows[y * width..]) {
                *sum += by * v;
            }
        };
        (0..radius.min(height)).for_each(|y| change(&mut sums, y, 1.0));
        for y in 0..height {
            if y + radius < height {
                change(&mut sums, y + radius, 1.0);
            }
            if y > radius {
                change(&mut sums, y - radius - 1, -1.0);
            }
            for (out, sum) in values[y * width..].iter_mut().zip(&sums) {
                *out = sum * share;
            }
        }
    }
    values
}

/// A shape and how much larger than at zoom 1 it is seen.
#[derive(Clone, Copy)]
pub(crate) struct Seen<'a> {
    pub shape: &'a Shape,
    pub zoom: f64,
}

/// How the directions of a surface change around a place. Positive is outwards.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bend {
    pub mean: f32,
    /// In the direction in which it bends most outwards.
    pub outwards: f32,
    /// In the direction in which it bends most, either way.
    pub most: f32,
}

impl Seen<'_> {
    fn is_inside(&self, x: i32, y: i32) -> bool {
        let inside = |v: i32, size: usize| usize::try_from(v).is_ok_and(|v| v < size);
        inside(x, self.shape.width) && inside(y, self.shape.height)
    }

    fn depth(&self, x: i32, y: i32) -> Option<(usize, f32)> {
        let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
        if x >= self.shape.width {
            return None;
        }
        let at = y * self.shape.width + x;
        Some((at, *self.shape.depths.get(at)?.as_ref()?))
    }

    /// The places at this distance that a bend is made of. `None` for those beside the picture.
    pub fn around(&self, x: usize, y: usize, distance: f32) -> impl Iterator<Item = Option<usize>> {
        let distance = (distance * self.zoom as f32).max(LEAST_DISTANCE);
        let (width, height) = (self.shape.width as i32, self.shape.height as i32);
        (0..8).map(move |direction| {
            let (sin, cos) = (direction as f32 * TAU / 8.0).sin_cos();
            let x = x as i32 + (cos * distance).round() as i32;
            let y = y as i32 + (sin * distance).round() as i32;
            let is_inside = (0..width).contains(&x) && (0..height).contains(&y);
            is_inside.then(|| (y * width + x) as usize)
        })
    }

    /// `None` where nothing is, or when no two opposite places belong to the same surface.
    pub fn bend(&self, x: usize, y: usize, distance: f32) -> Option<Bend> {
        const DIRECTIONS: i32 = 4;
        let distance = (distance * self.zoom as f32).max(LEAST_DISTANCE);
        let (x, y) = (x as i32, y as i32);
        let (_, own) = self.depth(x, y)?;
        let (mut sum, mut count) = (0.0, 0.0);
        let (mut outwards, mut most) = (0.0_f32, 0.0_f32);
        for direction in 0..DIRECTIONS {
            let (sin, cos) = (direction as f32 * PI / DIRECTIONS as f32).sin_cos();
            let beside = |way: f32| {
                let x = x + (cos * distance * way).round() as i32;
                let y = y + (sin * distance * way).round() as i32;
                let (at, depth) = self.depth(x, y)?;
                ((depth - own).abs() < distance * JUMP).then(|| self.shape.normals[at])
            };
            let Some((ahead, behind)) = beside(1.0).zip(beside(-1.0)) else {
                continue;
            };
            // Rows count downwards, directions of a surface upwards.
            let bend = (ahead[0] - behind[0]) * cos - (ahead[1] - behind[1]) * sin;
            sum += bend;
            count += 1.0;
            outwards = outwards.max(bend);
            if bend.abs() > most.abs() {
                most = bend;
            }
        }
        (count > 0.0).then_some(Bend {
            mean: sum / count,
            outwards,
            most,
        })
    }

    /// How far a place stands above its surroundings, as a share of the distance.
    fn raised(&self, x: usize, y: usize, distance: f32) -> f32 {
        const DIRECTIONS: i32 = 8;
        let distance = (distance * self.zoom as f32).max(LEAST_DISTANCE);
        let (x, y) = (x as i32, y as i32);
        let Some((_, own)) = self.depth(x, y) else {
            return 0.0;
        };
        let mut sum = 0.0;
        for direction in 0..DIRECTIONS {
            let (sin, cos) = (direction as f32 * TAU / DIRECTIONS as f32).sin_cos();
            for part in [0.5, 1.0] {
                let across = (cos * distance * part).round() as i32;
                let down = (sin * distance * part).round() as i32;
                // Nobody knows how the model goes on beside the picture. The opposite place alone
                // would make a slope look raised.
                if !(self.is_inside(x + across, y + down) && self.is_inside(x - across, y - down)) {
                    continue;
                }
                let there = self.depth(x + across, y + down);
                let below = there.map_or(distance, |(_, depth)| depth - own);
                sum += below.clamp(-1.5 * distance, 1.5 * distance);
            }
        }
        sum / (2 * DIRECTIONS) as f32 / distance
    }

    fn place(&self, x: usize, y: usize) -> Option<Place> {
        let (at, _) = self.depth(x as i32, y as i32)?;
        let length = dot(LIGHT, LIGHT).sqrt();
        let light = dot(self.shape.normals[at], LIGHT) / length;
        let outwards = |distance| self.bend(x, y, distance).map_or(0.0, |b| b.outwards);
        let mean = self.bend(x, y, RAISED_BEND).map_or(0.0, |b| b.mean);
        let edge = outwards(EDGE_NEAR) - ROUND * outwards(EDGE_WIDE);
        let near = self.raised(x, y, RAISED_NEAR).max(0.0);
        let wide = self.raised(x, y, RAISED_WIDE).max(0.0);
        let hollow = rise(0.05, 0.50, -self.raised(x, y, HOLLOW_NEAR)).max(rise(
            0.05,
            0.55,
            -self.raised(x, y, HOLLOW_WIDE),
        ));
        Some(Place {
            // Light hardly reaches edges that point down.
            edge: rise(EDGE[0], EDGE[1], edge) * (0.45 + 0.55 * rise(-0.3, 0.5, light)),
            raised: 1.6 * near + 1.1 * wide + 0.8 * mean.max(0.0) + 0.10 * light.max(0.0),
            hollow,
            light: (0.5 + 0.5 * light) * (1.0 - 0.45 * hollow),
        })
    }
}
