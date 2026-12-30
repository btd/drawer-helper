//! Turns strokes and clicks in a picture into outlines of its parts. Knows nothing about paints.

use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
    ops::Range,
    sync::Arc,
};

use image::imageops;

use crate::{
    colour::{Colour, Lab},
    model::Shape,
    patches::Patches,
    photo::Picture,
    reference::{Outline, each_pixel},
};

/// Longer side of the copy that strokes work on, in pixels.
const CANVAS: u32 = 900;
/// How far a mark grows. Each step costs what it differs from the marked colours and its neighbour.
const REACH: f64 = 8.0;
/// Taking away grows less far, as a part of `REACH`, so that one stroke does not remove everything.
const TAKE_AWAY: f64 = 0.5;
/// How many typical colours a stroke has, from dark to light.
const STROKE_COLOURS: usize = 6;

/// Removes grain and the pattern of compression.
const BLUR: f32 = 1.2;
/// Chroma from which a colour counts as coloured, so that light and shadow matter little.
const COLOURED: f64 = 12.0;
const LIGHTNESS_OF_COLOURED: f64 = 0.12;
const LIGHTNESS_OF_GREY: f64 = 0.45;
const LIGHTNESS_AT_EDGES: f64 = 0.35;
const EDGE: f64 = 0.9;
/// Difference from the marked colours that costs nothing.
const FREE: f64 = 9.0;
const FAR: f64 = 0.006;
const STEP: f64 = 0.004;
/// Costs are counted in thousandths.
const UNIT: f64 = 1000.0;

/// How far an outline may lie from the edge of its pixels, in pixels of the canvas.
const DEVIATION: f64 = 1.5;
/// Islands and holes with a smaller share of the area are left out.
const SMALLEST: f64 = 0.005;
const DECIMALS: f64 = 10_000.0;

/// A picture that is prepared for outlining.
#[derive(Debug)]
pub struct Canvas {
    width: usize,
    height: usize,
    seen: Seen,
}

/// What strokes follow.
#[derive(Debug)]
enum Seen {
    Colours(Vec<Lab>),
    Patches(Patches),
}

impl Canvas {
    pub fn new(picture: &Picture) -> Self {
        let smooth = imageops::blur(&picture.reduced(CANVAS), BLUR);
        Self {
            width: smooth.width() as usize,
            height: smooth.height() as usize,
            seen: Seen::Colours(smooth.pixels().map(|p| Colour::Rgb(p.0).lab()).collect()),
        }
    }

    /// Strokes follow the grooves and edges of a model.
    pub fn of_shape(shape: &Shape) -> Self {
        Self {
            width: shape.width,
            height: shape.height,
            seen: Seen::Patches(Patches::new(shape)),
        }
    }

    fn neighbours(&self, at: usize) -> impl Iterator<Item = usize> + use<> {
        let (width, height) = (self.width, self.height);
        let (x, y) = (at % width, at / width);
        let left = (x > 0).then(|| at - 1);
        let right = (x + 1 < width).then(|| at + 1);
        let above = (y > 0).then(|| at - width);
        let below = (y + 1 < height).then(|| at + width);
        [left, right, above, below].into_iter().flatten()
    }

    /// The pixels under the brush.
    fn under(&self, points: &[[f64; 2]], radius: f64) -> Vec<usize> {
        let (width, height) = (self.width as f64, self.height as f64);
        let radius = (radius * width.max(height)).max(0.5);
        let points = points.iter().map(|[x, y]| [x * width, y * height]);
        let points: Vec<[f64; 2]> = points.collect();
        let mut pixels = Vec::new();
        let inside = |from: f64, to: f64, size: usize| -> Range<usize> {
            let end = |v: f64| (v.max(0.0) as usize).min(size);
            end((from - radius).floor())..end((to + radius).ceil())
        };
        for (index, from) in points.iter().enumerate() {
            let to = points.get(index + 1).unwrap_or(from);
            for y in inside(from[1].min(to[1]), from[1].max(to[1]), self.height) {
                for x in inside(from[0].min(to[0]), from[0].max(to[0]), self.width) {
                    if distance_to_line([x as f64 + 0.5, y as f64 + 0.5], *from, *to) <= radius {
                        pixels.push(y * self.width + x);
                    }
                }
            }
        }
        // A brush smaller than a pixel still marks the one it is on.
        for [x, y] in points {
            if (0.0..width).contains(&x) && (0.0..height).contains(&y) {
                pixels.push(y as usize * self.width + x as usize);
            }
        }
        pixels.sort_unstable();
        pixels.dedup();
        pixels
    }

    /// The pixels that a mark means, and all that belong to them with what it costs to reach them.
    fn grow(&self, mark: &Mark, reach: f64) -> (Vec<usize>, HashMap<usize, u16>) {
        let under = self.under(&mark.points, mark.radius);
        match &self.seen {
            Seen::Colours(pixels) => {
                let grown = self.follow_colours(pixels, &under, reach);
                (under, grown)
            }
            Seen::Patches(patches) => {
                let meant = patches.meant(&self.under(&mark.points, 0.0), &under);
                let grown = patches.grow(&meant, reach).into_iter();
                let grown = grown.flat_map(|(patch, cost)| {
                    let pixels = patches.pixels(patch).iter();
                    pixels.map(move |at| (*at, (cost * UNIT) as u16))
                });
                let pixels = |patch: &u32| patches.pixels(*patch).iter().copied();
                (meant.iter().flat_map(pixels).collect(), grown.collect())
            }
        }
    }

    fn follow_colours(&self, pixels: &[Lab], marked: &[usize], reach: f64) -> HashMap<usize, u16> {
        let limit = (reach * UNIT) as u32;
        let typical = typical(marked.iter().map(|at| pixels[*at]).collect());
        let mut costs = vec![u32::MAX; pixels.len()];
        let mut open = BinaryHeap::new();
        let mut reached = HashMap::new();
        for at in marked {
            costs[*at] = 0;
            open.push((Reverse(0), *at));
        }
        while let Some((Reverse(cost), at)) = open.pop() {
            if cost > costs[at] {
                continue;
            }
            reached.insert(at, cost as u16);
            let own = pixels[at];
            for next in self.neighbours(at) {
                if costs[next] <= cost {
                    continue;
                }
                let colour = pixels[next];
                let edge = difference(own, colour, LIGHTNESS_AT_EDGES);
                let far = typical.iter().map(|t| from_typical(colour, *t));
                let far = (far.fold(f64::MAX, f64::min) - FREE).max(0.0);
                let step = edge * EDGE + far * far * FAR + STEP;
                let sum = cost + (step * UNIT).min(f64::from(u16::MAX)) as u32;
                if sum < limit && sum < costs[next] {
                    costs[next] = sum;
                    open.push((Reverse(sum), next));
                }
            }
        }
        reached
    }
}

/// Colours of a stroke, evenly from dark to light.
fn typical(mut colours: Vec<Lab>) -> Vec<Lab> {
    colours.sort_by(|a, b| a.l.total_cmp(&b.l));
    let count = STROKE_COLOURS.min(colours.len());
    let at = |i: usize| colours[(i * 2 + 1) * colours.len() / (2 * count)];
    (0..count).map(at).collect()
}

/// Difference of two colours in which lightness counts only in part.
fn difference(a: Lab, b: Lab, lightness: f64) -> f64 {
    let light = (a.l - b.l) * lightness;
    (light * light + (a.a - b.a).powi(2) + (a.b - b.b).powi(2)).sqrt()
}

/// A coloured part loses chroma in shadow, so the chroma is compared at the same lightness.
fn from_typical(mut colour: Lab, typical: Lab) -> f64 {
    if typical.a.hypot(typical.b) <= COLOURED {
        return difference(colour, typical, LIGHTNESS_OF_GREY);
    }
    if colour.l > 1.0 {
        let light = (typical.l / colour.l.max(8.0)).clamp(0.5, 2.0);
        colour.a *= light;
        colour.b *= light;
    }
    difference(colour, typical, LIGHTNESS_OF_COLOURED)
}

fn distance_to_line(point: [f64; 2], from: [f64; 2], to: [f64; 2]) -> f64 {
    let (across, down) = (to[0] - from[0], to[1] - from[1]);
    let length = across * across + down * down;
    let along = (point[0] - from[0]) * across + (point[1] - from[1]) * down;
    let along = if length > 0.0 {
        (along / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (point[0] - from[0] - along * across).hypot(point[1] - from[1] - along * down)
}

/// A stroke, or a click if it has one point.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    /// `[x, y]` as fractions of the picture.
    pub points: Vec<[f64; 2]>,
    /// Of the brush, as a fraction of the longer side.
    pub radius: f64,
    /// Whether it adds to the selection or takes away from it.
    pub adds: bool,
}

/// What is known about a pixel.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pixel {
    /// Cost to reach it from marks that add, and from those that take away.
    add: u16,
    remove: u16,
    /// Marked by the user, so later marks do not change it by growing.
    marked: Option<bool>,
}

const UNKNOWN: Pixel = Pixel {
    add: u16::MAX,
    remove: u16::MAX,
    marked: None,
};

impl Pixel {
    fn is_chosen(self) -> bool {
        self.marked
            .unwrap_or(self.add < u16::MAX && self.remove >= self.add)
    }
}

/// The part of a picture that is being outlined.
#[derive(Debug)]
pub struct Selection {
    canvas: Arc<Canvas>,
    pixels: Vec<Pixel>,
    /// What each mark replaced.
    before: Vec<Vec<(usize, Pixel)>>,
    /// Given at the start. They stay exact until something is marked.
    saved: Vec<Outline>,
}

impl Selection {
    /// Starts with saved outlines, or empty.
    pub fn new(canvas: Arc<Canvas>, saved: &[Outline]) -> Self {
        let mut pixels = vec![UNKNOWN; canvas.width * canvas.height];
        let size = (canvas.width as u32, canvas.height as u32);
        // Everything that takes away reaches this far, so it can correct saved outlines.
        let add = (REACH * TAKE_AWAY * UNIT) as u16;
        each_pixel(saved, size, |at| pixels[at].add = add);
        Self {
            canvas,
            pixels,
            before: Vec::new(),
            saved: saved.to_vec(),
        }
    }

    pub fn canvas(&self) -> &Arc<Canvas> {
        &self.canvas
    }

    /// Whether the mark is in the picture at all, and on the model if it shows one.
    pub fn mark(&mut self, mark: &Mark) -> bool {
        let reach = if mark.adds { REACH } else { REACH * TAKE_AWAY };
        let (marked, grown) = self.canvas.grow(mark, reach);
        if marked.is_empty() {
            return false;
        }
        let mut before = Vec::with_capacity(grown.len());
        for (at, cost) in grown {
            let pixel = &mut self.pixels[at];
            before.push((at, *pixel));
            let own = if mark.adds {
                &mut pixel.add
            } else {
                &mut pixel.remove
            };
            *own = cost.min(*own);
        }
        for at in marked {
            self.pixels[at].marked = Some(mark.adds);
        }
        self.before.push(before);
        true
    }

    /// Adds a shape drawn by its corners, or takes it away.
    pub fn draw(&mut self, shape: &Outline, adds: bool) -> bool {
        let size = (self.canvas.width as u32, self.canvas.height as u32);
        let mut before = Vec::new();
        let pixels = &mut self.pixels;
        each_pixel(std::slice::from_ref(shape), size, |at| {
            before.push((at, pixels[at]));
            pixels[at].marked = Some(adds);
        });
        let is_drawn = !before.is_empty();
        if is_drawn {
            self.before.push(before);
        }
        is_drawn
    }

    /// Takes back the last mark or shape. `false` if there is none.
    pub fn undo(&mut self) -> bool {
        let Some(before) = self.before.pop() else {
            return false;
        };
        for (at, pixel) in before {
            self.pixels[at] = pixel;
        }
        true
    }

    /// The chosen pixels, without single gaps and spikes.
    fn chosen(&self) -> Vec<bool> {
        let mut chosen: Vec<bool> = self.pixels.iter().map(|p| p.is_chosen()).collect();
        for fills in [true, true, false, false] {
            let now = chosen.clone();
            for (at, own) in chosen.iter_mut().enumerate().filter(|(_, c)| **c != fills) {
                let near = self.canvas.neighbours(at).filter(|n| now[*n]).count();
                if fills && near >= 3 {
                    *own = true;
                } else if !fills && near <= 1 {
                    *own = false;
                }
            }
        }
        for (own, pixel) in chosen.iter_mut().zip(&self.pixels) {
            *own = pixel.marked.unwrap_or(*own);
        }
        chosen
    }

    /// Outlines of everything that is chosen. A hole is joined to the edge around it by a cut
    /// without width, because outlines of one area add up.
    pub fn outlines(&self) -> Vec<Outline> {
        if self.before.is_empty() {
            return self.saved.clone();
        }
        let mut chosen = self.chosen();
        let smallest = SMALLEST * chosen.iter().filter(|c| **c).count() as f64;
        for is_hole in [false, true] {
            self.leave_out(&mut chosen, is_hole, smallest);
        }
        let (width, height) = (self.canvas.width, self.canvas.height);
        let pieces = pieces(&chosen, width, height);
        let fraction = |v: f64, size: usize| (v / size as f64 * DECIMALS).round() / DECIMALS;
        let outline = |piece: Piece| {
            let corners = piece.joined().into_iter();
            corners
                .map(|[x, y]| vec![fraction(x, width), fraction(y, height)])
                .collect()
        };
        pieces.into_iter().map(outline).collect()
    }

    /// Drops islands, or fills holes, that are too small and were not marked by the user.
    fn leave_out(&self, chosen: &mut [bool], is_hole: bool, smallest: f64) {
        let is_part = |chosen: &[bool], at: usize| chosen[at] != is_hole;
        let mut seen = vec![false; chosen.len()];
        for start in 0..chosen.len() {
            if seen[start] || !is_part(chosen, start) {
                continue;
            }
            seen[start] = true;
            let mut group = vec![start];
            let mut next = 0;
            while let Some(at) = group.get(next).copied() {
                next += 1;
                for near in self.canvas.neighbours(at) {
                    if !seen[near] && is_part(chosen, near) {
                        seen[near] = true;
                        group.push(near);
                    }
                }
            }
            let is_marked = |at: &usize| self.pixels[*at].marked == Some(!is_hole);
            if (group.len() as f64) < smallest && !group.iter().any(is_marked) {
                for at in group {
                    chosen[at] = is_hole;
                }
            }
        }
    }
}

type Ring = Vec<[f64; 2]>;

/// Connected pixels: the ring around them and those around their holes.
struct Piece {
    around: Ring,
    holes: Vec<Ring>,
}

/// Follows the edges of the chosen pixels. They lie to the right of the way.
fn pieces(chosen: &[bool], width: usize, height: usize) -> Vec<Piece> {
    let is_in = |x: isize, y: isize| {
        let on = x >= 0 && y >= 0 && x < width as isize && y < height as isize;
        on && chosen[y as usize * width + x as usize]
    };
    // Whether the edge that leaves a corner in a direction has a chosen pixel only on its right.
    // Directions are right, down, left, up.
    const WAYS: [[isize; 2]; 4] = [[1, 0], [0, 1], [-1, 0], [0, -1]];
    let is_edge = |[x, y]: [isize; 2], way: usize| {
        let (right, left) = match way {
            0 => ([x, y], [x, y - 1]),
            1 => ([x - 1, y], [x, y]),
            2 => ([x - 1, y - 1], [x - 1, y]),
            _ => ([x, y - 1], [x - 1, y - 1]),
        };
        is_in(right[0], right[1]) && !is_in(left[0], left[1])
    };
    let mut rings = Vec::new();
    let mut seen = vec![false; (width + 1) * (height + 1)];
    for y in 0..=height as isize {
        for x in 0..=width as isize {
            let index = |[x, y]: [isize; 2]| y as usize * (width + 1) + x as usize;
            // Every ring has an edge that leads to the right.
            if seen[index([x, y])] || !is_edge([x, y], 0) {
                continue;
            }
            let mut ring = Vec::new();
            let (mut at, mut way) = ([x, y], 0);
            loop {
                if way == 0 {
                    seen[index(at)] = true;
                }
                at = [at[0] + WAYS[way][0], at[1] + WAYS[way][1]];
                // The sharpest turn to the right first, so that pixels that only touch at a
                // corner stay apart.
                let turns = [way + 1, way, way + 3].map(|w| w % 4);
                let next = turns.into_iter().find(|w| is_edge(at, *w));
                let next = next.expect("an edge always continues");
                if next != way {
                    ring.push(at.map(|v| v as f64));
                }
                way = next;
                if at == [x, y] && way == 0 {
                    break;
                }
            }
            rings.push(ring);
        }
    }
    let (around, holes): (Vec<Ring>, Vec<Ring>) =
        rings.into_iter().partition(|r| twice_the_area(r) > 0.0);
    let mut pieces: Vec<Piece> = around
        .into_iter()
        .map(|around| Piece {
            around,
            holes: Vec::new(),
        })
        .collect();
    for hole in holes {
        // The smallest ring around a hole is the one of its piece.
        let inside = pieces.iter_mut().filter(|p| is_inside(&p.around, &hole));
        let own =
            inside.min_by(|a, b| twice_the_area(&a.around).total_cmp(&twice_the_area(&b.around)));
        own.expect("a hole lies in a piece").holes.push(hole);
    }
    pieces
}

/// Positive if the inside lies to the right of the way, with y pointing down.
fn twice_the_area(ring: &[[f64; 2]]) -> f64 {
    let next = ring.iter().cycle().skip(1);
    ring.iter()
        .zip(next)
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum()
}

/// Whether a hole lies inside, by a pixel beside its first corner.
fn is_inside(ring: &Ring, hole: &Ring) -> bool {
    let (from, to) = (hole[0], hole[1]);
    let length = (to[0] - from[0]).hypot(to[1] - from[1]);
    let along = [0, 1].map(|i| (to[i] - from[i]) / length / 2.0);
    // Half a pixel along the edge, and half a pixel to its right.
    let [x, y] = [from[0] + along[0] - along[1], from[1] + along[1] + along[0]];
    let next = ring.iter().cycle().skip(1);
    let crossed = ring.iter().zip(next).filter(|(a, b)| {
        (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0]
    });
    crossed.count() % 2 == 1
}

impl Piece {
    /// One simplified ring, with its holes joined at their closest corners.
    fn joined(self) -> Ring {
        let mut ring = simplified(&self.around);
        let holes = self.holes.iter().map(simplified);
        let mut holes: Vec<Ring> = holes.filter(|h| h.len() >= 3).collect();
        while !holes.is_empty() {
            let mut closest = (f64::MAX, 0, 0, 0);
            for (own, hole) in holes.iter().enumerate() {
                for (to, b) in hole.iter().enumerate() {
                    for (from, a) in ring.iter().enumerate() {
                        let distance = (a[0] - b[0]).hypot(a[1] - b[1]);
                        if distance < closest.0 {
                            closest = (distance, own, from, to);
                        }
                    }
                }
            }
            let (_, own, from, to) = closest;
            let mut hole = holes.swap_remove(own);
            hole.rotate_left(to);
            hole.push(hole[0]);
            let start = ring[from];
            let there_and_back = hole.into_iter().chain([start]);
            ring.splice(from + 1..from + 1, there_and_back);
        }
        ring
    }
}

/// Fewer corners, none of which lies further than `DEVIATION` from the ring.
fn simplified(ring: &Ring) -> Ring {
    let far = |from: [f64; 2]| {
        let distance = |p: &[f64; 2]| (p[0] - from[0]).hypot(p[1] - from[1]);
        let corners = ring.iter().enumerate();
        let furthest = corners.max_by(|a, b| distance(a.1).total_cmp(&distance(b.1)));
        furthest.map_or(0, |(index, _)| index)
    };
    // Two corners that are as far apart as possible stay.
    let first = far(ring[0]);
    let mut open: Ring = ring[first..]
        .iter()
        .chain(&ring[..=first])
        .copied()
        .collect();
    let second = far(ring[first]);
    let second = (second + ring.len() - first) % ring.len();
    let mut kept = vec![false; open.len()];
    kept[0] = true;
    kept[second] = true;
    let mut parts = vec![(0, second), (second, open.len() - 1)];
    while let Some((from, to)) = parts.pop() {
        let inner = from + 1..to;
        let distance = |at: &usize| distance_to_line(open[*at], open[from], open[to]);
        let furthest = inner.max_by(|a, b| distance(a).total_cmp(&distance(b)));
        if let Some(at) = furthest.filter(|at| distance(at) > DEVIATION) {
            kept[at] = true;
            parts.extend([(from, at), (at, to)]);
        }
    }
    let mut kept = kept.into_iter();
    open.retain(|_| kept.next() == Some(true));
    // A shape of a few pixels would vanish.
    if twice_the_area(&open).abs() < twice_the_area(ring).abs() / 2.0 {
        return ring.clone();
    }
    open
}

/// The lines of an outline that are drawn: without cuts, which lead to a hole and back. Lines that
/// close have the same corner first and last.
pub fn drawn_lines(outline: &Outline) -> Vec<Vec<[f64; 2]>> {
    let corners: Vec<[f64; 2]> = outline.iter().map(|c| [c[0], c[1]]).collect();
    let next = corners.iter().copied().cycle().skip(1);
    let edges: Vec<_> = corners.iter().copied().zip(next).collect();
    let bits = |[x, y]: [f64; 2]| [x.to_bits(), y.to_bits()];
    let ways: std::collections::HashSet<_> =
        edges.iter().map(|(a, b)| (bits(*a), bits(*b))).collect();
    let mut lines: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut open: Vec<Vec<[f64; 2]>> = Vec::new();
    for (from, to) in edges {
        if from == to || ways.contains(&(bits(to), bits(from))) {
            continue;
        }
        match open.iter().position(|l| l.last() == Some(&from)) {
            Some(own) => {
                open[own].push(to);
                if open[own][0] == to {
                    lines.push(open.swap_remove(own));
                }
            }
            None => open.push(vec![from, to]),
        }
    }
    // The first line starts in the middle of a ring if a cut ends there.
    while let Some(mut line) = open.pop() {
        while let Some(own) = open.iter().position(|l| l.first() == line.last()) {
            line.extend(open.swap_remove(own).into_iter().skip(1));
        }
        if let Some(own) = open.iter().position(|l| l.last() == line.first()) {
            open[own].extend(line.into_iter().skip(1));
            continue;
        }
        lines.push(line);
    }
    lines
}
