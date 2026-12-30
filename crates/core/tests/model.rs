mod models;

use std::{fs, path::Path};

use image::RgbImage;
use models::*;
use paint_core::{
    colour::{Colour, delta_e},
    message::ModelProblem,
    model::{Drawn, ModelInput, Shape as Seen, Side, View},
    stl::{DIRECTIONS, Direction, Model},
};

const GROUND: [u8; 3] = [30, 32, 36];

fn open(shapes: &[(&str, Shape)]) -> Model {
    let folder = folder_with(shapes);
    Model::open(folder.path(), None).unwrap()
}

fn view(model: &Model, input: &ModelInput) -> View {
    input.view(model).unwrap()
}

fn from(side: Side) -> ModelInput {
    ModelInput {
        side: Some(side),
        ..ModelInput::default()
    }
}

/// Names of the parts that are seen, by their colours.
fn seen_parts(model: &Model, mut view: View) -> Vec<String> {
    view.part_colours = true;
    let image = model.draw(&view, 400);
    let colours: Vec<_> = model.part_colours().iter().map(|c| c.rgb).collect();
    let share = |pixel: [u8; 3], colour: [u8; 3]| {
        let of = |axis: usize| f64::from(pixel[axis]) / f64::from(colour[axis]);
        (0..3).all(|axis| (of(axis) - of(0)).abs() < 0.03)
    };
    let mut parts = vec![0; model.parts.len()];
    for pixel in image.pixels().filter(|p| p.0 != GROUND) {
        for (part, colour) in parts.iter_mut().zip(&colours) {
            *part += usize::from(share(pixel.0, *colour));
        }
    }
    let seen = model
        .parts
        .iter()
        .zip(parts)
        .filter(|(_, seen)| *seen > 400);
    seen.map(|(part, _)| part.name.clone()).collect()
}

fn marks(model: &Model, view: View) -> Vec<String> {
    let mut parts = seen_parts(model, view);
    parts.retain(|p| p != "cube" && p != "plate");
    parts
}

/// The first and last column and row with something else than the ground.
fn filled(image: &RgbImage) -> [u32; 4] {
    let mut filled = [u32::MAX, u32::MAX, 0, 0];
    for (x, y, pixel) in image.enumerate_pixels() {
        if pixel.0 != GROUND {
            filled = [
                filled[0].min(x),
                filled[1].min(y),
                filled[2].max(x),
                filled[3].max(y),
            ];
        }
    }
    filled
}

/// Without the plate, which hides the lowest side.
fn cube() -> Vec<(&'static str, Shape)> {
    let mut shapes = cube_on_plate();
    shapes.remove(0);
    let bottom = cuboid([-6.0, -6.0, 1.95], [6.0, 6.0, 2.0]);
    shapes.last_mut().unwrap().1 = bottom;
    shapes
}

#[test]
fn each_side_shows_its_face() {
    let model = open(&cube());
    for side in Side::ALL {
        let mut expected: Vec<_> = side.name().split(' ').map(str::to_owned).collect();
        expected.sort();
        assert_eq!(
            marks(&model, view(&model, &from(side))),
            expected,
            "{side:?}"
        );
    }
}

#[test]
fn the_usual_front_follows_the_direction_up() {
    // Which mark is seen from the front, by the direction that points up.
    for (up, front, top) in [
        ("z", "front", "top"),
        ("-z", "front", "bottom"),
        ("y", "top", "back"),
        ("-y", "top", "front"),
        ("x", "top", "left"),
        ("-x", "top", "right"),
    ] {
        let model = open(&cube());
        let mut input = from(Side::Front);
        input.up = Direction::named(up);
        assert_eq!(marks(&model, view(&model, &input)), [front], "{up}");
        input.side = Some(Side::Top);
        assert_eq!(marks(&model, view(&model, &input)), [top], "{up}");
    }
}

#[test]
fn the_front_can_be_turned() {
    let model = open(&cube());
    let mut input = from(Side::Front);
    input.front = Some(90.0);
    let mut turned = view(&model, &input);
    assert_eq!(marks(&model, turned.clone()), ["left"]);
    turned.turn = [90.0, 10.0];
    turned.set_front();
    assert_eq!((turned.front, turned.turn), (180.0, [0.0, 10.0]));
    turned.turn[1] = 0.0;
    assert_eq!(marks(&model, turned), ["back"]);
}

#[test]
fn turning_around_and_above() {
    let model = open(&cube());
    let mut input = ModelInput {
        turn: Some([-60.0, 40.0]),
        ..ModelInput::default()
    };
    let seen = view(&model, &input);
    assert_eq!(marks(&model, seen.clone()), ["front", "right", "top"]);
    assert_eq!(seen.side(), Side::FrontRight);
    input.turn = Some([-60.0, -40.0]);
    assert_eq!(
        marks(&model, view(&model, &input)),
        ["bottom", "front", "right"]
    );
}

#[test]
fn sides_have_names() {
    for (turn, name) in [
        ([0.0, 0.0], "front"),
        ([22.0, 59.9], "front"),
        ([23.0, 0.0], "front left"),
        ([-30.0, -20.0], "front right"),
        ([112.0, 0.0], "left"),
        ([113.0, 0.0], "back left"),
        ([180.0, 0.0], "back"),
        ([-180.0, 0.0], "back"),
        ([-170.0, 0.0], "back"),
        ([-90.0, 0.0], "right"),
        ([50.0, 60.0], "top"),
        ([50.0, -75.0], "bottom"),
    ] {
        assert_eq!(Side::of(turn).name(), name, "{turn:?}");
    }
}

#[test]
fn a_saved_picture_has_no_empty_borders() {
    let model = open(&cube_on_plate());
    for side in [Side::Front, Side::BackLeft, Side::Top] {
        let picture = model.picture(&view(&model, &from(side))).picture;
        let (width, height) = picture.image().dimensions();
        assert_eq!(width.max(height), 2400);
        let [left, top, right, bottom] = filled(picture.image());
        for border in [left, top, width - 1 - right, height - 1 - bottom] {
            assert!((40..60).contains(&border), "{side:?}: {border}");
        }
    }
}

#[test]
fn hidden_parts_do_not_count_for_what_fits() {
    let model = open(&cube_on_plate());
    let whole = model.draw(&view(&model, &from(Side::Front)), 400);
    let mut input = from(Side::Front);
    input.hide = Some(vec!["Plate".into()]);
    let hidden = view(&model, &input);
    assert_eq!(hidden.hidden, ["plate.stl"]);
    let cube = model.draw(&hidden, 400);
    assert!(
        whole.height() < 260 && cube.height() > 390,
        "{:?}",
        cube.dimensions()
    );

    input.hide = None;
    input.only = Some(vec!["top".into(), "cube".into()]);
    input.side = None;
    input.turn = Some([20.0, 40.0]);
    let only = view(&model, &input);
    assert_eq!(only.hidden.len(), 6);
    assert_eq!(seen_parts(&model, only), ["cube", "top"]);
}

#[test]
fn a_flat_view_is_not_too_narrow() {
    let model = open(&[("sheet", cuboid([0.0, 0.0, 0.0], [100.0, 100.0, 0.1]))]);
    let image = model.draw(&view(&model, &from(Side::Front)), 1000);
    assert_eq!(image.width(), 1000);
    assert!((100..150).contains(&image.height()), "{}", image.height());
}

#[test]
fn an_enlarged_view_shows_that_part_of_the_whole() {
    let model = open(&box_with_belt());
    let mut input = from(Side::FrontLeft);
    let whole = model.draw(&view(&model, &input), 1200);
    input.zoom = Some(3.0);
    input.centre = Some([0.4, 0.3]);
    let near = model.draw(&view(&model, &input), 1200);
    assert_eq!(whole.dimensions(), near.dimensions());
    let (width, height) = whole.dimensions();
    let mut same = 0;
    let mut all = 0;
    for (x, y, pixel) in near.enumerate_pixels() {
        let at = |v: u32, size: u32, centre: f64| {
            let share = (f64::from(v) + 0.5) / f64::from(size) - 0.5;
            ((centre + share / 3.0) * f64::from(size)) as u32
        };
        let other = whole.get_pixel(at(x, width, 0.4), at(y, height, 0.3));
        all += 1;
        same += u32::from(pixel == other);
    }
    assert!(f64::from(same) > f64::from(all) * 0.97, "{same} of {all}");
}

#[test]
fn an_enlarged_view_stays_inside_the_whole() {
    let model = open(&box_with_belt());
    let input = |zoom: f64, centre: [f64; 2]| ModelInput {
        zoom: Some(zoom),
        centre: Some(centre),
        ..ModelInput::default()
    };
    assert_eq!(view(&model, &input(4.0, [0.0, 1.0])).centre, [0.125, 0.875]);
    assert_eq!(view(&model, &input(1.0, [0.2, 0.9])).centre, [0.5, 0.5]);
}

fn same(a: &Drawn, b: &Drawn) -> bool {
    a.picture.bytes() == b.picture.bytes() && a.view == b.view && a.shape == b.shape
}

#[test]
fn the_number_of_threads_does_not_matter() {
    let mut shapes = box_with_belt();
    shapes.push(("ball", grooved_ball()));
    // Surfaces in the same place: which one is seen must not change.
    shapes.push(("twin", cuboid([-15.0, -8.0, 0.0], [15.0, 8.0, 40.0])));
    let model = open(&shapes);
    let mut input = from(Side::FrontLeft);
    input.part_colours = Some(true);
    let view = view(&model, &input);
    let one = model.picture_with(&view, 1);
    for threads in [2, 7, 32] {
        assert!(same(&one, &model.picture_with(&view, threads)), "{threads}");
    }
    assert_eq!(one.picture.id.len(), 64);
}

#[test]
fn holes_and_wrong_surfaces_leave_no_gaps() {
    for shape in [open_box(), inside_out()] {
        let model = open(&[("box", shape)]);
        for side in [Side::Front, Side::FrontLeft, Side::Back, Side::Top] {
            let image = model.draw(&view(&model, &from(side)), 300);
            let [left, top, right, bottom] = filled(&image);
            for y in top..=bottom {
                for x in left..=right {
                    let pixel = image.get_pixel(x, y).0;
                    assert_ne!(pixel, GROUND, "{side:?} {x} {y}");
                    // Even a surface away from the light can be told from the ground.
                    assert!(pixel[0] > 45, "{pixel:?}");
                }
            }
        }
    }
}

#[test]
fn light_comes_from_the_upper_left_of_the_viewer() {
    let model = open(&[("ball", grooved_ball())]);
    for side in [Side::Front, Side::Back] {
        let image = model.draw(&view(&model, &from(side)), 400);
        let at = |x: f64, y: f64| {
            let (width, height) = image.dimensions();
            image.get_pixel(
                (f64::from(width) * x) as u32,
                (f64::from(height) * y) as u32,
            )[0]
        };
        assert!(at(0.3, 0.3) > at(0.7, 0.7) + 60, "{side:?}");
        assert!(at(0.3, 0.7) > at(0.7, 0.7) && at(0.7, 0.3) > at(0.7, 0.7));
    }
}

#[test]
fn a_raised_detail_that_faces_the_viewer_is_seen() {
    let model = open(&box_with_belt());
    let image = model.draw(&view(&model, &from(Side::Front)), 1000);
    // From the plate up through the belt to the button.
    let column: Vec<u8> = (0..image.height())
        .map(|y| image.get_pixel(500, y)[0])
        .collect();
    let bright = *column.iter().max().unwrap();
    let edges = column
        .windows(2)
        .filter(|p| p[0] == bright && p[1] < bright - 40)
        .count();
    assert!(edges >= 4, "{edges}");
}

#[test]
fn parts_that_touch_have_clearly_different_colours() {
    let row: Vec<(String, Shape)> = (0..30)
        .map(|n| {
            let at = n as f32 * 5.0;
            (
                format!("part-{n:02}"),
                cuboid([at, 0.0, 0.0], [at + 5.0, 5.0, 5.0]),
            )
        })
        .collect();
    let row: Vec<(&str, Shape)> = row.iter().map(|(n, s)| (n.as_str(), s.clone())).collect();
    let colours: Vec<_> = open(&row).part_colours().iter().map(|c| c.rgb).collect();
    for pair in colours.windows(2) {
        let [a, b] = [pair[0], pair[1]].map(|c| Colour::Rgb(c).lab());
        assert!(delta_e(a, b) > 15.0, "{pair:?}");
    }
    let mut used = colours.clone();
    used.sort();
    used.dedup();
    assert!(used.len() >= 10, "{}", used.len());
}

#[test]
fn the_shape_tells_direction_and_depth() {
    let model = open(&cube_on_plate());
    let drawn = model.picture(&view(&model, &from(Side::Front)));
    let shape = Seen::read(&drawn.shape).unwrap();
    assert_eq!(shape.width.max(shape.height), 1400);
    let of_picture = drawn.picture.image().width() as f64 / drawn.picture.image().height() as f64;
    assert!((shape.width as f64 / shape.height as f64 - of_picture).abs() < 0.01);

    let at = |x: f64, y: f64| {
        (y * shape.height as f64) as usize * shape.width + (x * shape.width as f64) as usize
    };
    // The mark in the middle, the cube beside it, and the plate below, which is nearest.
    let [mark, cube, plate] = [at(0.5, 0.5), at(0.28, 0.5), at(0.5, 0.94)];
    let scale = 1400.0 / (40.0 * 1.04);
    for (place, far) in [(mark, 9.95), (cube, 10.0), (plate, 0.0)] {
        let depth = shape.depths[place].unwrap();
        assert!((depth - far * scale).abs() < 0.2, "{depth} for {far}");
        assert!(shape.normals[place][2] > 0.99);
    }
    assert!(shape.depths[at(0.02, 0.02)].is_none());
    assert_eq!(drawn.view.shape.len(), 64);

    let above = Seen::read(&model.picture(&view(&model, &from(Side::BackLeft))).shape).unwrap();
    let left = above
        .normals
        .iter()
        .zip(&above.depths)
        .find(|(_, d)| d.is_some());
    let [right, up, near] = *left.unwrap().0;
    assert!((right * right + up * up + near * near - 1.0).abs() < 0.02);
}

#[test]
fn a_view_that_is_not_valid_is_refused() {
    let model = open(&cube_on_plate());
    let text = |input: ModelInput| match input.view(&model) {
        Err(ModelProblem::Input(text)) => text,
        other => panic!("{other:?}"),
    };
    let input = ModelInput::default;
    let one = || Some(vec!["cube".to_owned()]);
    assert_eq!(
        text(ModelInput {
            hide: one(),
            only: one(),
            ..input()
        }),
        "give hide or only, not both"
    );
    assert_eq!(
        text(ModelInput {
            side: Some(Side::Left),
            turn: Some([0.0; 2]),
            ..input()
        }),
        "give side or turn, not both"
    );
    for turn in [[181.0, 0.0], [0.0, 91.0], [f64::NAN, 0.0]] {
        assert!(
            text(ModelInput {
                turn: Some(turn),
                ..input()
            })
            .starts_with("turn must be")
        );
    }
    for zoom in [0.5, 21.0, f64::NAN] {
        assert_eq!(
            text(ModelInput {
                zoom: Some(zoom),
                ..input()
            }),
            "zoom must be from 1 to 20"
        );
    }
    let outside = ModelInput {
        centre: Some([1.2, 0.5]),
        ..input()
    };
    assert_eq!(text(outside), "centre must be [x, y] from 0 to 1");
    let front = ModelInput {
        front: Some(f64::INFINITY),
        ..input()
    };
    assert_eq!(text(front), "front must be a number of degrees");

    let all = model.parts.iter().map(|p| p.name.clone()).collect();
    let hidden = ModelInput {
        hide: Some(all),
        ..input()
    }
    .view(&model);
    assert!(matches!(hidden, Err(ModelProblem::AllHidden)));
    let unknown = ModelInput {
        hide: Some(vec!["leg".into()]),
        ..input()
    }
    .view(&model);
    assert!(matches!(unknown, Err(ModelProblem::UnknownPart { .. })));
}

#[test]
fn a_view_is_rounded_and_brought_into_range() {
    let model = open(&cube_on_plate());
    let input = ModelInput {
        front: Some(-90.04),
        turn: Some([-180.0, 12.345]),
        zoom: Some(2.345_67),
        centre: Some([0.333_333, 0.5]),
        ..ModelInput::default()
    };
    let view = view(&model, &input);
    assert_eq!((view.front, view.turn), (270.0, [180.0, 12.3]));
    assert_eq!((view.zoom, view.centre), (2.35, [0.3333, 0.5]));
}

#[test]
fn a_view_can_be_taken_over_from_a_saved_picture() {
    let folder = folder_with(&cube_on_plate());
    let first = ModelInput {
        folder: Some(folder.path().to_owned()),
        hide: Some(vec!["plate".into()]),
        up: Some(DIRECTIONS[1]),
        front: Some(90.0),
        side: Some(Side::Left),
        zoom: Some(2.0),
        ..ModelInput::default()
    };
    let model = first.open().unwrap();
    let known = model.picture(&first.view(&model).unwrap()).view;
    let next = from(Side::Back).with_known(Some(&known));
    assert_eq!(next.folder.as_deref(), Some(folder.path()));
    let view = next.view(&model).unwrap();
    assert_eq!((view.up, view.front), (DIRECTIONS[1], 90.0));
    assert_eq!(view.hidden, ["plate.stl"]);
    // The side and the enlargement belong to one picture.
    assert_eq!((view.turn, view.zoom), ([180.0, 0.0], 1.0));

    let own = ModelInput {
        hide: Some(vec![]),
        front: Some(0.0),
        ..ModelInput::default()
    };
    let view = own.with_known(Some(&known)).view(&model).unwrap();
    assert!(view.hidden.is_empty() && view.front == 0.0);
    let missing = ModelInput::default().with_known(None).open();
    assert!(matches!(missing, Err(ModelProblem::Input(_))));
}

/// Writes pictures of the owner's model to the folder in `PAINT_HELPER_OUT`, to look at them.
#[test]
#[ignore = "needs the owner's model"]
fn draws_the_owners_model() {
    let model = Model::open(&owners_model(), None).unwrap();
    let mut input = from(Side::Front);
    input.hide = Some(vec!["DATA".into()]);
    let colours = ModelInput {
        part_colours: Some(true),
        ..input.clone()
    };
    let near = ModelInput {
        zoom: Some(4.0),
        centre: Some([0.45, 0.2]),
        ..input.clone()
    };
    let out = std::env::var_os("PAINT_HELPER_OUT");
    for (name, input) in [("front", input), ("colours", colours), ("near", near)] {
        let drawn = model.picture(&view(&model, &input));
        assert_eq!(
            drawn
                .picture
                .image()
                .width()
                .max(drawn.picture.image().height()),
            2400
        );
        if let Some(out) = &out {
            fs::write(
                Path::new(out).join(format!("{name}.png")),
                drawn.picture.bytes(),
            )
            .unwrap();
        }
    }
}
