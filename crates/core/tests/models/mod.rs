//! Small models for tests, made from boxes and turned shapes.
#![allow(dead_code)]

use std::{fs, path::Path};

use paint_core::stl::{Point, Triangle};
use tempfile::TempDir;

pub type Shape = Vec<Triangle>;

/// The folder of the owner's model, for tests that are ignored by default.
pub fn owners_model() -> std::path::PathBuf {
    let folder = std::env::var_os("PAINT_HELPER_MODEL");
    folder.expect("PAINT_HELPER_MODEL names a folder").into()
}

pub fn cuboid(low: Point, high: Point) -> Shape {
    let mut shape = Shape::new();
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        for (end, outward) in [(low, false), (high, true)] {
            let corner = |a: Point, b: Point| {
                let mut corner = end;
                corner[u] = a[u];
                corner[v] = b[v];
                corner
            };
            let [a, b, c, d] = [
                corner(low, low),
                corner(high, low),
                corner(high, high),
                corner(low, high),
            ];
            if outward {
                shape.extend([[a, b, c], [a, c, d]]);
            } else {
                shape.extend([[a, c, b], [a, d, c]]);
            }
        }
    }
    shape
}

/// Turns a line of `[radius, height]` around the z axis.
fn turned(line: &[[f32; 2]], steps: usize) -> Shape {
    let at = |[radius, height]: [f32; 2], step: usize| {
        let angle = (step % steps) as f32 / steps as f32 * std::f32::consts::TAU;
        [radius * angle.cos(), radius * angle.sin(), height]
    };
    let mut shape = Shape::new();
    for pair in line.windows(2) {
        for step in 0..steps {
            let (a, b) = (at(pair[0], step), at(pair[0], step + 1));
            let (c, d) = (at(pair[1], step), at(pair[1], step + 1));
            shape.extend([[a, b, d], [a, d, c]]);
        }
    }
    let has_area = |[a, b, c]: &Triangle| a != b && b != c && a != c;
    shape.retain(has_area);
    shape
}

fn changed(shape: &Shape, change: impl Fn(Point) -> Point) -> Shape {
    shape.iter().map(|t| t.map(&change)).collect()
}

/// Lets z point to another direction, without mirroring.
pub fn standing(shape: &Shape, up: &str) -> Shape {
    changed(shape, |[x, y, z]| match up {
        "z" => [x, y, z],
        "-z" => [x, -y, -z],
        "y" => [x, z, -y],
        "-y" => [x, -z, y],
        "x" => [z, y, -x],
        "-x" => [-z, y, x],
        _ => panic!("no direction {up}"),
    })
}

/// A cube on a plate, z up. A thin tile of its own lies on each side of the cube but the lowest.
pub fn cube_on_plate() -> Vec<(&'static str, Shape)> {
    vec![
        ("plate", cuboid([-20.0, -20.0, 0.0], [20.0, 20.0, 2.0])),
        ("cube", cuboid([-10.0, -10.0, 2.0], [10.0, 10.0, 22.0])),
        ("front", cuboid([-6.0, -10.05, 6.0], [6.0, -10.0, 18.0])),
        ("back", cuboid([-6.0, 10.0, 6.0], [6.0, 10.05, 18.0])),
        ("left", cuboid([10.0, -6.0, 6.0], [10.05, 6.0, 18.0])),
        ("right", cuboid([-10.05, -6.0, 6.0], [-10.0, 6.0, 18.0])),
        ("top", cuboid([-6.0, -6.0, 22.0], [6.0, 6.0, 22.05])),
        ("bottom", cuboid([-6.0, -6.0, -0.01], [6.0, 6.0, 0.0])),
    ]
}

/// A ball with a groove around it, above its middle.
pub fn grooved_ball() -> Shape {
    let line: Vec<[f32; 2]> = (0..=180)
        .map(|step| {
            let angle = (step as f32 - 90.0).to_radians();
            let from_groove = (step as f32 - 110.0).abs();
            let radius = 20.0 - (1.5 - from_groove * 0.5).max(0.0);
            [radius * angle.cos().max(0.0), radius * angle.sin()]
        })
        .collect();
    turned(&line, 240)
}

/// A box on a plate, with a raised button and a belt of three pieces in two files.
pub fn box_with_belt() -> Vec<(&'static str, Shape)> {
    let mut body = cuboid([-15.0, -8.0, 0.0], [15.0, 8.0, 40.0]);
    body.extend(cuboid([-20.0, -20.0, -2.0], [20.0, 20.0, 0.0]));
    // The button points to the front.
    let button = turned(&[[0.0, 7.0], [3.0, 7.0], [3.0, 9.5], [0.0, 9.5]], 48);
    body.extend(changed(&button, |[x, y, z]| [x, -z, y + 30.0]));
    let piece = |from: f32, to: f32| cuboid([from, -9.5, 14.0], [to, -7.0, 20.0]);
    let mut belt = piece(-15.0, -5.4);
    belt.extend(piece(-5.0, 5.0));
    vec![
        ("body", body),
        ("belt-1", belt),
        ("belt-2", piece(5.4, 15.0)),
    ]
}

/// A box without its front.
pub fn open_box() -> Shape {
    let mut shape = cuboid([-10.0, -10.0, 0.0], [10.0, 10.0, 20.0]);
    shape.retain(|t| t.iter().any(|corner| corner[1] > -10.0));
    shape
}

/// A box with all surfaces the wrong way round.
pub fn inside_out() -> Shape {
    let shape = cuboid([-10.0, -10.0, 0.0], [10.0, 10.0, 20.0]);
    shape.into_iter().map(|[a, b, c]| [a, c, b]).collect()
}

/// Three tilted parts on supports, each in the middle of the plate of a printer.
pub fn for_printing() -> Vec<(&'static str, Shape)> {
    let part = |angle: f32| {
        let (sin, cos) = angle.sin_cos();
        let shape = cuboid([-10.0, -5.0, 10.0], [10.0, 5.0, 40.0]);
        let mut shape = changed(&shape, |[x, y, z]| {
            [
                x * cos - (z - 25.0) * sin,
                y,
                x * sin + (z - 25.0) * cos + 25.0,
            ]
        });
        for x in [-8.0, 0.0, 8.0] {
            shape.extend(cuboid([x - 0.5, -0.5, 0.0], [x + 0.5, 0.5, 12.0]));
        }
        shape
    };
    vec![("arm", part(0.2)), ("body", part(0.3)), ("head", part(0.4))]
}

pub fn binary(shape: &Shape) -> Vec<u8> {
    let mut bytes = vec![b' '; 80];
    bytes.extend((shape.len() as u32).to_le_bytes());
    for triangle in shape {
        bytes.extend([0; 12]);
        let values = triangle.iter().flatten();
        bytes.extend(values.flat_map(|v| v.to_le_bytes()));
        bytes.extend([0; 2]);
    }
    bytes
}

pub fn text(shape: &Shape) -> Vec<u8> {
    let mut text = String::from("solid test\n");
    for triangle in shape {
        text += "facet normal 0 0 0\n outer loop\n";
        for [x, y, z] in triangle {
            text += &format!("  vertex {x:e} {y} {z}\n");
        }
        text += " endloop\nendfacet\n";
    }
    (text + "endsolid test\n").into_bytes()
}

/// Writes each shape to a file with its name.
pub fn write(folder: &Path, shapes: &[(&str, Shape)]) {
    for (name, shape) in shapes {
        fs::write(folder.join(format!("{name}.stl")), binary(shape)).unwrap();
    }
}

pub fn folder_with(shapes: &[(&str, Shape)]) -> TempDir {
    let folder = TempDir::new().unwrap();
    write(folder.path(), shapes);
    folder
}
