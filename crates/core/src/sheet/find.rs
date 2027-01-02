//! Finds a printed page in a photo: first its code, which says what is on it, then the four discs
//! in its corners, which say where everything is.

use std::f64::consts::PI;

use image::{GrayImage, Luma, RgbImage, imageops};

use super::{
    Content,
    code::{self, CodeProblem, Printed},
    page::{self, BOX, CODE, DISC, DISCS, PAGE},
};
use crate::{message::SheetProblem, photo::Area, swatches::PaintId};

/// The photo is searched at this size at most.
const LONGEST: u32 = 4032;
/// A code that was not found is looked for again in a sharpened and in a smaller photo.
const ATTEMPTS: [(u32, Option<f32>); 4] = [
    (LONGEST, None),
    (LONGEST, Some(2.4)),
    (LONGEST, Some(3.6)),
    (2800, None),
];
/// A small photo is not enlarged more than this, because there is nothing more in it.
const ENLARGED: f64 = 2.0;
/// A pixel of a disc is darker than this share of what is around it.
const DARK: f64 = 0.6;
/// Area of a disc compared with the expected one. On a tilted page, the far ones are small and the
/// near ones large.
const DISC_AREA: std::ops::Range<f64> = 0.15..4.5;
/// Shorter to longer axis of a disc that is seen from the side.
const DISC_AXES: f64 = 0.4;
/// Share of the ellipse with the same spread that a disc fills.
const DISC_FILLED: f64 = 0.93;
/// Most millimetres between the corners of the code and where the discs say they are.
const CODE_OFF: f64 = 5.0;
/// Side of the place between two boxes where the paper is looked at.
const PAPER: f64 = 6.0;
/// From the middle of a box to the middle of the space beside it.
const BESIDE: f64 = 15.84;

/// A page in a photo. Areas are the largest upright squares inside of what they stand for.
#[derive(Clone, Debug)]
pub struct Page {
    pub primer: PaintId,
    pub primer_places: [Place; 4],
    /// In the order of the page.
    pub boxes: Vec<(Content, Place)>,
}

#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub area: Area,
    /// Paper on the left and on the right.
    pub beside: [Area; 2],
}

type Point = [f64; 2];

struct Code {
    /// From the top left one clockwise.
    corners: [Point; 4],
    printed: Printed,
}

pub fn find(photo: &RgbImage) -> Result<Page, SheetProblem> {
    let longest = photo.width().max(photo.height());
    let grey = imageops::grayscale(photo);
    let grey = if longest > LONGEST {
        resized(&grey, f64::from(LONGEST) / f64::from(longest))
    } else {
        grey
    };
    let Some(Code { corners, printed }) = find_code(&grey)? else {
        return Err(if has_discs_of_a_page(&grey) {
            SheetProblem::Unreadable
        } else {
            SheetProblem::NoSheet
        });
    };
    let view = place(&grey, &corners).ok_or(SheetProblem::CornerMissing)?;
    let size = [f64::from(grey.width()), f64::from(grey.height())];
    let place = |middle| Place {
        area: square(&view, middle, BOX, size),
        beside: [-BESIDE, BESIDE]
            .map(|off| square(&view, [middle[0] + off, middle[1]], PAPER, size)),
    };
    let paints = printed.paints.into_iter().map(Content::Paint);
    let contents = paints.chain(printed.mixes.into_iter().map(Content::Mix));
    Ok(Page {
        primer: printed.primer,
        primer_places: page::primer_boxes().map(place),
        boxes: contents.zip(page::content_boxes().map(place)).collect(),
    })
}

fn resized(image: &GrayImage, by: f64) -> GrayImage {
    let [width, height] =
        [image.width(), image.height()].map(|v| ((f64::from(v) * by).round() as u32).max(1));
    imageops::resize(image, width, height, imageops::Triangle)
}

// The code

/// `None` if there is no readable code
/// of this program.
fn find_code(grey: &GrayImage) -> Result<Option<Code>, SheetProblem> {
    let longest = f64::from(grey.width().max(grey.height()));
    for (size, sharpened) in ATTEMPTS {
        let by = (f64::from(size) / longest).min(ENLARGED);
        let scaled = (by != 1.0).then(|| resized(grey, by));
        let scaled = scaled.as_ref().unwrap_or(grey);
        let sharp = sharpened.map(|radius| sharpen(scaled, radius));
        let shown = sharp.as_ref().unwrap_or(scaled);
        let mut found = Vec::new();
        let mut problem = None;
        let (width, height) = (shown.width() as usize, shown.height() as usize);
        let mut prepared = rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| {
            shown.as_raw()[y * width + x]
        });
        for grid in prepared.detect_grids() {
            let Ok((_, text)) = grid.decode() else {
                continue;
            };
            match code::read(&text) {
                Ok(printed) => {
                    let corners = grid
                        .bounds
                        .map(|b| [f64::from(b.x) / by, f64::from(b.y) / by]);
                    found.push(Code { corners, printed });
                }
                Err(CodeProblem::Other) => {}
                Err(CodeProblem::Newer) => problem = Some(SheetProblem::NewerSheet),
                Err(CodeProblem::Damaged) => problem = Some(SheetProblem::Unreadable),
            }
        }
        if found.len() > 1 {
            return Err(SheetProblem::SeveralSheets);
        }
        if let Some(found) = found.pop() {
            return Ok(Some(found));
        }
        if let Some(problem) = problem {
            return Err(problem);
        }
    }
    Ok(None)
}

fn sharpen(image: &GrayImage, radius: f32) -> GrayImage {
    const STRENGTH: f64 = 3.0;
    let soft = imageops::fast_blur(image, 0.8);
    let around = imageops::fast_blur(&soft, radius);
    let mut sharp = soft;
    for (own, Luma([around])) in sharp.pixels_mut().zip(around.pixels()) {
        let value = f64::from(own.0[0]);
        let value = value + STRENGTH * (value - f64::from(*around));
        own.0[0] = value.clamp(0.0, 255.0) as u8;
    }
    sharp
}

// The discs

/// How the page lies in the photo, from the corners of its code.
fn place(grey: &GrayImage, code_corners: &[Point; 4]) -> Option<View> {
    let [left, top, side] = CODE;
    let printed = [
        [left, top],
        [left + side, top],
        [left + side, top + side],
        [left, top + side],
    ];
    let rough = View::fit(&printed, code_corners)?;
    let sides = (0..4).map(|i| distance(code_corners[i], code_corners[(i + 1) % 4]));
    let scale = sides.sum::<f64>() / 4.0 / side;
    let discs = discs(grey, DISC * scale);
    let middle = [left + side / 2.0, top + side / 2.0];
    // The code is small, so its corners say less and less about places that are farther away.
    let near = |disc: usize, share: f64| {
        let expected = rough.at(DISCS[disc]);
        let most = share * distance(DISCS[disc], middle) * scale;
        let discs = discs.iter().map(|d| d.middle);
        discs.filter(move |d| distance(*d, expected) < most)
    };
    let first = rough.at(DISCS[0]);
    let first = near(0, 0.25)
        .min_by(|a, b| distance(*a, first).total_cmp(&distance(*b, first)))
        .filter(|found| distance(*found, first) < 8.0 * scale)?;
    let others = |disc, share| -> Vec<Point> {
        near(disc, share)
            .filter(|d| distance(*d, first) > 20.0 * scale)
            .collect()
    };
    let (top_left, bottom_right, bottom_left) = (others(1, 0.5), others(2, 0.5), others(3, 0.6));
    let mut best: Option<(f64, View)> = None;
    for a in &top_left {
        for b in &bottom_right {
            for c in &bottom_left {
                let Some(view) = View::fit(&DISCS, &[first, *a, *b, *c]) else {
                    continue;
                };
                let off = printed.iter().zip(code_corners);
                let off = off.map(|(p, seen)| distance(view.at(*p), *seen) / scale);
                let off = off.fold(0.0, f64::max);
                if off <= CODE_OFF && best.as_ref().is_none_or(|(least, _)| off < *least) {
                    best = Some((off, view));
                }
            }
        }
    }
    best.map(|(_, view)| view)
}

struct Disc {
    middle: Point,
    area: f64,
}

/// Dark round spots of about this radius.
fn discs(grey: &GrayImage, radius: f64) -> Vec<Disc> {
    let (width, height) = (grey.width() as usize, grey.height() as usize);
    let dark = darker_than_around(grey, (radius * 3.0) as usize);
    let mut seen = vec![false; width * height];
    let mut found = Vec::new();
    let mut open = Vec::new();
    for start in 0..width * height {
        if seen[start] || !dark[start] {
            continue;
        }
        seen[start] = true;
        open.push(start);
        let mut spot = Spot::default();
        while let Some(at) = open.pop() {
            let (x, y) = (at % width, at / width);
            spot.add(x as f64, y as f64);
            let beside = [
                (x > 0).then(|| at - 1),
                (x + 1 < width).then(|| at + 1),
                (y > 0).then(|| at - width),
                (y + 1 < height).then(|| at + width),
            ];
            for next in beside.into_iter().flatten() {
                if dark[next] && !seen[next] {
                    seen[next] = true;
                    open.push(next);
                }
            }
        }
        found.extend(spot.disc(radius));
    }
    found
}

/// Sums of the places of pixels that touch each other.
#[derive(Default)]
struct Spot {
    count: f64,
    sum: Point,
    /// Of x², y² and xy.
    squares: [f64; 3],
}

impl Spot {
    fn add(&mut self, x: f64, y: f64) {
        self.count += 1.0;
        self.sum[0] += x;
        self.sum[1] += y;
        self.squares[0] += x * x;
        self.squares[1] += y * y;
        self.squares[2] += x * y;
    }

    fn disc(&self, radius: f64) -> Option<Disc> {
        let area = self.count;
        if !DISC_AREA.contains(&(area / (PI * radius * radius))) {
            return None;
        }
        let [x, y] = self.sum.map(|v| v / area);
        let [xx, yy, xy] = self.squares.map(|v| v / area);
        let (xx, yy, xy) = (xx - x * x, yy - y * y, xy - x * y);
        let root = ((xx - yy).powi(2) + 4.0 * xy * xy).sqrt();
        let (long, short) = ((xx + yy + root) / 2.0, (xx + yy - root) / 2.0);
        let ellipse = 4.0 * PI * (long * short).sqrt();
        let is_disc = short / long >= DISC_AXES && area / ellipse >= DISC_FILLED;
        is_disc.then_some(Disc {
            middle: [x + 0.5, y + 0.5],
            area,
        })
    }
}

/// Compares each pixel with the mean of a square around it.
fn darker_than_around(grey: &GrayImage, reach: usize) -> Vec<bool> {
    let (width, height) = (grey.width() as usize, grey.height() as usize);
    let values = grey.as_raw();
    // Sum of everything above and to the left.
    let mut sums = vec![0_u32; (width + 1) * (height + 1)];
    for y in 0..height {
        let mut row = 0;
        for x in 0..width {
            row += u32::from(values[y * width + x]);
            sums[(y + 1) * (width + 1) + x + 1] = sums[y * (width + 1) + x + 1] + row;
        }
    }
    let mut dark = Vec::with_capacity(width * height);
    for y in 0..height {
        let (top, bottom) = (y.saturating_sub(reach), (y + reach + 1).min(height));
        let (top_row, bottom_row) = (top * (width + 1), bottom * (width + 1));
        for x in 0..width {
            let (left, right) = (x.saturating_sub(reach), (x + reach + 1).min(width));
            let sum = sums[bottom_row + right] + sums[top_row + left]
                - sums[top_row + right]
                - sums[bottom_row + left];
            let mean = f64::from(sum) / ((right - left) * (bottom - top)) as f64;
            dark.push(f64::from(values[y * width + x]) < mean * DARK);
        }
    }
    dark
}

// A page whose code cannot be read

/// Whether four discs are the corners of a page with empty edges and something like a code in its
/// place.
fn has_discs_of_a_page(grey: &GrayImage) -> bool {
    /// More round spots than this are a pattern, and the best ones are enough.
    const MOST: usize = 24;
    /// Share of the longer side of the photo that the page is assumed to take up. The range for the
    /// area of a disc covers everything from a third to the whole side.
    const FILLED: f64 = 0.65;
    let longest = f64::from(grey.width().max(grey.height()));
    let radius = DISC * longest * FILLED / PAGE[1];
    if radius < 2.0 {
        return false;
    }
    let mut discs = discs(grey, radius);
    discs.sort_by(|a, b| b.area.total_cmp(&a.area));
    discs.truncate(MOST);
    let count = discs.len();
    for a in 0..count {
        for b in a + 1..count {
            for c in b + 1..count {
                for d in c + 1..count {
                    let four = [&discs[a], &discs[b], &discs[c], &discs[d]];
                    if is_page(grey, four) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn is_page(grey: &GrayImage, mut corners: [&Disc; 4]) -> bool {
    let middle = [0, 1].map(|i| corners.iter().map(|d| d.middle[i]).sum::<f64>() / 4.0);
    let angle = |d: &Disc| (d.middle[1] - middle[1]).atan2(d.middle[0] - middle[0]);
    corners.sort_by(|a, b| angle(a).total_cmp(&angle(b)));
    // Clockwise from the top left one.
    let printed = [DISCS[1], DISCS[0], DISCS[2], DISCS[3]];
    (0..4).any(|turned| {
        corners.rotate_left(usize::from(turned > 0));
        let Some(view) = View::fit(&printed, &corners.map(|d| d.middle)) else {
            return false;
        };
        let fits = printed.iter().zip(corners).all(|(at, disc)| {
            let expected = PI * DISC * DISC * view.scale_at(*at);
            (0.5..1.6).contains(&(disc.area / expected))
        });
        fits && has_empty_edges(grey, &view) && has_code(grey, &view)
    })
}

fn brightness(grey: &GrayImage, [x, y]: Point) -> Option<f64> {
    let inside =
        x >= 0.0 && y >= 0.0 && x < f64::from(grey.width()) && y < f64::from(grey.height());
    inside.then(|| f64::from(grey.get_pixel(x as u32, y as u32).0[0]))
}

/// Nothing is printed between the discs, except for the number of the page at the bottom.
fn has_empty_edges(grey: &GrayImage, view: &View) -> bool {
    const STEPS: usize = 24;
    const FROM_DISC: f64 = 6.0;
    let edges = [(1, 0), (0, 2), (1, 3)];
    edges.iter().all(|(from, to)| {
        let (from, to) = (DISCS[*from], DISCS[*to]);
        let margin = FROM_DISC / distance(from, to);
        let values = (0..=STEPS).map(|step| {
            let share = margin + (1.0 - 2.0 * margin) * step as f64 / STEPS as f64;
            let at = [0, 1].map(|i| from[i] + (to[i] - from[i]) * share);
            brightness(grey, view.at(at))
        });
        let Some(values) = values.collect::<Option<Vec<_>>>() else {
            return false;
        };
        values
            .windows(2)
            .all(|v| v[0].min(v[1]) > 0.8 * v[0].max(v[1]))
    })
}

/// A code changes between dark and light many times in each row, painted boxes do not. In a blurred
/// photo it is only a little darker and lighter than its mean.
fn has_code(grey: &GrayImage, view: &View) -> bool {
    const STEPS: usize = 72;
    const CHANGES: usize = 6;
    /// Share of the brightness of the paper. Noise is less.
    const CLEAR: f64 = 0.06;
    let [left, top, side] = CODE;
    let Some(paper) = brightness(grey, view.at([left - 3.0, top + side / 2.0])) else {
        return false;
    };
    let step = side / STEPS as f64;
    let rows = (0..STEPS).map(|y| {
        let row = (0..STEPS).map(|x| {
            let at = [x, y].map(|v| (v as f64 + 0.5) * step);
            brightness(grey, view.at([left + at[0], top + at[1]]))
        });
        row.collect::<Option<Vec<f64>>>()
    });
    let Some(rows) = rows.collect::<Option<Vec<_>>>() else {
        return false;
    };
    let mean = rows.iter().flatten().sum::<f64>() / (STEPS * STEPS) as f64;
    let mut changes = 0;
    for row in rows {
        let mut was_dark = false;
        for value in row {
            let is_dark = value < mean + if was_dark { CLEAR } else { -CLEAR } * paper;
            changes += usize::from(is_dark != was_dark);
            was_dark = is_dark;
        }
    }
    changes >= CHANGES * STEPS
}

// Geometry

fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The largest upright square inside of a printed one with this middle and side, as an area of the
/// photo.
fn square(view: &View, middle: Point, side: f64, size: [f64; 2]) -> Area {
    let half = side / 2.0;
    let corners = [[-half, -half], [half, -half], [half, half], [-half, half]];
    let corners = corners.map(|[x, y]| view.at([middle[0] + x, middle[1] + y]));
    let middle = view.at(middle);
    let reach = (0..4).map(|i| {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        let along = [b[0] - a[0], b[1] - a[1]];
        let across = along[0] * (middle[1] - a[1]) - along[1] * (middle[0] - a[0]);
        across.abs() / (along[0].abs() + along[1].abs())
    });
    let reach = reach.fold(f64::INFINITY, f64::min);
    let [x, y] = [0, 1].map(|i| {
        let share = |v: f64| (v / size[i]).clamp(0.0, 1.0);
        [share(middle[i] - reach), share(middle[i] + reach)]
    });
    Area([x[0], y[0], x[1], y[1]])
}

/// From millimetres on the page to pixels of the photo, for a page seen from any side.
#[derive(Clone, Debug)]
struct View([[f64; 3]; 3]);

impl View {
    /// `None` if three of the points are on one line.
    fn fit(printed: &[Point; 4], seen: &[Point; 4]) -> Option<Self> {
        let mut rows = [[0.0; 9]; 8];
        for (i, ([x, y], [u, v])) in printed.iter().zip(seen).enumerate() {
            rows[2 * i] = [*x, *y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, *u];
            rows[2 * i + 1] = [0.0, 0.0, 0.0, *x, *y, 1.0, -v * x, -v * y, *v];
        }
        for at in 0..8 {
            let most = (at..8).max_by(|a, b| rows[*a][at].abs().total_cmp(&rows[*b][at].abs()))?;
            rows.swap(at, most);
            if rows[at][at].abs() < 1e-9 {
                return None;
            }
            let own = rows[at];
            for (other, row) in rows.iter_mut().enumerate() {
                if other != at {
                    let share = row[at] / own[at];
                    for (value, own) in row.iter_mut().zip(own) {
                        *value -= share * own;
                    }
                }
            }
        }
        let v: [f64; 8] = std::array::from_fn(|i| rows[i][8] / rows[i][i]);
        let view = Self([[v[0], v[1], v[2]], [v[3], v[4], v[5]], [v[6], v[7], 1.0]]);
        // A page is never seen from behind.
        let is_in_front = printed.iter().all(|p| view.depth(*p) > 0.0);
        is_in_front.then_some(view)
    }

    fn depth(&self, [x, y]: Point) -> f64 {
        let [.., [a, b, c]] = self.0;
        a * x + b * y + c
    }

    fn at(&self, [x, y]: Point) -> Point {
        let depth = self.depth([x, y]);
        [0, 1].map(|i| {
            let [a, b, c] = self.0[i];
            (a * x + b * y + c) / depth
        })
    }

    /// Square pixels for a square millimetre at this place.
    fn scale_at(&self, [x, y]: Point) -> f64 {
        let (middle, right, below) = (
            self.at([x, y]),
            self.at([x + 1.0, y]),
            self.at([x, y + 1.0]),
        );
        let right = [right[0] - middle[0], right[1] - middle[1]];
        let below = [below[0] - middle[0], below[1] - middle[1]];
        (right[0] * below[1] - right[1] * below[0]).abs()
    }
}
