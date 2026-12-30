//! Splits what is seen of a model into patches along its grooves and edges.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap},
};

use crate::{
    model::Shape,
    stl::{Point, dot, minus},
};

/// Neighbours that differ more in depth, in pixels, are not smoothed together.
const SAME_SURFACE: f32 = 4.0;
/// The bend at a pixel is measured between two others this far to its sides.
const ASIDE: usize = 2;
/// More depth between them than their slope explains, in pixels, is a step.
const STEP: f32 = 6.0;
/// Slopes of surfaces that are seen from the side are not reliable.
const STEEPEST: f32 = 0.12;
/// How much an outer edge counts, compared with a groove of the same angle.
const RIDGE: f32 = 1.0 / 3.0;
/// Patches start where the shape bends less than this, with at least so many pixels.
const FLAT: f32 = 0.1;
const SMALLEST_START: usize = 12;

/// Crossing a border as strong as `BORDER` costs `CROSSING`, less strong ones much less.
const BORDER: f64 = 0.30;
const CROSSING: f64 = 8.0;

/// A patch is meant if the line of the stroke comes this near to its middle, as a share of the way
/// from its border.
const TO_MIDDLE: f64 = 0.5;
/// Or if this share of the line lies in it, or if the brush covers this share of it.
const OF_LINE: f64 = 0.5;
const COVERED: f64 = 0.5;

/// No part of the model.
const NOTHING: u32 = 0;

#[derive(Debug, Default)]
struct Patch {
    pixels: Vec<usize>,
    /// The longest way from its border, in pixels.
    deepest: f32,
    /// What it costs to cross to a neighbour.
    neighbours: Vec<(u32, f64)>,
}

#[derive(Debug)]
pub(crate) struct Patches {
    /// The patch of each pixel, or `NOTHING`.
    of: Vec<u32>,
    /// The way of each pixel from the border of its patch.
    depths: Vec<f32>,
    /// By number. The one of `NOTHING` stays empty.
    all: Vec<Patch>,
}

impl Patches {
    pub(crate) fn new(shape: &Shape) -> Self {
        let bends = bends(shape);
        let of = split(shape, &bends);
        let depths = from_borders(&of, shape.width);
        let count = of.iter().max().map_or(0, |most| *most as usize) + 1;
        let mut all: Vec<Patch> = (0..count).map(|_| Patch::default()).collect();
        let mut borders: BTreeMap<(u32, u32), (f64, u32)> = BTreeMap::new();
        for (at, own) in of.iter().copied().enumerate() {
            if own == NOTHING {
                continue;
            }
            let patch = &mut all[own as usize];
            patch.pixels.push(at);
            patch.deepest = patch.deepest.max(depths[at]);
            let right = (at % shape.width + 1 < shape.width).then(|| at + 1);
            let below = (at + shape.width < of.len()).then(|| at + shape.width);
            for next in [right, below].into_iter().flatten() {
                let other = of[next];
                if other != own && other != NOTHING {
                    let border = borders.entry((own.min(other), own.max(other))).or_default();
                    border.0 += f64::from(bends[at].max(bends[next]));
                    border.1 += 1;
                }
            }
        }
        for ((a, b), (sum, count)) in borders {
            let cost = (sum / f64::from(count) / BORDER).powi(3) * CROSSING;
            all[a as usize].neighbours.push((b, cost));
            all[b as usize].neighbours.push((a, cost));
        }
        Self { of, depths, all }
    }

    /// The patches that a stroke means, not those that it only grazes. `line` has the pixels in the
    /// middle of the brush, `brush` all of them.
    pub(crate) fn meant(&self, line: &[usize], brush: &[usize]) -> Vec<u32> {
        #[derive(Default)]
        struct Hit {
            line: usize,
            brush: usize,
            depth: f32,
        }
        let mut hits: BTreeMap<u32, Hit> = BTreeMap::new();
        for at in line {
            let hit = hits.entry(self.of[*at]).or_default();
            hit.line += 1;
            hit.depth = hit.depth.max(self.depths[*at]);
        }
        for at in brush {
            hits.entry(self.of[*at]).or_default().brush += 1;
        }
        hits.remove(&NOTHING);
        let on_model: usize = hits.values().map(|h| h.line).sum();
        let is_meant = |patch: u32, hit: &Hit| {
            let patch = &self.all[patch as usize];
            f64::from(hit.depth) >= TO_MIDDLE * f64::from(patch.deepest)
                || hit.line as f64 >= OF_LINE * on_model.max(1) as f64
                || hit.brush as f64 >= COVERED * patch.pixels.len() as f64
        };
        let meant = hits.iter().filter(|(patch, hit)| is_meant(**patch, hit));
        let meant: Vec<u32> = meant.map(|(patch, _)| *patch).collect();
        if meant.is_empty() {
            let most = hits.iter().max_by_key(|(_, hit)| (hit.line, hit.brush));
            return most.map(|(patch, _)| *patch).into_iter().collect();
        }
        meant
    }

    /// Patches that belong to the given ones, with what it costs to reach them.
    pub(crate) fn grow(&self, from: &[u32], reach: f64) -> Vec<(u32, f64)> {
        let mut costs = vec![f64::MAX; self.all.len()];
        let mut open = from.to_vec();
        for patch in from {
            costs[*patch as usize] = 0.0;
        }
        while let Some(patch) = open.pop() {
            let cost = costs[patch as usize];
            for (next, crossing) in &self.all[patch as usize].neighbours {
                let sum = cost + crossing;
                if sum < reach && sum < costs[*next as usize] {
                    costs[*next as usize] = sum;
                    open.push(*next);
                }
            }
        }
        let costs = costs.into_iter().enumerate();
        let reached = costs.filter(|(_, cost)| *cost < reach);
        reached.map(|(patch, cost)| (patch as u32, cost)).collect()
    }

    pub(crate) fn pixels(&self, patch: u32) -> &[usize] {
        &self.all[patch as usize].pixels
    }
}

/// How far each pixel is from the border of its patch, about.
fn from_borders(of: &[u32], width: usize) -> Vec<f32> {
    let height = of.len() / width;
    let mut ways = vec![f32::MAX; of.len()];
    let mut visit = |x: usize, y: usize, backwards: bool| {
        let at = y * width + x;
        let mut way = ways[at];
        for (right, down, length) in [(-1, 0, 1.0), (0, -1, 1.0), (-1, -1, 1.41), (1, -1, 1.41)] {
            let (right, down) = if backwards {
                (-right, -down)
            } else {
                (right, down)
            };
            let near = x.checked_add_signed(right).zip(y.checked_add_signed(down));
            let near = near.filter(|(x, y)| *x < width && *y < height);
            if let Some(near) = near.map(|(x, y)| y * width + x) {
                let before = if of[near] == of[at] { ways[near] } else { 0.0 };
                way = way.min(before + length);
            }
        }
        ways[at] = way;
    };
    for y in 0..height {
        (0..width).for_each(|x| visit(x, y, false));
    }
    for y in (0..height).rev() {
        (0..width).rev().for_each(|x| visit(x, y, true));
    }
    ways
}

fn length_one(v: Point) -> Point {
    let length = dot(v, v).sqrt().max(1e-9);
    v.map(|v| v / length)
}

/// Directions without the steps of a scanned or coarse surface.
fn smoothed(shape: &Shape) -> Vec<Point> {
    let (width, height) = (shape.width, shape.height);
    let mut normals = shape.normals.clone();
    for _ in 0..2 {
        let before = normals.clone();
        for (at, own) in normals.iter_mut().enumerate() {
            let Some(depth) = shape.depths[at] else {
                continue;
            };
            let (x, y) = (at % width, at / width);
            let mut sum = [0.0; 3];
            for y in y.saturating_sub(1)..(y + 2).min(height) {
                for x in x.saturating_sub(1)..(x + 2).min(width) {
                    let near = y * width + x;
                    if shape.depths[near].is_some_and(|d| (d - depth).abs() < SAME_SURFACE) {
                        for (sum, value) in sum.iter_mut().zip(before[near]) {
                            *sum += value;
                        }
                    }
                }
            }
            *own = length_one(sum);
        }
    }
    normals
}

/// How strongly the shape bends at each pixel, from 0 to 1. Steps in depth and the end of the model
/// count in full.
fn bends(shape: &Shape) -> Vec<f32> {
    let (width, height) = (shape.width, shape.height);
    let normals = smoothed(shape);
    let bend = |at: usize, from: usize, to: usize, right: f32, up: f32| {
        let depths = [from, at, to].map(|place| shape.depths[place]);
        let [Some(near), Some(middle), Some(far)] = depths else {
            return 1.0;
        };
        let nearer = near - far;
        let slope = (normals[at][0] * right + normals[at][1] * up).abs();
        let slope = slope / normals[at][2].max(STEEPEST);
        // A thin bridge has the same depth on both sides.
        let to_sides = (near - middle).abs().max((far - middle).abs());
        if nearer.abs().max(to_sides) > slope + STEP {
            return 1.0;
        }
        let turn = (1.0 - dot(normals[from], normals[to])).max(0.0).sqrt();
        let way = length_one([right, up, nearer]);
        let is_hollow = dot(minus(normals[to], normals[from]), way) < 0.0;
        turn * if is_hollow { 1.0 } else { RIDGE }
    };
    let mut bends = vec![1.0; shape.depths.len()];
    for (at, own) in bends.iter_mut().enumerate() {
        if shape.depths[at].is_none() {
            continue;
        }
        let (x, y) = (at % width, at / width);
        let (left, right) = (x.saturating_sub(ASIDE), (x + ASIDE).min(width - 1));
        let (above, below) = (y.saturating_sub(ASIDE), (y + ASIDE).min(height - 1));
        let across = bend(
            at,
            y * width + left,
            y * width + right,
            (right - left) as f32,
            0.0,
        );
        let down = bend(
            at,
            above * width + x,
            below * width + x,
            0.0,
            -((below - above) as f32),
        );
        *own = across.max(down).min(1.0);
    }
    bends
}

/// Gives each pixel of the model to a patch. Patches grow from flat places until they meet, so their
/// borders are closed even where a groove has a gap.
fn split(shape: &Shape, bends: &[f32]) -> Vec<u32> {
    let width = shape.width;
    let neighbours = |at: usize| {
        let x = at % width;
        let left = (x > 0).then(|| at - 1);
        let right = (x + 1 < width).then(|| at + 1);
        let above = (at >= width).then(|| at - width);
        let below = (at + width < bends.len()).then(|| at + width);
        let all = [left, right, above, below].into_iter().flatten();
        all.filter(|near| shape.depths[*near].is_some())
    };
    let mut patches = vec![NOTHING; bends.len()];
    let mut seen = vec![false; bends.len()];
    let mut open = BinaryHeap::new();
    let rank = |at: usize| Reverse((bends[at] * 10_000.0) as u32);
    let mut count = NOTHING;
    for start in 0..bends.len() {
        if seen[start] || shape.depths[start].is_none() || bends[start] >= FLAT {
            continue;
        }
        seen[start] = true;
        let mut group = vec![start];
        let mut next = 0;
        while let Some(at) = group.get(next).copied() {
            next += 1;
            for near in neighbours(at) {
                if !seen[near] && bends[near] < FLAT {
                    seen[near] = true;
                    group.push(near);
                }
            }
        }
        if group.len() >= SMALLEST_START {
            count += 1;
            for at in group {
                patches[at] = count;
                open.push((rank(at), at));
            }
        }
    }
    while let Some((_, at)) = open.pop() {
        for near in neighbours(at) {
            if patches[near] == NOTHING {
                patches[near] = patches[at];
                open.push((rank(near), near));
            }
        }
    }
    patches
}
