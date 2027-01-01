//! Paints the areas of a picture with their planned colours: the shadow in hollows, the base, and
//! each highlight where a brush would put it.

use std::sync::LazyLock;

use image::{Rgb, RgbImage, imageops};
use palette::{LinSrgb, Mix as _, convert::FromColorUnclamped as _};

use crate::{
    colour::{Colour, Lab, linear_rgb, screen_rgb},
    model::{cores, on_threads},
    plan::{Step, Tones},
    reference::{Outline, each_pixel},
    relief::{Place, Relief, rise},
    strokes::{Cover, LeaveOut, bounds},
};

/// An area of a picture and its colours. Where areas overlap, the later one lies on top.
#[derive(Clone, Debug, PartialEq)]
pub struct Coat {
    pub tones: Tones,
    pub outlines: Vec<Outline>,
    pub leave_out: LeaveOut,
}

impl Coat {
    /// With its highlights everywhere.
    pub fn new(tones: Tones, outlines: &[Outline]) -> Self {
        Self {
            tones,
            outlines: outlines.to_vec(),
            leave_out: LeaveOut::default(),
        }
    }
}

/// A picture in grey, with the lightness of its colours. Areas have the lightness of their planned
/// colours. `relief` is that of the picture, if it has a shape.
pub fn grey_copy(picture: &RgbImage, planned: &[Coat], relief: Option<&Relief>) -> RgbImage {
    let primed = primed(picture);
    let mut copy = primed.clone();
    for coat in planned {
        let tones = coat.tones.grey();
        if tones.has_highlights() {
            put_on(&mut copy, &primed, &tones, coat, relief);
        } else {
            let own = grey_of(linear_rgb(tones.base)[0]);
            fill(&mut copy, &inside(&coat.outlines, &primed), |_| own);
        }
    }
    copy
}

/// A picture in grey, like a primed miniature, whose areas are painted. `relief` is that of the
/// picture, if it has a shape. Without one, highlights follow light and dark.
pub fn painted(picture: &RgbImage, coats: &[Coat], relief: Option<&Relief>) -> RgbImage {
    let primed = primed(picture);
    let mut copy = primed.clone();
    for coat in coats {
        if coat.tones.has_highlights() {
            put_on(&mut copy, &primed, &coat.tones, coat, relief);
        } else {
            shade(&mut copy, &primed, &coat.tones, &coat.outlines);
        }
    }
    copy
}

/// Paints an area without highlights.
fn shade(picture: &mut RgbImage, primed: &RgbImage, tones: &Tones, outlines: &[Outline]) {
    let pixels = inside(outlines, primed);
    let level = |at: u32| usize::from(primed[(at % primed.width(), at / primed.width())].0[0]);
    let mut levels = [0_usize; 256];
    pixels.iter().for_each(|at| levels[level(*at)] += 1);
    let shades = shades(tones, &levels);
    fill(picture, &pixels, |at| shades[level(at)]);
}

pub(crate) fn primed(picture: &RgbImage) -> RgbImage {
    let (width, height) = picture.dimensions();
    let rows: Vec<&[u8]> = picture
        .as_raw()
        .chunks(width.max(1) as usize * 3 * ROWS)
        .collect();
    let grey = on_threads(&rows, cores(), |rows| {
        let pixels = rows.as_chunks::<3>().0.iter();
        pixels
            .flat_map(|pixel| same_lightness(*pixel))
            .collect::<Vec<u8>>()
    });
    RgbImage::from_raw(width, height, grey.concat()).expect("every pixel is there")
}

/// Rows that a thread works on at once.
const ROWS: usize = 32;
const PIXELS: usize = 40_000;

fn inside(outlines: &[Outline], picture: &RgbImage) -> Vec<u32> {
    let mut pixels = Vec::new();
    each_pixel(outlines, picture.dimensions(), |at| pixels.push(at as u32));
    pixels
}

fn fill(picture: &mut RgbImage, pixels: &[u32], colour: impl Fn(u32) -> [u8; 3] + Sync) {
    let parts: Vec<&[u32]> = pixels.chunks(PIXELS).collect();
    let colours = on_threads(&parts, cores(), |part| {
        part.iter().map(|at| colour(*at)).collect::<Vec<_>>()
    });
    let width = picture.width();
    for (at, colour) in pixels.iter().zip(colours.concat()) {
        picture.put_pixel(at % width, at / width, Rgb(colour));
    }
}

/// Paints an area that has highlights, in these colours instead of its own.
fn put_on(
    picture: &mut RgbImage,
    primed: &RgbImage,
    tones: &Tones,
    coat: &Coat,
    relief: Option<&Relief>,
) {
    let outlines = &coat.outlines;
    let guessed = relief.is_none().then(|| Relief::of_light(primed, outlines));
    let Some(relief) = relief.or(guessed.as_ref().and_then(Option::as_ref)) else {
        return;
    };
    let (width, height) = picture.dimensions();
    let relief = relief.seen_in(width, height);
    let brush = Brush::new(tones);
    let size = (width, height);
    let cover = |step| {
        let strokes = coat.leave_out.of(step);
        Cover::of(strokes, size, bounds(strokes, size))
    };
    let left_out = Step::HIGHLIGHTS.map(cover);
    // The grain is as large in a small copy of the picture as in a large one.
    let grain = GRAIN_SIDE / width.max(height) as f32;
    fill(picture, &inside(outlines, primed), |at| {
        let (x, y) = (at % width, at / width);
        let grain = noise([x, y].map(|v| (v as f32 + 0.5) * grain));
        let painted = left_out.each_ref().map(|cover| 1.0 - cover.at(x, y));
        brush.paint(relief.at(x, y).unwrap_or(NOTHING), grain, painted)
    });
}

/// The same square of an area, painted with the shadow alone and with each highlight alone.
#[derive(Clone, Debug)]
pub struct Details {
    /// Left, top and side in the picture.
    pub square: [u32; 3],
    /// For each of `Step::CHOICES`.
    pub pictures: [RgbImage; Step::CHOICES.len()],
}

/// Small pictures are cut out of a picture whose longer side has at most this many pixels.
pub const DETAILS_FROM: u32 = 1600;
/// The side of a small picture: at least this many pixels, or this share of the area.
const DETAIL_SIDE: u32 = 240;
const DETAIL_SHARE: f64 = 0.45;
/// Places for the square that are tried along each side of the area.
const DETAIL_PLACES: u32 = 24;

/// Where in the area the highlights of `tones` show best. `None` if the outlines are empty.
/// `relief` is that of the picture, if it has a shape.
pub fn details(
    picture: &RgbImage,
    outlines: &[Outline],
    tones: &Tones,
    relief: Option<&Relief>,
) -> Option<Details> {
    let primed = primed(picture);
    let pixels = inside(outlines, &primed);
    let guessed = relief
        .is_none()
        .then(|| Relief::of_light(&primed, outlines));
    let relief = relief.or(guessed.as_ref().and_then(Option::as_ref))?;
    let everywhere = Coat::new(*tones, outlines);
    let paint = |step: Option<Step>| {
        let mut copy = primed.clone();
        let tones = tones.with_only(step);
        put_on(&mut copy, &primed, &tones, &everywhere, Some(relief));
        copy
    };
    let plain = paint(None);
    let painted = Step::HIGHLIGHTS.map(|step| paint(Some(step)));

    let all: Vec<_> = painted.iter().collect();
    let square = best_square(&plain, &all, &pixels)?;
    let mut shadow = primed.clone();
    shade(&mut shadow, &primed, &tones.with_only(None), outlines);
    let [layers, dry_brush, edges] = &painted;
    Some(Details {
        square,
        pictures: [&shadow, layers, dry_brush, edges].map(|p| cut_out(p, square)),
    })
}

pub(crate) fn cut_out(picture: &RgbImage, [x, y, side]: [u32; 3]) -> RgbImage {
    imageops::crop_imm(picture, x, y, side, side).to_image()
}

/// Left, top and side of the square in which all changes to `plain` show best. `pixels` are those
/// that can be changed. `None` if there are none.
pub(crate) fn best_square(
    plain: &RgbImage,
    painted: &[&RgbImage],
    pixels: &[u32],
) -> Option<[u32; 3]> {
    let (width, height) = plain.dimensions();
    let columns = || pixels.iter().map(|at| at % width);
    let (left, right) = (columns().min()?, columns().max()?);
    let (top, bottom) = (pixels.first()? / width, pixels.last()? / width);
    let longer = (right - left).max(bottom - top) + 1;
    let side = (f64::from(longer) * DETAIL_SHARE) as u32;
    let side = side.max(DETAIL_SIDE).min(width).min(height);
    let places = |from: u32, to: u32, size: u32| {
        (0..=DETAIL_PLACES).map(move |n| {
            let middle = from + (to - from) * n / DETAIL_PLACES;
            middle.saturating_sub(side / 2).min(size - side)
        })
    };
    let places =
        places(top, bottom, height).flat_map(|y| places(left, right, width).map(move |x| [x, y]));
    let places: Vec<_> = places.collect();
    let mut shown: Vec<_> = painted
        .iter()
        .map(|painted| Sums::of_changes(plain, painted, pixels))
        .collect();
    // One that shows nowhere, such as layers on an even plate, has no best place.
    shown.retain(|sums| {
        let most = places.iter().map(|at| sums.within(*at, side)).max();
        most.is_some_and(|most| most >= u64::from(side * side) / 4)
    });
    let middle = [(left + right) / 2, (top + bottom) / 2].map(f64::from);
    let mut best = (f64::NEG_INFINITY, [0, 0]);
    for [x, y] in places {
        let least = shown.iter().map(|sums| sums.within([x, y], side));
        let least = least.min().unwrap_or(0) as f64;
        let half = f64::from(side) / 2.0;
        let away = (f64::from(x) + half - middle[0]).hypot(f64::from(y) + half - middle[1]);
        // Of places that show the same, the one in the middle.
        let value = (least + 1.0) * (1.0 - 0.1 * away / f64::from(width + height));
        if value > best.0 {
            best = (value, [x, y]);
        }
    }
    let [x, y] = best.1;
    Some([x, y, side])
}

/// How much is changed in any rectangle of a picture.
struct Sums {
    width: usize,
    /// Of everything above and to the left. One more row and column than the picture.
    sums: Vec<u64>,
}

impl Sums {
    fn of_changes(before: &RgbImage, after: &RgbImage, pixels: &[u32]) -> Self {
        let (width, height) = before.dimensions();
        let wide = width as usize + 1;
        let mut sums = vec![0_u64; wide * (height as usize + 1)];
        for at in pixels {
            let (x, y) = (at % width, at / width);
            let [a, b] = [before, after].map(|p| p.get_pixel(x, y).0);
            let change: u32 = a.iter().zip(b).map(|(a, b)| u32::from(a.abs_diff(b))).sum();
            sums[(y as usize + 1) * wide + x as usize + 1] = u64::from(change);
        }
        for y in 1..=height as usize {
            let mut row = 0;
            for x in 1..wide {
                row += sums[y * wide + x];
                sums[y * wide + x] = row + sums[(y - 1) * wide + x];
            }
        }
        Self { width: wide, sums }
    }

    fn within(&self, [x, y]: [u32; 2], side: u32) -> u64 {
        let at = |x: u32, y: u32| self.sums[y as usize * self.width + x as usize];
        at(x + side, y + side) + at(x, y) - at(x + side, y) - at(x, y + side)
    }
}

/// Beside the model it is dark.
const NOTHING: Place = Place {
    edge: 0.0,
    raised: 0.0,
    hollow: 0.0,
    light: 0.0,
};

/// The longer side of a picture whose grain is not scaled.
pub(crate) const GRAIN_SIDE: f32 = 1400.0;
/// How dark the shadow of a colour is that has none planned, as a share of its light.
const OWN_SHADOW: f64 = 0.45;
/// The light on a place that has the base colour.
const BASE_LIGHT: f32 = 0.60;
/// How much the light still changes a painted colour, so that its shape can be seen.
const SHAPE: f32 = 0.16;

pub(crate) type Mixed = [f32; 3];

pub(crate) fn mixed(from: Mixed, to: Mixed, share: f32) -> Mixed {
    std::array::from_fn(|i| from[i] + (to[i] - from[i]) * share)
}

/// The colours of an area on the screen.
struct Brush {
    shadow: Mixed,
    base: Mixed,
    layers: Option<Mixed>,
    dry_brush: Option<Mixed>,
    edges: Option<Mixed>,
}

impl Brush {
    fn new(tones: &Tones) -> Self {
        let on_screen = |colour: Lab| screen_rgb(colour).map(f32::from);
        let of = |step| tones.of(step).map(on_screen);
        Self {
            shadow: on_screen(tones.shadow.unwrap_or_else(|| lit(tones.base, OWN_SHADOW))),
            base: on_screen(tones.base),
            layers: of(Step::Highlight),
            dry_brush: of(Step::DryBrush),
            edges: of(Step::Edges),
        }
    }

    /// `painted` has the share of each of `Step::HIGHLIGHTS` that is painted here.
    fn paint(&self, place: Place, grain: f32, painted: [f32; Step::HIGHLIGHTS.len()]) -> [u8; 3] {
        let light = place.light;
        let [with_layers, with_dry, with_edges] = painted;
        let share = (0.9 * place.hollow).max(1.0 - rise(0.12, 0.42, light));
        let mut colour = mixed(self.base, self.shadow, share);
        if let Some(layers) = self.layers {
            let layered = if light >= 0.58 {
                let share = ((light - BASE_LIGHT) / 0.33).clamp(0.0, 1.0);
                mixed(self.base, layers, bands(share, 3.0))
            } else {
                mixed(self.shadow, self.base, bands(rise(0.15, 0.55, light), 2.0))
            };
            colour = mixed(colour, layered, with_layers);
        }
        if let Some(dry) = self.dry_brush {
            let paint = rise(0.0, 0.22, place.raised - 0.10 - 0.34 * (grain - 0.25));
            // The brush does not reach into hollows.
            let reached = 1.0 - (2.0 * place.hollow).min(1.0);
            colour = mixed(colour, dry, 0.92 * paint * reached * with_dry);
        }
        if let Some(edges) = self.edges {
            colour = mixed(colour, edges, place.edge * with_edges);
        }
        let shape = 1.0 + SHAPE * (light - BASE_LIGHT).min(0.0);
        colour.map(|v| (v * shape).round().clamp(0.0, 255.0) as u8)
    }
}

/// Coats with a soft border between them, each on a smaller place than the one before.
fn bands(share: f32, count: f32) -> f32 {
    let at = (share * count).min(count - 0.001);
    (at.floor() + rise(0.75, 1.0, at.fract())) / count
}

/// The grain of a dry brush, from 0 to 1, with short strokes in it. The same place always has the
/// same.
fn noise([x, y]: [f32; 2]) -> f32 {
    let spots = smooth_noise(x / 2.2, y / 2.2);
    let strokes = smooth_noise(x / 7.0 + y / 9.0, y / 1.8);
    0.6 * spots + 0.4 * strokes
}

pub(crate) fn smooth_noise(x: f32, y: f32) -> f32 {
    let (left, top) = (x.floor(), y.floor());
    let (across, down) = (rise(0.0, 1.0, x - left), rise(0.0, 1.0, y - top));
    let (left, top) = (left as i32, top as i32);
    let mix = |a: f32, b: f32, share: f32| a + (b - a) * share;
    let row = |y| mix(random(left, y), random(left + 1, y), across);
    mix(row(top), row(top + 1), down)
}

pub(crate) fn random(x: i32, y: i32) -> f32 {
    let mixed = x
        .wrapping_mul(374_761_393)
        .wrapping_add(y.wrapping_mul(668_265_263));
    let mixed = (mixed ^ (mixed >> 13)).wrapping_mul(1_274_126_177);
    ((mixed ^ (mixed >> 16)) & 0xffff) as f32 / 65_535.0
}

fn lit(colour: Lab, by: f64) -> Lab {
    let [r, g, b] = linear_rgb(colour).map(|v| v * by);
    Lab::from_color_unclamped(LinSrgb::new(r, g, b))
}

// Areas without highlights

/// The darkest and the lightest part of an area, as shares of its pixels.
const DARKEST: f64 = 0.05;
const LIGHTEST: f64 = 0.95;
/// An area whose lightness differs less than this from its middle is flat, and stays so.
const LEAST_DEPTH: f64 = 18.0;
/// Anything further from the middle is as dark or light as it gets, so that a few black lines do not
/// flatten the rest.
const MOST_DEPTH: f64 = 28.0;
/// The highlight has to be this much lighter than the base to show a shape. A light colour such as
/// white cannot get lighter, so its shape shows only in the shadow.
const LEAST_LIGHT: f64 = 12.0;
/// The most light that the grey gives a colour whose highlight is not planned.
const MOST_LIGHT: f64 = 1.7;

/// The colour for each grey level of an area with this many pixels of each level.
fn shades(tones: &Tones, levels: &[usize; 256]) -> [[u8; 3]; 256] {
    let all: usize = levels.iter().sum();
    let at = |share: f64| {
        let mut left = share * all as f64;
        let found = levels.iter().position(|n| {
            left -= *n as f64;
            left <= 0.0
        });
        LIGHTNESS[found.unwrap_or(255)]
    };
    let brightness = |lightness: f64| linear_rgb(Lab::new(lightness, 0.0, 0.0))[0];
    let highlight = tones
        .highlight
        .unwrap_or_else(|| lit(tones.base, MOST_LIGHT));
    let brightest = highlight.l.min(100.0) - tones.base.l;
    let lack = (1.0 - brightest / LEAST_LIGHT).clamp(0.0, 1.0);
    let middle = at(0.5) + lack * (at(LIGHTEST) - at(0.5));
    let dark = (middle - at(DARKEST)).clamp(LEAST_DEPTH, MOST_DEPTH);
    let light = (at(LIGHTEST) - middle).clamp(LEAST_DEPTH, MOST_DEPTH);
    std::array::from_fn(|level| {
        let from_middle = LIGHTNESS[level] - middle;
        let by = LINEAR[level] / brightness(middle).max(LINEAR[1]);
        let through = lit(tones.base, by.min(MOST_LIGHT));
        let planned = |end: Lab, depth: f64| {
            let share = (from_middle.abs() / depth).min(1.0);
            tones.base.mix(end, share)
        };
        screen_rgb(if from_middle < 0.0 {
            match tones.shadow {
                // The planned shadow of a light colour alone hardly shows a shape.
                Some(shadow) => {
                    let planned = planned(shadow, dark);
                    planned.mix(through, if through.l < planned.l { lack } else { 0.0 })
                }
                None => through,
            }
        } else {
            tones.highlight.map_or(through, |end| planned(end, light))
        })
    })
}

/// The lightness of each grey level.
static LIGHTNESS: LazyLock<[f64; 256]> =
    LazyLock::new(|| std::array::from_fn(|v| Colour::Rgb([v as u8; 3]).lab().l));

/// The grey with the lightness of a colour.
pub(crate) fn same_lightness(rgb: [u8; 3]) -> [u8; 3] {
    let [r, g, b] = rgb.map(|v| LINEAR[usize::from(v)]);
    // How bright each channel looks, as defined for sRGB.
    grey_of(0.2126 * r + 0.7152 * g + 0.0722 * b)
}

static LINEAR: LazyLock<[f64; 256]> =
    LazyLock::new(|| std::array::from_fn(|v| linear_rgb(Colour::Rgb([v as u8; 3]).lab())[0]));

/// The nearest grey that is this bright.
fn grey_of(luminance: f64) -> [u8; 3] {
    let lighter = LINEAR.partition_point(|v| *v < luminance).min(255);
    let darker = lighter.saturating_sub(1);
    let nearest = if luminance - LINEAR[darker] < LINEAR[lighter] - luminance {
        darker
    } else {
        lighter
    };
    [nearest as u8; 3]
}
