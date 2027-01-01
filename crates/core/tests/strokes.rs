mod common;

use common::outline;
use paint_core::strokes::{Cover, Form, Rect, Stroke, adds_any};
use serde_json::{Value, json};

const SIZE: (u32, u32) = (200, 100);

fn line(points: &[[f64; 2]], radius: f64) -> Stroke {
    Stroke::line(points, radius, false).unwrap()
}

fn erased(points: &[[f64; 2]], radius: f64) -> Stroke {
    Stroke::line(points, radius, true).unwrap()
}

fn cover(strokes: &[Stroke]) -> Cover {
    Cover::of(strokes, SIZE, Rect::whole(SIZE))
}

fn read(value: Value) -> Result<Stroke, String> {
    serde_json::from_value(value).map_err(|e| e.to_string())
}

#[test]
fn a_line_covers_what_is_under_the_brush() {
    let cover = cover(&[line(&[[0.2, 0.5], [0.8, 0.5]], 0.05)]);
    assert_eq!(cover.at(100, 50), 1.0);
    assert_eq!(cover.at(33, 50), 1.0, "round ends");
    assert_eq!(cover.at(28, 50), 0.0);
    assert_eq!(cover.at(100, 61), 0.0);
    let edge = cover.at(100, 58);
    assert!(edge > 0.0 && edge < 1.0, "a soft border: {edge}");
}

#[test]
fn a_brush_thinner_than_a_pixel_still_leaves_a_line() {
    let cover = cover(&[line(&[[0.1, 0.5], [0.9, 0.52]], 0.001)]);
    assert!((30..170).all(|x| (49..54).any(|y| cover.at(x, y) > 0.0)));
}

#[test]
fn later_strokes_win() {
    let all = Stroke::shape(&outline([0.0, 0.0, 1.0, 1.0]), false).unwrap();
    let hole = erased(&[[0.5, 0.5]], 0.1);
    let again = line(&[[0.5, 0.5]], 0.02);
    let at = |strokes: &[Stroke], x| cover(strokes).at(x, 50);
    let strokes = [all.clone(), hole.clone(), again];
    assert_eq!(at(&strokes, 20), 1.0);
    assert_eq!(at(&strokes, 110), 0.0);
    assert_eq!(at(&strokes, 100), 1.0);
    assert_eq!(at(&[hole, all], 110), 1.0);
}

#[test]
fn a_shape_covers_its_inside_and_can_be_taken_away() {
    let add = Stroke::shape(&outline([0.25, 0.2, 0.75, 0.8]), false).unwrap();
    let take = Stroke::shape(&outline([0.5, 0.0, 1.0, 1.0]), true).unwrap();
    let cover = cover(&[add, take]);
    assert_eq!(cover.at(60, 50), 1.0);
    assert_eq!(cover.at(120, 50), 0.0);
    assert_eq!(cover.at(40, 50), 0.0);
}

#[test]
fn a_stroke_changes_nothing_outside_its_rectangle() {
    let strokes = [
        line(&[[0.1, 0.9], [0.4, 0.3], [0.5, 0.35]], 0.03),
        Stroke::shape(&outline([0.6, 0.1, 0.7, 0.33]), false).unwrap(),
    ];
    for stroke in &strokes {
        let bounds = stroke.bounds(SIZE);
        let cover = cover(std::slice::from_ref(stroke));
        for y in 0..SIZE.1 {
            for x in 0..SIZE.0 {
                let is_in = (bounds.left..bounds.right).contains(&x)
                    && (bounds.top..bounds.bottom).contains(&y);
                assert!(is_in || cover.at(x, y) == 0.0, "{x} {y} {bounds:?}");
            }
        }
    }
    // A part of the picture has the same values as the whole.
    let part = strokes[0].bounds(SIZE).with(strokes[1].bounds(SIZE));
    let (whole, part) = (cover(&strokes), Cover::of(&strokes, SIZE, part));
    for y in 0..SIZE.1 {
        for x in 0..SIZE.0 {
            assert_eq!(whole.at(x, y), part.at(x, y));
        }
    }
}

#[test]
fn slanted_and_steep_lines_cover_all_that_is_near() {
    const SIZE: (u32, u32) = (300, 260);
    const RADIUS: f64 = 9.0;
    let ends = [
        ([0.1, 0.1], [0.9, 0.8]),
        ([0.9, 0.2], [0.1, 0.25]),
        ([0.5, 0.05], [0.52, 0.95]),
        ([0.3, 0.9], [0.3, 0.1]),
        ([0.4, 0.4], [0.4, 0.4]),
    ];
    for (a, b) in ends {
        let stroke = line(&[a, b], RADIUS / 300.0);
        let cover = Cover::of(&[stroke], SIZE, Rect::whole(SIZE));
        let on_picture = |p: [f64; 2]| [p[0] * 300.0, p[1] * 260.0];
        let (a, b) = (on_picture(a), on_picture(b));
        for y in 0..SIZE.1 {
            for x in 0..SIZE.0 {
                let centre = [f64::from(x) + 0.5, f64::from(y) + 0.5];
                let away = (0..=1000).map(|n| {
                    let share = f64::from(n) / 1000.0;
                    let on_line = [0, 1].map(|i| a[i] + share * (b[i] - a[i]));
                    (centre[0] - on_line[0]).hypot(centre[1] - on_line[1])
                });
                let away = away.fold(f64::INFINITY, f64::min);
                let inside = ((RADIUS - away) / (RADIUS * 0.2)).clamp(0.0, 1.0);
                let covered = f64::from(cover.at(x, y));
                assert!((covered - inside).abs() < 0.01, "{x}, {y}: {covered}");
            }
        }
    }
}

#[test]
fn points_on_a_straight_line_are_left_out() {
    let straight: Vec<_> = (0..=100).map(|n| [f64::from(n) / 100.0, 0.25]).collect();
    let Form::Line { points, .. } = line(&straight, 0.01).form else {
        panic!("a line")
    };
    assert_eq!(points, [[0.0, 0.25], [1.0, 0.25]]);
    let round: Vec<_> = (0..=200)
        .map(|n| f64::from(n) / 200.0 * std::f64::consts::TAU)
        .map(|turn| [0.5 + 0.3 * turn.cos(), 0.5 + 0.3 * turn.sin()])
        .collect();
    let Form::Line { points, .. } = line(&round, 0.01).form else {
        panic!("a line")
    };
    assert!((20..100).contains(&points.len()), "{}", points.len());
}

#[test]
fn strokes_are_saved_short_and_read_back() {
    let stroke = line(&[[0.123_456, 0.5], [1.2, -0.1]], 0.012_34);
    let saved = serde_json::to_value(&stroke).unwrap();
    assert_eq!(
        saved,
        json!({ "points": [[0.1235, 0.5], [1.0, 0.0]], "radius": 0.0123 })
    );
    assert_eq!(read(saved).unwrap(), stroke);
    let shape = Stroke::shape(&outline([0.1, 0.1, 0.2, 0.2]), true).unwrap();
    let saved = serde_json::to_value(&shape).unwrap();
    assert_eq!(saved["erase"], true);
    assert_eq!(read(saved).unwrap(), shape);
}

#[test]
fn damaged_strokes_say_what_is_wrong() {
    for (stroke, text) in [
        (json!({}), "points and radius, or shape"),
        (json!({ "points": [[0.1, 0.1]] }), "points and radius"),
        (json!({ "points": [], "radius": 0.1 }), "at least 1 point"),
        (
            json!({ "points": [[0.1, 1.1]], "radius": 0.1 }),
            "from 0 to 1",
        ),
        (
            json!({ "points": [[0.1, 0.1]], "radius": 0.3 }),
            "0.001 to 0.2",
        ),
        (
            json!({ "points": [[0.1, 0.1]], "radius": 0.0 }),
            "0.001 to 0.2",
        ),
        (json!({ "shape": [[0.1, 0.1], [0.2, 0.2]] }), "3 corners"),
        (
            json!({ "shape": outline([0.1; 4]), "radius": 0.1 }),
            "or shape",
        ),
        (json!({ "shape": outline([0.1; 4]), "x": 1 }), "x"),
    ] {
        let error = read(stroke.clone()).unwrap_err();
        assert!(error.contains(text), "{stroke}: {error}");
    }
}

#[test]
fn only_a_stroke_that_adds_counts() {
    let erase = erased(&[[0.5, 0.5]], 0.1);
    assert!(!adds_any(&[]));
    assert!(!adds_any(std::slice::from_ref(&erase)));
    assert!(adds_any(&[erase, line(&[[0.5, 0.5]], 0.1)]));
}
