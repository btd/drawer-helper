//! Shapes with a known surface, drawn as pictures of a model.
#![allow(dead_code)]

use std::f32::consts::{PI, TAU};

use paint_core::{
    model::{Drawn, Shape, View},
    reference::Outline,
    stl::{Direction, Model, Part, Point, Triangle},
};

type Triangles = Vec<Triangle>;

/// A surface from a grid of places.
fn grid(across: usize, along: usize, at: impl Fn(f32, f32) -> Point) -> Triangles {
    let at = |i: usize, j: usize| at(i as f32 / across as f32, j as f32 / along as f32);
    let cells = (0..across).flat_map(|i| (0..along).map(move |j| (i, j)));
    cells
        .flat_map(|(i, j)| {
            let [a, b, c, d] = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            [[a, b, c], [a, c, d]]
        })
        .collect()
}

fn round(radius: impl Fn(f32, f32) -> f32) -> impl Fn(f32, f32) -> Point {
    move |u, v| {
        let (radius, around, down) = (radius(u, v), TAU * u, PI * v);
        [
            radius * down.sin() * around.cos(),
            radius * down.sin() * around.sin(),
            radius * down.cos(),
        ]
    }
}

pub fn ball() -> Triangles {
    grid(200, 100, round(|_, _| 20.0))
}

/// A ball with roughness as fine as on a stone.
pub fn fine_roughness() -> Triangles {
    let rough = |u: f32, v: f32| (40.0 * TAU * u).sin() * (40.0 * PI * v).sin() * (PI * v).sin();
    grid(900, 450, round(move |u, v| 20.0 + 0.35 * rough(u, v)))
}

/// Deep upright folds, as in a cloth that hangs down.
pub fn folds() -> Triangles {
    grid(400, 60, |u, v| {
        [
            (u - 0.5) * 40.0,
            1.4 * (u * 7.0 * TAU).sin(),
            (v - 0.5) * 40.0,
        ]
    })
}

pub fn cylinder() -> Triangles {
    grid(200, 20, |u, v| {
        let around = TAU * u;
        [8.0 * around.cos(), 8.0 * around.sin(), (v - 0.5) * 40.0]
    })
}

fn cuboid(half: Point, middle: Point) -> Triangles {
    let mut shape = Triangles::new();
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        for end in [-1.0, 1.0] {
            let corner = |a: f32, b: f32| {
                let mut corner = middle;
                corner[axis] += end * half[axis];
                corner[u] += a * half[u];
                corner[v] += b * half[v];
                corner
            };
            let [a, b, c, d] = [
                corner(-1.0, -1.0),
                corner(1.0, -1.0),
                corner(1.0, 1.0),
                corner(-1.0, 1.0),
            ];
            shape.extend([[a, b, c], [a, c, d]]);
        }
    }
    shape
}

pub fn cube() -> Triangles {
    cuboid([12.0; 3], [0.0; 3])
}

pub fn plate() -> Triangles {
    cuboid([20.0, 1.0, 20.0], [0.0; 3])
}

/// A plate with 25 raised panels and grooves between them.
pub fn panels() -> Triangles {
    let mut shape = cuboid([20.0, 2.0, 20.0], [0.0; 3]);
    for (i, k) in (-2..=2).flat_map(|i| (-2..=2).map(move |k| (i, k))) {
        let middle = [i as f32 * 7.5, -2.4, k as f32 * 7.5];
        shape.extend(cuboid([2.6, 0.6, 2.6], middle));
    }
    shape
}

/// Radius of the eye, and half the side of the plate that it lies in.
const EYE: [f32; 2] = [3.5, 20.0];

/// A smooth eye in its socket in a plate, as deep as the eye is high.
pub fn eye_in_socket() -> Triangles {
    let [eye, half] = EYE;
    grid(600, 600, |u, v| {
        let [x, z] = [u, v].map(|v| (v - 0.5) * 2.0 * half);
        let from_middle = x.hypot(z) / eye;
        let up = if from_middle < 1.0 {
            2.0 * (1.0 - from_middle * from_middle)
        } else {
            (8.0 * (from_middle - 1.0)).min(2.0)
        };
        [x, -up, z]
    })
}

pub struct Seen {
    pub drawn: Drawn,
    pub shape: Shape,
    pub zoom: f64,
}

pub fn seen(triangles: Triangles, turn: [f64; 2], zoom: f64) -> Seen {
    let corners = || triangles.iter().flatten();
    let bound = |pick: fn(f32, f32) -> f32, from: f32| {
        [0, 1, 2].map(|axis| corners().map(|c| c[axis]).fold(from, pick))
    };
    let part = Part {
        name: "shape".into(),
        files: vec!["shape.stl".into()],
        bounds: [bound(f32::min, f32::MAX), bound(f32::max, f32::MIN)],
        triangles,
    };
    let model = Model {
        parts: vec![part],
        unread: Vec::new(),
        up: Direction::named("z").unwrap(),
        for_printing: false,
    };
    let mut view = View::new("shapes".into(), &model);
    view.turn = turn;
    view.zoom = zoom;
    let drawn = model.picture(&view);
    let shape = Shape::read(&drawn.shape).unwrap();
    Seen { drawn, shape, zoom }
}

/// Seen a little from the side and from above.
pub fn slanted(triangles: Triangles, zoom: f64) -> Seen {
    seen(triangles, [25.0, 25.0], zoom)
}

/// The whole picture.
pub fn everything() -> Vec<Outline> {
    let corners = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    vec![corners.map(|c| c.to_vec()).to_vec()]
}

impl Seen {
    /// The eye of `eye_in_socket`, seen from the front, up to its socket.
    pub fn eye(&self) -> Vec<Outline> {
        let width = self.shape.width;
        let covered = self.shape.depths.iter().enumerate();
        let columns = covered.filter_map(|(at, d)| d.map(|_| at % width));
        let (left, right) = columns.fold((width, 0), |(l, r), x| (l.min(x), r.max(x)));
        let radius = (right - left) as f32 / 2.0 * EYE[0] / EYE[1];
        let sizes = [width, self.shape.height].map(|v| v as f32);
        let corner = |n: u8| {
            let around = f32::from(n) / 40.0 * TAU;
            let at = [radius * around.cos(), radius * around.sin()];
            [0, 1].map(|i| f64::from(0.5 + at[i] / sizes[i])).to_vec()
        };
        vec![(0..40).map(corner).collect()]
    }

    fn side(&self, at: usize) -> Option<usize> {
        self.shape.depths[at]?;
        // Slanted, each side of a box points to another of these.
        let [right, up, near] = self.shape.normals[at];
        let most = [right.abs(), up, near];
        (0..3).max_by(|a, b| most[*a].total_cmp(&most[*b]))
    }

    /// Pixels beside a line where two sides of a box meet.
    pub fn edges_of_a_box(&self) -> Vec<usize> {
        let width = self.shape.width;
        let differs = |at: usize, by: usize| {
            let own = self.side(at);
            own.is_some() && self.side(at + by).is_some_and(|other| Some(other) != own)
        };
        let all = 0..self.shape.depths.len() - width;
        all.filter(|at| at % width != width - 1 && (differs(*at, 1) || differs(*at, width)))
            .collect()
    }

    /// Pixels between the panels, seen from the front.
    pub fn grooves(&self) -> Vec<usize> {
        let depths = self.shape.depths.iter().enumerate();
        depths
            .filter(|(_, d)| d.is_some_and(|d| d > 5.0))
            .map(|(at, _)| at)
            .collect()
    }

    /// How far a pixel is from the nearest of others.
    pub fn distance(&self, at: usize, others: &[usize]) -> f32 {
        let place = |at: usize| {
            [
                (at % self.shape.width) as f32,
                (at / self.shape.width) as f32,
            ]
        };
        let [x, y] = place(at);
        let to = |other: &usize| (place(*other)[0] - x).hypot(place(*other)[1] - y);
        others.iter().map(to).fold(f32::MAX, f32::min)
    }
}
