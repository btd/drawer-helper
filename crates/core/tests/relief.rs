#[path = "common/shapes.rs"]
mod shapes;

use image::{Rgb, RgbImage};
use paint_core::relief::{Place, Relief};
use shapes::{Seen, everything, seen, slanted};

fn relief(seen: &Seen) -> Relief {
    Relief::of_shape(&seen.shape, seen.zoom)
}

/// The share of the seen pixels for which this holds.
fn share(seen: &Seen, relief: &Relief, holds: impl Fn(Place) -> bool) -> f64 {
    let width = seen.shape.width;
    let there = seen.shape.depths.iter().enumerate();
    let there: Vec<_> = there.filter(|(_, d)| d.is_some()).collect();
    let good = there.iter().filter(|(at, _)| {
        let place = relief.at((at % width) as u32, (at / width) as u32);
        holds(place.unwrap())
    });
    good.count() as f64 / there.len() as f64
}

fn places(seen: &Seen, relief: &Relief, holds: impl Fn(Place) -> bool) -> Vec<usize> {
    let width = seen.shape.width;
    let there = (0..seen.shape.depths.len()).filter(|at| seen.shape.depths[*at].is_some());
    there
        .filter(|at| holds(relief.at((at % width) as u32, (at / width) as u32).unwrap()))
        .collect()
}

#[test]
fn edges_of_a_box_are_found_at_every_zoom() {
    for zoom in [1.0, 2.0, 3.0] {
        let cube = slanted(shapes::cube(), zoom);
        let real = cube.edges_of_a_box();
        let found = places(&cube, &relief(&cube), |p| p.edge > 0.5);
        assert!(real.len() > 500, "{}", real.len());
        let hit = |at: &&usize| cube.distance(**at, &found) <= 2.0;
        let hits = real.iter().step_by(7).filter(hit).count();
        let sampled = real.len().div_ceil(7);
        assert!(hits * 100 >= sampled * 85, "{zoom}: {hits} of {sampled}");
        let near = |at: &&usize| cube.distance(**at, &real) <= 3.0 * zoom as f32;
        let right = found.iter().step_by(7).filter(near).count();
        let sampled = found.len().div_ceil(7);
        assert!(right * 100 >= sampled * 99, "{zoom}: {right} of {sampled}");
    }
}

#[test]
fn round_shapes_have_no_edges() {
    for zoom in [1.0, 2.0, 3.0] {
        for shape in [shapes::ball(), shapes::cylinder()] {
            let round = slanted(shape, zoom);
            let edges = share(&round, &relief(&round), |p| p.edge > 0.2);
            // The cylinder has open ends, which show as a sharp rim.
            assert!(edges < 0.02, "{zoom}: {edges}");
        }
    }
}

#[test]
fn hollows_lie_between_the_panels_and_not_on_them() {
    let plate = seen(shapes::panels(), [0.0, 0.0], 1.0);
    let grooves = plate.grooves();
    let hollow = places(&plate, &relief(&plate), |p| p.hollow > 0.5);
    assert!(hollow.len() > 10_000, "{}", hollow.len());
    let mut in_grooves = vec![false; plate.shape.depths.len()];
    grooves.iter().for_each(|at| in_grooves[*at] = true);
    let wrong = hollow.iter().filter(|at| !in_grooves[**at]).count();
    assert_eq!(wrong, 0);
}

#[test]
fn folds_are_raised_in_front_and_hollow_behind() {
    let cloth = seen(shapes::folds(), [0.0, 0.0], 1.0);
    let relief = relief(&cloth);
    let mean = |deep: bool, value: fn(Place) -> f32| {
        let width = cloth.shape.width;
        let most = cloth
            .shape
            .depths
            .iter()
            .flatten()
            .fold(0.0, |a: f32, b| a.max(*b));
        let depths = cloth.shape.depths.iter().enumerate();
        let of = |(at, depth): (usize, &Option<f32>)| {
            let far = (*depth)? / most;
            let fits = if deep { far > 0.9 } else { far < 0.1 };
            fits.then(|| value(relief.at((at % width) as u32, (at / width) as u32).unwrap()))
        };
        let values: Vec<f32> = depths.filter_map(of).collect();
        values.iter().sum::<f32>() / values.len() as f32
    };
    assert!(mean(false, |p| p.raised) > mean(true, |p| p.raised) + 0.2);
    assert!(mean(true, |p| p.hollow) > mean(false, |p| p.hollow) + 0.1);
}

#[test]
fn light_comes_from_the_upper_left() {
    let ball = seen(shapes::ball(), [0.0, 0.0], 1.0);
    let relief = relief(&ball);
    let (w, h) = (ball.shape.width as u32, ball.shape.height as u32);
    let light = |x: f64, y: f64| {
        let at = relief.at((f64::from(w) * x) as u32, (f64::from(h) * y) as u32);
        at.unwrap().light
    };
    assert!(light(0.4, 0.2) > light(0.5, 0.5) && light(0.5, 0.5) > light(0.6, 0.8));
}

/// A grey area on white, with a light line in it.
fn drawn() -> RgbImage {
    RgbImage::from_fn(800, 600, |x, y| {
        let inside = (200..600).contains(&x) && (150..450).contains(&y);
        let line = (398..402).contains(&x);
        Rgb([match (inside, line) {
            (false, _) => 255,
            (true, false) => 90,
            (true, true) => 170,
        }; 3])
    })
}

fn middle() -> Vec<Vec<Vec<f64>>> {
    let corners = [[0.25, 0.25], [0.75, 0.25], [0.75, 0.75], [0.25, 0.75]];
    vec![corners.map(|c| c.to_vec()).to_vec()]
}

#[test]
fn light_and_dark_show_edges_but_not_the_border_of_the_area() {
    let relief = Relief::of_light(&drawn(), &middle()).unwrap();
    assert!(relief.at(400, 300).unwrap().edge > 0.8);
    for (x, y) in [(201, 300), (598, 300), (300, 151), (300, 448), (300, 300)] {
        let place = relief.at(x, y).unwrap();
        assert!(
            place.edge < 0.05 && place.hollow < 0.3,
            "{x}, {y}: {place:?}"
        );
    }
    assert!(relief.at(10, 10).is_none(), "only the area");
    assert!(Relief::of_light(&drawn(), &[]).is_none());
}

#[test]
fn an_even_area_has_no_relief() {
    let even = RgbImage::from_pixel(300, 300, Rgb([120; 3]));
    let relief = Relief::of_light(&even, &everything()).unwrap();
    for (x, y) in [(0, 0), (150, 150), (299, 299)] {
        let place = relief.at(x, y).unwrap();
        assert!(place.edge < 0.01 && place.hollow < 0.01, "{place:?}");
    }
}

#[test]
fn only_a_whole_shape_file_gives_a_relief() {
    let ball = slanted(shapes::ball(), 1.0);
    assert!(Relief::read(Some(&ball.drawn.shape), 1.0).is_some());
    assert!(Relief::read(None, 1.0).is_none());
    assert!(Relief::read(Some(&ball.drawn.shape[..500]), 1.0).is_none());
}

#[test]
fn a_relief_follows_the_size_of_the_picture() {
    let cube = slanted(shapes::cube(), 1.0);
    let whole = relief(&cube);
    let (w, h) = (cube.shape.width as u32, cube.shape.height as u32);
    let edges = cube.edges_of_a_box();
    let at = edges[edges.len() / 2] as u32;
    let (x, y) = (at % w, at / w);
    for by in [0.5, 1.5] {
        let scaled = |v: u32| (f64::from(v) * by) as u32;
        let other = whole.sized(scaled(w), scaled(h));
        let near = (-2_i32..=2).flat_map(|r| (-2_i32..=2).map(move |d| (r, d)));
        let most = near.filter_map(|(r, d)| {
            let (x, y) = (
                scaled(x).checked_add_signed(r)?,
                scaled(y).checked_add_signed(d)?,
            );
            Some(other.at(x, y)?.edge)
        });
        assert!(most.fold(0.0, f32::max) > 0.4, "{by}");
    }
}

#[test]
fn a_flat_plate_is_not_raised_at_the_border_of_the_picture() {
    let plate = slanted(shapes::plate(), 3.0);
    let relief = Relief::of_shape(&plate.shape, plate.zoom);
    let (width, height) = (plate.shape.width as u32, plate.shape.height as u32);
    for (x, y) in [(0, height / 2), (width - 1, height / 2), (width / 2, 0)] {
        let place = relief.at(x, y).unwrap();
        assert!(place.raised < 0.12, "{x} {y}: {place:?}");
    }
}
