//! What effects are painted on: which area is on top at each pixel of a picture, its relief, and what
//! runs down over it.

use std::sync::{Arc, Mutex};

use image::{RgbImage, RgbaImage};

use crate::{
    effects::{RUNS, RUNS_FROM},
    model::{cores, on_threads},
    painting::{GRAIN_SIDE, primed},
    reference::{Outline, each_pixel},
    relief::{Place, Relief, rise},
    strokes::{Cover, Rect, Stroke},
};

/// Where nothing is outlined.
const NOTHING: u16 = u16::MAX;
/// A count of pixels is precise enough in a picture with this longer side.
const COUNT_SIDE: u32 = 700;
const ROWS: u32 = 32;

/// How much runs down to each pixel, from 0 to 255.
type Runs = Arc<Vec<u8>>;

#[derive(Debug)]
pub struct Ground {
    size: (u32, u32),
    /// The number of the area on top.
    tops: Vec<u16>,
    places: RgbaImage,
    /// Whether what runs down stops above a pixel.
    breaks: Vec<bool>,
    /// How far something runs down, in pixels.
    runs: f32,
    /// What runs down over the areas that were asked for last.
    known: Mutex<Option<(Vec<bool>, Runs)>>,
}

/// The number of the area on top of each pixel. Later areas lie on earlier ones.
fn tops(areas: &[&[Outline]], size: (u32, u32)) -> Vec<u16> {
    let mut tops = vec![NOTHING; size.0 as usize * size.1 as usize];
    for (number, outlines) in (0..NOTHING).zip(areas) {
        each_pixel(outlines, size, |at| tops[at] = number);
    }
    tops
}

/// How much of each area lies below the strokes, in pixels of a small copy of a picture with this
/// size. What is hidden by another area does not count.
pub fn below(areas: &[&[Outline]], strokes: &[Stroke], size: (u32, u32)) -> Vec<usize> {
    let by = f64::from(COUNT_SIDE) / f64::from(size.0.max(size.1).max(1));
    let small = |v: u32| ((f64::from(v) * by).round() as u32).max(1);
    let size = (small(size.0), small(size.1));
    let cover = Cover::of(strokes, size, Rect::whole(size));
    let mut counts = vec![0; areas.len()];
    for (at, top) in (0_u32..).zip(tops(areas, size)) {
        if top != NOTHING && cover.at(at % size.0, at / size.0) >= 0.5 {
            counts[usize::from(top)] += 1;
        }
    }
    counts
}

impl Ground {
    /// Of a picture with these areas. `relief` is that of the picture, if it has a shape, and `above`
    /// how far from above it is seen, in degrees.
    pub fn new(
        picture: &RgbImage,
        areas: &[&[Outline]],
        relief: Option<&Relief>,
        above: f64,
    ) -> Self {
        let size = picture.dimensions();
        let (width, height) = size;
        let mut tops = tops(areas, size);
        let (places, breaks) = match relief {
            Some(relief) => {
                let seen = relief.seen_in(width, height);
                let bands: Vec<u32> = (0..height).step_by(ROWS as usize).collect();
                let bands = on_threads(&bands, cores(), |first| {
                    let rows = *first..(first + ROWS).min(height);
                    let places = rows.flat_map(|y| (0..width).map(move |x| (x, y)));
                    let own = places.map(|(x, y)| {
                        let top = tops[(y * width + x) as usize];
                        let place = seen.at(x, y).filter(|_| top != NOTHING);
                        (place.map_or([0; 4], Place::saved), seen.is_apart(x, y))
                    });
                    own.unzip::<_, _, Vec<_>, Vec<_>>()
                });
                let (places, breaks): (Vec<_>, Vec<_>) = bands.into_iter().unzip();
                let places = places.concat();
                // An outline may reach over the border of the model.
                let beside = tops.iter_mut().zip(&places).filter(|(_, p)| **p == [0; 4]);
                beside.for_each(|(top, _)| *top = NOTHING);
                (places.into_flattened(), breaks.concat())
            }
            None => {
                let primed = primed(picture);
                let mut places = vec![[0; 4]; tops.len()];
                for (number, outlines) in (0..NOTHING).zip(areas) {
                    let Some(own) = Relief::of_light(&primed, outlines) else {
                        continue;
                    };
                    each_pixel(outlines, size, |at| {
                        let (x, y) = (at as u32 % width, at as u32 / width);
                        if let Some(place) = own.at(x, y).filter(|_| tops[at] == number) {
                            places[at] = place.saved();
                        }
                    });
                }
                // Nobody knows which areas go on below each other, so each one stops.
                let above = tops.iter().skip(width as usize).zip(&tops);
                let first = (0..width).map(|_| true);
                let breaks = first.chain(above.map(|(own, above)| own != above));
                (places.into_flattened(), breaks.collect())
            }
        };
        Self {
            size,
            tops,
            places: RgbaImage::from_raw(width, height, places).expect("every pixel has a value"),
            breaks,
            runs: RUNS / GRAIN_SIDE * width.max(height) as f32 * above.to_radians().cos() as f32,
            known: Mutex::new(None),
        }
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// The number of the area on top, if there is one.
    pub fn area(&self, x: u32, y: u32) -> Option<usize> {
        let top = self.tops[(y * self.size.0 + x) as usize];
        (top != NOTHING).then_some(usize::from(top))
    }

    pub(crate) fn place(&self, x: u32, y: u32) -> Place {
        Place::read(self.places.get_pixel(x, y).0)
    }

    /// How far something runs down that is this long when it is seen from the side.
    pub(crate) fn shortened(&self, length: f32) -> f32 {
        let whole = RUNS / GRAIN_SIDE * self.size.0.max(self.size.1) as f32;
        length * self.runs / whole
    }

    /// How much runs down to each pixel from the hollows above it. `goes` says for each area whether
    /// something runs over it.
    pub fn runs_down(&self, goes: &[bool]) -> Arc<Vec<u8>> {
        let mut known = self.known.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, runs)) = known.as_ref().filter(|(own, _)| own == goes) {
            return runs.clone();
        }
        let width = self.size.0 as usize;
        let mut runs = vec![0; self.tops.len()];
        let mut above = vec![0.0_f32; width];
        let less = 1.0 / self.runs.max(1.0);
        for (at, top) in self.tops.iter().enumerate() {
            let v = &mut above[at % width];
            if !goes.get(usize::from(*top)).is_some_and(|goes| *goes) {
                *v = 0.0;
                continue;
            }
            if self.breaks[at] {
                *v = 0.0;
            }
            let hollow = f32::from(self.places.as_raw()[4 * at + 2]) / 255.0;
            *v = (*v - less).max(rise(RUNS_FROM[0], RUNS_FROM[1], hollow));
            runs[at] = (*v * 255.0).round() as u8;
        }
        let runs = Arc::new(runs);
        *known = Some((goes.to_vec(), runs.clone()));
        runs
    }
}
