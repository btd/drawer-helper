#[path = "common/shapes.rs"]
mod shapes;

use image::{Rgb, RgbImage};
use paint_core::{ground::Ground, reference::Outline, relief::Relief};
use shapes::{Seen, everything, seen};

/// A rectangle as fractions of the picture.
fn part([left, top, right, bottom]: [f64; 4]) -> Vec<Outline> {
    let corners = [[left, top], [right, top], [right, bottom], [left, bottom]];
    vec![corners.map(|c| c.to_vec()).to_vec()]
}

fn ground(seen: &Seen, areas: &[&[Outline]], above: f64) -> Ground {
    let size = [seen.shape.width, seen.shape.height].map(|v| v as u32);
    let picture = RgbImage::new(size[0], size[1]);
    let relief = Relief::of_shape(&seen.shape, seen.zoom);
    Ground::new(&picture, areas, Some(&relief), above)
}

fn total(runs: &[u8]) -> u64 {
    runs.iter().map(|v| u64::from(*v)).sum()
}

#[test]
fn it_runs_down_from_hollows_and_fades() {
    let plate = seen(shapes::panels(), [0.0, 0.0], 1.0);
    let whole = everything();
    let runs = ground(&plate, &[&whole], 0.0).runs_down(&[true]);
    let width = plate.shape.width;
    let mut starts = vec![false; runs.len()];
    plate.grooves().iter().for_each(|at| starts[*at] = true);
    assert!(total(&runs) > 0);
    // What lies below a groove in the same column.
    for at in 0..runs.len() {
        starts[at] |= runs[at] == 255 || (at >= width && starts[at - width]);
        assert!(starts[at] || runs[at] == 0, "{at} comes from nowhere");
    }
    let fades = (width..runs.len()).filter(|at| runs[*at] > 0 && runs[*at] < runs[at - width]);
    assert!(fades.count() > 1000);
}

#[test]
fn it_runs_less_far_seen_from_above() {
    let plate = seen(shapes::panels(), [0.0, 0.0], 1.0);
    let whole = everything();
    let [front, steep, top] =
        [0.0, 60.0, 90.0].map(|above| total(&ground(&plate, &[&whole], above).runs_down(&[true])));
    assert!(front > steep && steep > top, "{front} {steep} {top}");
}

#[test]
fn it_stops_where_an_area_does_not_suit() {
    let plate = seen(shapes::panels(), [0.0, 0.0], 1.0);
    let (upper, lower) = (part([0.0, 0.0, 1.0, 0.45]), part([0.0, 0.45, 1.0, 1.0]));
    let ground = ground(&plate, &[&upper, &lower], 0.0);
    let both = ground.runs_down(&[true, true]);
    let only_upper = ground.runs_down(&[true, false]);
    let border = (plate.shape.height as f64 * 0.45) as usize * plate.shape.width;
    let below = border + 2 * plate.shape.width;
    assert!(total(&only_upper[below..]) == 0 && total(&both[below..]) > 0);
    assert_eq!(only_upper[..border], both[..border]);
}

#[test]
fn it_does_not_run_over_a_step_in_depth() {
    // One plate far in front of another.
    let mut shape = shapes::panels();
    let front = shapes::plate();
    shape.extend(
        front
            .iter()
            .map(|t| t.map(|[x, y, z]| [x * 0.6, y - 30.0, z * 0.4])),
    );
    let both = seen(shape, [0.0, 0.0], 1.0);
    let whole = everything();
    let runs = ground(&both, &[&whole], 0.0).runs_down(&[true]);
    let width = both.shape.width;
    let depths = &both.shape.depths;
    let middle = width / 2;
    let jump = (1..both.shape.height)
        .map(|y| y * width + middle)
        .find(|at| match (depths[at - width], depths[*at]) {
            (Some(above), Some(own)) => (above - own).abs() > 20.0,
            _ => false,
        });
    let jump = jump.unwrap();
    // The smooth plate in front has no hollow of its own.
    let own: u64 = (4..20).map(|n| u64::from(runs[jump + n * width])).sum();
    assert_eq!(own, 0);
}

#[test]
fn a_small_copy_runs_at_the_same_places() {
    let plate = seen(shapes::panels(), [0.0, 0.0], 1.0);
    let whole = everything();
    let relief = Relief::of_shape(&plate.shape, plate.zoom);
    let large = ground(&plate, &[&whole], 0.0).runs_down(&[true]);
    let [width, height] = [plate.shape.width, plate.shape.height].map(|v| v as u32 / 2);
    let small = Ground::new(&RgbImage::new(width, height), &[&whole], Some(&relief), 0.0);
    let small = small.runs_down(&[true]);
    let (small, large) = (
        total(&small) as f64 / small.len() as f64,
        total(&large) as f64 / large.len() as f64,
    );
    assert!((small / large - 1.0).abs() < 0.1, "{small} {large}");
}

#[test]
fn without_a_shape_it_runs_down_the_picture_and_stops_at_borders() {
    // Two parts, each with a dark line across it.
    let picture = RgbImage::from_fn(400, 400, |_, y| {
        let is_line = (60..66).contains(&y) || (190..196).contains(&y);
        Rgb([if is_line { 30 } else { 190 }; 3])
    });
    let (upper, lower) = (part([0.1, 0.1, 0.9, 0.5]), part([0.1, 0.5, 0.9, 0.9]));
    let ground = Ground::new(&picture, &[&upper, &lower], None, 0.0);
    let runs = ground.runs_down(&[true, true]);
    let at = |y: usize| runs[y * 400 + 200];
    assert!(at(75) > 0, "below the upper line");
    assert!(at(198) > 0, "below the lower line");
    assert_eq!(at(206), 0, "the other area");
}
