//! Pictures of a figure whose parts are known exactly, and a user who outlines them.
#![allow(dead_code)]

use std::{path::Path, thread};

use image::{Rgb, RgbImage};
use paint_core::{outline::Mark, photo::Picture, reference::Outline};

pub const PARTS: [&str; 9] = [
    "ground", "cloak", "armour", "belt", "boots", "face", "sword", "shield", "hair",
];
/// Not one of the parts.
const NOTHING: u8 = 99;
const WIDTH: u32 = 620;
const HEIGHT: u32 = 800;
/// Fewest pixels of a part that is outlined.
const SMALLEST: usize = 300;
/// Radius of the brush in pixels.
const BRUSH: f64 = 5.0;

const SCHEMES: [(&str, [u32; 9]); 3] = [
    (
        "vivid",
        [
            0x5a5648, 0x4b2f9b, 0x9aa0a8, 0x7a4a22, 0x4a2a18, 0xd8a080, 0xc0c4cc, 0xa03020,
            0x5a3010,
        ],
    ),
    (
        "similar",
        [
            0x5a5648, 0x7a4a2a, 0x9aa0a8, 0x5a3418, 0x4a2a18, 0xd8a080, 0xb0a070, 0x8a5a2a,
            0x3a2010,
        ],
    ),
    (
        "greys",
        [
            0x505050, 0x303238, 0x8a9098, 0x3a3028, 0x26221e, 0xc89878, 0xc0c4cc, 0x5a6470,
            0x888480,
        ],
    ),
];

pub struct Figure {
    pub name: &'static str,
    pub picture: Picture,
    /// The part that each pixel shows.
    parts: Vec<u8>,
}

/// The same figure with clearly different colours, with similar browns, and with greys.
pub fn figures(dir: &Path) -> Vec<Figure> {
    let draw = |(name, colours): (&'static str, [u32; 9])| {
        let file = dir.join(format!("{name}.png"));
        let (image, parts) = render(colours.map(linear));
        image.save(&file).unwrap();
        Figure {
            name,
            picture: Picture::open(&file).unwrap(),
            parts,
        }
    };
    thread::scope(|scope| {
        let drawn = SCHEMES.map(|scheme| scope.spawn(move || draw(scheme)));
        drawn.map(|d| d.join().unwrap()).into()
    })
}

impl Figure {
    /// The parts that are large enough to outline, except the ground.
    pub fn parts(&self) -> impl Iterator<Item = (&'static str, Mask)> + '_ {
        let parts = PARTS.iter().enumerate().skip(1);
        let mask = |part: usize| Mask(self.parts.iter().map(|p| usize::from(*p) == part).collect());
        parts
            .map(move |(part, name)| (*name, mask(part)))
            .filter(|(_, mask)| mask.count() >= SMALLEST)
    }

    pub fn part(&self, name: &str) -> Mask {
        self.parts().find(|(n, _)| *n == name).unwrap().1
    }
}

/// Some pixels of a figure.
#[derive(Clone)]
pub struct Mask(pub Vec<bool>);

impl Mask {
    /// What outlines enclose, by the centre of each pixel.
    pub fn inside(outlines: &[Outline]) -> Self {
        let mut mask = vec![false; (WIDTH * HEIGHT) as usize];
        for outline in outlines {
            for y in 0..HEIGHT {
                let centre = (f64::from(y) + 0.5) / f64::from(HEIGHT);
                let next = outline.iter().cycle().skip(1);
                let crossed = outline.iter().zip(next);
                let mut crossed: Vec<f64> = crossed
                    .filter(|(a, b)| (a[1] <= centre) != (b[1] <= centre))
                    .map(|(a, b)| a[0] + (centre - a[1]) / (b[1] - a[1]) * (b[0] - a[0]))
                    .collect();
                crossed.sort_by(f64::total_cmp);
                for span in crossed.chunks(2) {
                    for x in 0..WIDTH {
                        let at = (f64::from(x) + 0.5) / f64::from(WIDTH);
                        if at > span[0] && at <= span[1] {
                            mask[(y * WIDTH + x) as usize] = true;
                        }
                    }
                }
            }
        }
        Self(mask)
    }

    pub fn count(&self) -> usize {
        self.0.iter().filter(|p| **p).count()
    }

    pub fn without(&self, other: &Self) -> Self {
        Self(self.0.iter().zip(&other.0).map(|(a, b)| *a && !b).collect())
    }

    /// Shared pixels in relation to all of both.
    pub fn overlap(&self, other: &Self) -> f64 {
        let pairs = || self.0.iter().zip(&other.0);
        let shared = pairs().filter(|(a, b)| **a && **b).count();
        let all = pairs().filter(|(a, b)| **a || **b).count();
        shared as f64 / all.max(1) as f64
    }

    pub fn has(&self, [x, y]: [f64; 2]) -> bool {
        let at = |v: f64, size: u32| ((v * f64::from(size)) as u32).min(size - 1);
        self.0[(at(y, HEIGHT) * WIDTH + at(x, WIDTH)) as usize]
    }

    /// Exact outlines: one box for each row of pixels.
    pub fn outlines(&self) -> Vec<Outline> {
        let corner = |x: u32, y: u32| {
            vec![
                f64::from(x) / f64::from(WIDTH),
                f64::from(y) / f64::from(HEIGHT),
            ]
        };
        let mut boxes = Vec::new();
        for y in 0..HEIGHT {
            let row = &self.0[(y * WIDTH) as usize..((y + 1) * WIDTH) as usize];
            let mut x = 0;
            for run in row.chunk_by(|a, b| a == b) {
                let end = x + run.len() as u32;
                if run[0] {
                    boxes.push(vec![
                        corner(x, y),
                        corner(end, y),
                        corner(end, y + 1),
                        corner(x, y + 1),
                    ]);
                }
                x = end;
            }
        }
        boxes
    }

    /// The pixel deepest inside, and its distance from the edge in steps.
    fn deepest(&self) -> (usize, i32) {
        let (width, mask) = (WIDTH as usize, &self.0);
        let mut depth = vec![0; mask.len()];
        for at in width..mask.len() {
            if mask[at] && at % width > 0 {
                depth[at] = 1 + depth[at - 1].min(depth[at - width]);
            }
        }
        let mut deepest = (0, 0);
        for at in (0..mask.len()).rev().filter(|at| mask[*at]) {
            let is_inside = at + width < mask.len() && at % width + 1 < width;
            depth[at] = if is_inside {
                depth[at].min(1 + depth[at + 1].min(depth[at + width]))
            } else {
                0
            };
            if depth[at] > deepest.1 {
                deepest = (at, depth[at]);
            }
        }
        deepest
    }

    /// The longest straight stroke through the deepest place that keeps away from the edge.
    fn stroke(&self) -> Option<(Vec<[f64; 2]>, i32)> {
        const LONGEST: f64 = 160.0;
        let (start, depth) = self.deepest();
        if depth < 2 {
            return None;
        }
        let width = WIDTH as usize;
        let (x, y) = ((start % width) as f64, (start / width) as f64);
        let is_in = |x: f64, y: f64| {
            let on = x >= 0.0 && y >= 0.0 && x < f64::from(WIDTH) && y < f64::from(HEIGHT);
            on && self.0[y as usize * width + x as usize]
        };
        let ahead = (f64::from(depth) * 0.5).max(3.0);
        let mut longest = [(x, y), (x, y)];
        let mut length = 0.0;
        for step in 0..12 {
            let angle = f64::from(step) * std::f64::consts::PI / 12.0;
            let ends = [1.0, -1.0].map(|way| {
                let at = |r: f64| (x + way * r * angle.cos(), y + way * r * angle.sin());
                let mut reached = 0.0;
                while reached < LONGEST && {
                    let (x, y) = at(reached + 7.0 + ahead);
                    is_in(x, y)
                } {
                    reached += 7.0;
                }
                (at(reached), reached)
            });
            if ends[0].1 + ends[1].1 > length {
                length = ends[0].1 + ends[1].1;
                longest = [ends[0].0, ends[1].0];
            }
        }
        let points =
            longest.map(|(x, y)| [(x + 0.5) / f64::from(WIDTH), (y + 0.5) / f64::from(HEIGHT)]);
        Some((points.into(), depth))
    }

    /// How a user would correct `drawn` to get this: a stroke through the largest mistake.
    pub fn correction(&self, drawn: &Self) -> Option<Mark> {
        let (missing, too_much) = (self.without(drawn), drawn.without(self));
        let adds = missing.deepest().1 >= too_much.deepest().1;
        let mistake = if adds { missing } else { too_much };
        let (points, depth) = mistake.stroke()?;
        let radius = BRUSH.min(f64::from(depth / 2)) / f64::from(HEIGHT);
        Some(Mark {
            points,
            radius,
            adds,
        })
    }
}

// The figure is a set of rounded bodies, drawn by following a ray for each pixel.

type V = [f64; 3];

fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn times(a: V, k: f64) -> V {
    a.map(|v| v * k)
}

fn minus(a: V, b: V) -> V {
    add(a, times(b, -1.0))
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn length(a: V) -> f64 {
    dot(a, a).sqrt()
}

fn unit(a: V) -> V {
    times(a, 1.0 / length(a))
}

fn capsule(p: V, from: V, to: V, radius: f64) -> f64 {
    let (along, own) = (minus(to, from), minus(p, from));
    let at = (dot(own, along) / dot(along, along)).clamp(0.0, 1.0);
    length(minus(own, times(along, at))) - radius
}

fn ellipsoid(p: V, centre: V, radii: V) -> f64 {
    let q = minus(p, centre);
    let k = length([q[0] / radii[0], q[1] / radii[1], q[2] / radii[2]]);
    (k - 1.0) * radii[0].min(radii[1]).min(radii[2])
}

fn block(p: V, centre: V, half: V, round: f64) -> f64 {
    let q = minus(p, centre);
    let d = [0, 1, 2].map(|i| q[i].abs() - half[i]);
    let outside = length(d.map(|v| v.max(0.0)));
    outside + d[0].max(d[1]).max(d[2]).min(0.0) - round
}

fn cloak(p: V) -> f64 {
    let down = ((0.75 - p[1]) / 1.7).clamp(0.0, 1.0);
    let folds = ((p[2] + 0.25).atan2(p[0]) * 11.0).sin();
    let folds = 0.045 * folds * ((0.8 - p[1]) / 1.7).clamp(0.0, 1.0);
    let round = (p[0] / 1.15).hypot(p[2] + 0.12);
    let shell = (round - 0.35 - 0.42 * down - folds).abs() - 0.025;
    shell.max(p[1] - 0.72).max(-0.85 - p[1]).max(p[2] - 0.12) * 0.6
}

/// Distance to the closest body, and its part.
fn scene(p: V) -> (f64, usize) {
    let mut closest = (1e9, 0);
    let mut body = |distance: f64, part| {
        if distance < closest.0 {
            closest = (distance, part);
        }
    };
    body(ellipsoid(p, [0.0, -1.05, 0.0], [0.95, 0.12, 0.95]), 0);
    body(cloak(p), 1);
    body(ellipsoid(p, [0.0, 0.38, 0.05], [0.34, 0.36, 0.24]), 2);
    for s in [-1.0, 1.0] {
        body(ellipsoid(p, [s * 0.4, 0.6, 0.05], [0.2, 0.17, 0.2]), 2);
        let arm = [[s * 0.45, 0.5, 0.08], [s * 0.5, 0.12, 0.25]];
        body(capsule(p, arm[0], arm[1], 0.095), 2);
        let leg = [[s * 0.16, 0.0, 0.08], [s * 0.2, -0.45, 0.12]];
        body(capsule(p, leg[0], leg[1], 0.13), 2);
        let boot = [[s * 0.2, -0.5, 0.12], [s * 0.21, -0.85, 0.12]];
        body(capsule(p, boot[0], boot[1], 0.12), 4);
        let foot = [[s * 0.21, -0.88, 0.12], [s * 0.23, -0.9, 0.32]];
        body(capsule(p, foot[0], foot[1], 0.09), 4);
    }
    body(ellipsoid(p, [0.0, 0.06, 0.06], [0.33, 0.07, 0.26]), 3);
    body(block(p, [0.0, 0.06, 0.32], [0.05, 0.05, 0.02], 0.01), 6);
    body(ellipsoid(p, [0.0, 0.96, 0.08], [0.16, 0.2, 0.17]), 5);
    let hair = ellipsoid(p, [0.0, 1.04, 0.03], [0.18, 0.2, 0.17]);
    let face = (-(1.01 - p[1]).min(p[2] - 0.1)).max(-(p[2] - 0.13).min(1.08 - p[1]));
    body(hair.max(face), 8);
    body(block(p, [0.52, 0.55, 0.32], [0.035, 0.55, 0.012], 0.005), 6);
    body(ellipsoid(p, [-0.52, 0.08, 0.38], [0.24, 0.32, 0.06]), 7);
    closest
}

fn normal(p: V) -> V {
    const STEP: f64 = 1e-3;
    unit([0, 1, 2].map(|axis| {
        let (mut ahead, mut behind) = (p, p);
        ahead[axis] += STEP;
        behind[axis] -= STEP;
        scene(ahead).0 - scene(behind).0
    }))
}

fn linear(hex: u32) -> V {
    [16, 8, 0].map(|shift| {
        let c = f64::from((hex >> shift) & 255) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    })
}

fn encode(value: f64) -> u8 {
    let c = value.clamp(0.0, 1.0);
    let c = if c < 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (c * 255.0).round() as u8
}

/// The light at a point of a body: two lamps, shadows, dark corners, and shine on metal.
fn light(p: V, part: usize, colour: V) -> V {
    let (lamp, second) = (unit([-0.5, 0.9, 0.8]), unit([0.9, 0.2, 0.3]));
    let up = normal(p);
    let (mut shade, mut far) = (1.0_f64, 0.02);
    while far < 1.2 {
        let distance = scene(add(p, add(times(up, 0.01), times(lamp, far)))).0;
        if distance < 1e-3 {
            shade = 0.15;
            break;
        }
        shade = shade.min(12.0 * distance / far);
        far += distance.max(0.015);
    }
    let corner: f64 = (1..5)
        .map(|n| {
            let r = 0.05 * f64::from(n);
            (r - scene(add(p, times(up, r))).0) / 2f64.powi(n)
        })
        .sum();
    let open = (1.0 - 3.0 * corner).clamp(0.15, 1.0);
    let is_metal = matches!(part, 2 | 6 | 7);
    let (power, strength) = if is_metal { (45.0, 0.9) } else { (18.0, 0.06) };
    let half = unit(add(lamp, [0.0, 0.0, 1.0]));
    let shine = dot(up, half).max(0.0).powf(power) * strength * shade;
    let direct = (0.28 + 0.1 * up[1]) * open + 0.85 * dot(up, lamp).max(0.0) * shade;
    let rim = 0.25 * dot(up, second).max(0.0) * open;
    let mirrored = if is_metal {
        0.25 * (up[1] * 6.0).sin().max(0.0) * open
    } else {
        0.0
    };
    let grain = 1.0 + 0.06 * (p[0] * 91.0).sin() * (p[1] * 83.0).sin();
    [0, 1, 2].map(|i| {
        let second = rim * [0.7, 0.85, 1.0][i] * (0.3 * colour[i] + 0.1);
        colour[i] * (direct * grain + mirrored) + second + shine
    })
}

fn render(colours: [V; 9]) -> (RgbImage, Vec<u8>) {
    let mut image = RgbImage::new(WIDTH, HEIGHT);
    let mut parts = Vec::with_capacity((WIDTH * HEIGHT) as usize);
    let high = f64::from(HEIGHT);
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        let u = (f64::from(x) - f64::from(WIDTH) / 2.0) / high * 2.7;
        let v = -(f64::from(y) - high / 2.0) / high * 2.7 + 0.05;
        let mut seen = ([0.16, 0.17, 0.2].map(|c| c - 0.05 * v), NOTHING);
        let mut far = 0.0;
        for _ in 0..160 {
            let p = [u, v, 3.0 - far];
            let (distance, part) = scene(p);
            if distance < 1.5e-3 {
                seen = (light(p, part, colours[part]), part as u8);
                break;
            }
            far += distance * 0.8;
            if far > 6.0 {
                break;
            }
        }
        *pixel = Rgb(seen.0.map(encode));
        parts.push(seen.1);
    }
    (image, parts)
}
