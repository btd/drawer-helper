//! Reads the colours of areas in a reference picture. Knows nothing about paints.

use std::ops::Range;

use crate::{
    colour::{Colour, Lab, delta_e},
    photo::Picture,
};

/// Fewest pixels an area needs for itself.
const MIN_PIXELS: usize = 64;
/// Groups of similar lightness that an area is split into to find small parts.
const FINE_GROUPS: usize = 6;
/// Groups with a smaller share are lines, reflections or spill, and do not count.
const SMALLEST_GROUP: f64 = 0.08;
/// Steps closer than this cannot be told apart.
pub const STEP_LIMIT: f64 = 5.0;
/// Distance in the a/b plane from which a pixel has another hue than its area.
const OTHER_HUE: f64 = 18.0;
/// Share of such pixels from which an area has several colours.
const SEVERAL_COLOURS: f64 = 0.15;

/// Corners `[x, y]` as fractions from 0 to 1 of the upright picture.
pub type Outline = Vec<Vec<f64>>;

/// One colour of an area and the share of the area that has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    pub colour: Lab,
    pub share: f64,
}

/// What the picture shows in one area.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    /// Pixels that belong to this area and no later one.
    pub pixels: usize,
    pub shadow: Option<Tone>,
    pub base: Tone,
    pub highlight: Option<Tone>,
    /// The area has clearly different hues.
    pub several_colours: bool,
}

/// Reads named areas. Where they overlap, a pixel belongs to the last one.
pub fn read_areas(picture: &Picture, areas: &[(&str, &[Outline])]) -> Vec<Result<Reading, String>> {
    let size = picture.image.dimensions();
    let checks: Vec<Result<(), String>> = areas.iter().map(|(_, o)| check(o)).collect();
    let mut owners: Vec<Option<usize>> = vec![None; size.0 as usize * size.1 as usize];
    for (index, (_, outlines)) in areas.iter().enumerate() {
        if checks[index].is_ok() {
            each_pixel(outlines, size, |pixel| owners[pixel] = Some(index));
        }
    }
    let mut pixels: Vec<Vec<[u8; 3]>> = vec![Vec::new(); areas.len()];
    for (owner, pixel) in owners.iter().zip(picture.image.pixels()) {
        if let Some(owner) = owner {
            pixels[*owner].push(pixel.0);
        }
    }
    let mut readings = Vec::new();
    for ((index, check), pixels) in checks.into_iter().enumerate().zip(pixels) {
        readings.push(match check {
            Ok(()) if pixels.len() < MIN_PIXELS => {
                Err(too_small(index, pixels.len(), areas, &owners, size))
            }
            Ok(()) => Ok(Reading::of(pixels)),
            Err(problem) => Err(problem),
        });
    }
    readings
}

fn check(outlines: &[Outline]) -> Result<(), String> {
    let on_picture = |p: &Vec<f64>| p.len() == 2 && p.iter().all(|v| (0.0..=1.0).contains(v));
    let valid = |o: &Outline| o.len() >= 3 && o.iter().all(on_picture);
    match outlines.iter().position(|o| !valid(o)) {
        Some(index) => Err(format!(
            "outline {} is not valid. Give at least 3 points [x, y] as fractions from 0 to 1 of the upright picture, for example [[0.2, 0.3], [0.4, 0.3], [0.4, 0.8]]",
            index + 1
        )),
        None => Ok(()),
    }
}

fn too_small(
    index: usize,
    pixels: usize,
    areas: &[(&str, &[Outline])],
    owners: &[Option<usize>],
    size: (u32, u32),
) -> String {
    let mut covered_by = vec![false; areas.len()];
    each_pixel(areas[index].1, size, |pixel| {
        if let Some(owner) = owners[pixel] {
            covered_by[owner] = owner != index;
        }
    });
    let names = areas.iter().zip(&covered_by).filter(|(_, covers)| **covers);
    let names: Vec<_> = names.map(|((name, _), _)| format!("\"{name}\"")).collect();
    let cause = if names.is_empty() {
        "Outline a larger part, or use a larger picture".to_owned()
    } else {
        format!(
            "It is covered by {}. Put it after them in the list, or correct the outlines",
            names.join(", ")
        )
    };
    format!("it has {pixels} pixels of its own, and at least {MIN_PIXELS} are needed. {cause}")
}

/// Calls `visit` with the index of each pixel whose centre is inside an outline, once per outline.
pub(crate) fn each_pixel(outlines: &[Outline], size: (u32, u32), mut visit: impl FnMut(usize)) {
    for outline in outlines {
        each_span(outline, size, 0..size.1, |y, span| {
            let before = y as usize * size.0 as usize;
            span.for_each(|x| visit(before + x as usize));
        });
    }
}

/// Calls `visit` with the pixels of each of these rows whose centre is inside an outline.
pub(crate) fn each_span(
    outline: &Outline,
    (width, height): (u32, u32),
    rows: Range<u32>,
    mut visit: impl FnMut(u32, Range<u32>),
) {
    let first_centre_after = |at: f64, size: u32| ((at - 0.5).ceil().max(0.0) as u32).min(size);
    let corners: Vec<[f64; 2]> = outline
        .iter()
        .map(|p| [p[0] * f64::from(width), p[1] * f64::from(height)])
        .collect();
    let ys = || corners.iter().map(|c| c[1]);
    let top = first_centre_after(ys().fold(f64::INFINITY, f64::min), height);
    let bottom = first_centre_after(ys().fold(0.0, f64::max), height);
    for y in top.max(rows.start)..bottom.min(rows.end) {
        let centre = f64::from(y) + 0.5;
        let mut crossings: Vec<f64> = corners
            .iter()
            .zip(corners.iter().cycle().skip(1))
            .filter(|(a, b)| (a[1] <= centre) != (b[1] <= centre))
            .map(|(a, b)| a[0] + (centre - a[1]) / (b[1] - a[1]) * (b[0] - a[0]))
            .collect();
        crossings.sort_by(f64::total_cmp);
        for span in crossings.as_chunks::<2>().0 {
            visit(
                y,
                first_centre_after(span[0], width)..first_centre_after(span[1], width),
            );
        }
    }
}

/// A colour and how many pixels have it.
type Count = (Lab, usize);

fn total(colours: &[Count]) -> usize {
    colours.iter().map(|(_, n)| n).sum()
}

impl Reading {
    fn of(mut pixels: Vec<[u8; 3]>) -> Self {
        pixels.sort_unstable();
        let colours: Vec<Count> = pixels
            .chunk_by(|a, b| a == b)
            .map(|same| (Colour::Rgb(same[0]).lab(), same.len()))
            .collect();
        let mut tones = tones(&colours);
        let base = match tones.as_slice() {
            [dark, light] => usize::from(light.share > dark.share),
            all => all.len() / 2,
        };
        let highlight = (tones.len() > base + 1).then(|| tones.remove(base + 1));
        Self {
            pixels: pixels.len(),
            shadow: (base > 0).then(|| tones[base - 1]),
            base: tones[base],
            highlight,
            several_colours: has_several_colours(&colours),
        }
    }
}

/// One to three clearly different tones, from dark to light.
fn tones(colours: &[Count]) -> Vec<Tone> {
    let smallest = SMALLEST_GROUP * total(colours) as f64;
    let kept: Vec<Count> = group(colours, FINE_GROUPS)
        .into_iter()
        .filter(|g| total(g) as f64 >= smallest)
        .flatten()
        .collect();
    let mut groups = group(&kept, 3);
    loop {
        let typical: Vec<Lab> = groups.iter().map(|g| median(g)).collect();
        let closest = typical
            .windows(2)
            .map(|pair| delta_e(pair[0], pair[1]))
            .enumerate()
            .min_by(|a, b| a.1.total_cmp(&b.1));
        match closest {
            Some((index, difference)) if difference < STEP_LIMIT => {
                let lighter = groups.remove(index + 1);
                groups[index].extend(lighter);
            }
            _ => {
                let all = total(&kept) as f64;
                let shares = groups.iter().map(|g| total(g) as f64 / all);
                let tones = typical.iter().zip(shares);
                return tones
                    .map(|(colour, share)| Tone {
                        colour: *colour,
                        share,
                    })
                    .collect();
            }
        }
    }
}

const LEVELS: usize = 101;

fn level(colour: Lab) -> usize {
    (colour.l.round().max(0.0) as usize).min(LEVELS - 1)
}

/// Splits colours by lightness into at most `count` groups with the smallest total squared
/// distance to the mean of each group. Groups without colours are left out.
fn group(colours: &[Count], count: usize) -> Vec<Vec<Count>> {
    // Sums of weight, weight × level and weight × level² of all levels below an index.
    let mut sums = [[0.0; 3]; LEVELS + 1];
    for (colour, n) in colours {
        let (level, n) = (level(*colour), *n as f64);
        let value = level as f64;
        for (sum, part) in sums[level + 1]
            .iter_mut()
            .zip([n, n * value, n * value * value])
        {
            *sum += part;
        }
    }
    for i in 0..LEVELS {
        for part in 0..3 {
            sums[i + 1][part] += sums[i][part];
        }
    }
    let spread = |from: usize, to: usize| {
        let [n, sum, squares] = [0, 1, 2].map(|part| sums[to][part] - sums[from][part]);
        if n == 0.0 {
            0.0
        } else {
            squares - sum * sum / n
        }
    };
    let mut best = [f64::INFINITY; LEVELS + 1];
    best[0] = 0.0;
    let mut starts = Vec::new();
    for _ in 0..count {
        let mut next = [f64::INFINITY; LEVELS + 1];
        let mut start = [0; LEVELS + 1];
        for to in 1..=LEVELS {
            for (from, before) in best.iter().enumerate().take(to) {
                let error = before + spread(from, to);
                if error < next[to] {
                    (next[to], start[to]) = (error, from);
                }
            }
        }
        best = next;
        starts.push(start);
    }
    let mut end = LEVELS;
    let mut group_of = [0; LEVELS];
    for (index, start) in starts.iter().enumerate().rev() {
        group_of[start[end]..end].fill(index);
        end = start[end];
    }
    let mut groups = vec![Vec::new(); count];
    for colour in colours {
        groups[group_of[level(colour.0)]].push(*colour);
    }
    groups.retain(|g| !g.is_empty());
    groups
}

/// The median of each channel.
fn median(colours: &[Count]) -> Lab {
    let half = total(colours) / 2;
    let channel = |value: fn(&Lab) -> f64| {
        let mut values: Vec<(f64, usize)> = colours.iter().map(|(c, n)| (value(c), *n)).collect();
        values.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut seen = 0;
        let middle = values.iter().find(|(_, n)| {
            seen += n;
            seen > half
        });
        middle.map_or(0.0, |(value, _)| *value)
    };
    Lab::new(channel(|c| c.l), channel(|c| c.a), channel(|c| c.b))
}

fn has_several_colours(colours: &[Count]) -> bool {
    let typical = median(colours);
    let other = |(c, _): &&Count| (c.a - typical.a).hypot(c.b - typical.b) > OTHER_HUE;
    let others: usize = colours.iter().filter(other).map(|(_, n)| n).sum();
    others as f64 >= SEVERAL_COLOURS * total(colours) as f64
}
