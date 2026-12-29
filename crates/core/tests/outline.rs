mod common;
mod figures;

use std::{
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

use common::{even, picture};
use figures::{Mask, figures};
use paint_core::{
    catalogue::{ResolvedPaint, built_in},
    colour::{Lab, delta_e},
    mixer::KubelkaMunk,
    outline::{Canvas, Mark, Selection, drawn_lines},
    photo::Picture,
    plan::{PlanRequest, plan},
    reference::{Outline, read_areas},
};
use serde_json::json;

/// A blue square with a yellow one inside, both on grey, and a second blue one.
fn squares() -> (tempfile::TempDir, Selection) {
    let dir = tempfile::tempdir().unwrap();
    let blue = || even(Lab::new(45.0, 0.0, -40.0));
    let parts = [
        ([0.0, 0.0, 1.0, 1.0], even(Lab::new(60.0, 0.0, 0.0))),
        ([0.1, 0.1, 0.6, 0.6], blue()),
        ([0.3, 0.3, 0.4, 0.4], even(Lab::new(75.0, 5.0, 60.0))),
        ([0.7, 0.7, 0.9, 0.9], blue()),
        ([0.75, 0.2, 0.752, 0.202], blue()),
    ];
    let file = picture(dir.path(), "squares.png", (500, 500), &parts);
    let canvas = Canvas::new(&Picture::open(&file).unwrap());
    (dir, Selection::new(Arc::new(canvas), &[]))
}

fn click(x: f64, y: f64, adds: bool) -> Mark {
    Mark {
        points: vec![[x, y]],
        radius: 0.01,
        adds,
    }
}

fn square([left, top, right, bottom]: [f64; 4]) -> Outline {
    common::outline([left, top, right, bottom])
}

fn is_inside(outlines: &[Outline], x: f64, y: f64) -> bool {
    let crossed = |outline: &Outline| {
        let next = outline.iter().cycle().skip(1);
        let crossed = outline.iter().zip(next).filter(|(a, b)| {
            (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0]
        });
        crossed.count() % 2 == 1
    };
    outlines.iter().any(crossed)
}

#[test]
fn a_click_outlines_the_part_and_leaves_a_hole() {
    let (_dir, mut selection) = squares();
    assert!(selection.outlines().is_empty());
    assert!(selection.mark(&click(0.2, 0.2, true)));
    let outlines = selection.outlines();
    assert_eq!(outlines.len(), 1, "{outlines:?}");
    for (x, y, inside) in [
        (0.12, 0.12, true),
        (0.58, 0.58, true),
        (0.35, 0.35, false),
        (0.65, 0.3, false),
        (0.8, 0.8, false),
    ] {
        assert_eq!(is_inside(&outlines, x, y), inside, "{x} {y}");
    }
    // The cut that joins the hole to the edge is not drawn.
    let lines = drawn_lines(&outlines[0]);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines.iter().all(|line| line.first() == line.last()));
}

#[test]
fn several_pieces_belong_to_one_selection() {
    let (_dir, mut selection) = squares();
    selection.mark(&click(0.2, 0.2, true));
    selection.mark(&click(0.8, 0.8, true));
    let outlines = selection.outlines();
    assert_eq!(outlines.len(), 2);
    assert!(is_inside(&outlines, 0.2, 0.2) && is_inside(&outlines, 0.8, 0.8));
}

#[test]
fn every_mark_is_taken_back_alone() {
    let (_dir, mut selection) = squares();
    let mut states = vec![selection.outlines()];
    selection.mark(&click(0.2, 0.2, true));
    states.push(selection.outlines());
    selection.mark(&click(0.5, 0.5, false));
    states.push(selection.outlines());
    selection.draw(&square([0.6, 0.0, 1.0, 0.2]), true);
    assert_ne!(selection.outlines(), states[2]);
    for state in states.iter().rev() {
        assert!(selection.undo());
        assert_eq!(&selection.outlines(), state);
    }
    assert!(!selection.undo());
}

#[test]
fn a_marked_place_stays_as_it_was_marked() {
    let (_dir, mut selection) = squares();
    selection.mark(&click(0.2, 0.2, true));
    selection.mark(&click(0.5, 0.5, false));
    let outlines = selection.outlines();
    assert!(is_inside(&outlines, 0.2, 0.2) && !is_inside(&outlines, 0.5, 0.5));
    selection.mark(&click(0.2, 0.5, true));
    let outlines = selection.outlines();
    assert!(!is_inside(&outlines, 0.5, 0.5));
    // Marked again, it follows the last mark.
    selection.mark(&click(0.5, 0.5, true));
    assert!(is_inside(&selection.outlines(), 0.5, 0.5));
}

#[test]
fn saved_outlines_are_the_start_and_stay_exactly_without_a_mark() {
    let dir = tempfile::tempdir().unwrap();
    let file = picture(
        dir.path(),
        "grey.png",
        (400, 300),
        &[([0.0, 0.0, 1.0, 1.0], even(Lab::new(60.0, 0.0, 0.0)))],
    );
    let canvas = Arc::new(Canvas::new(&Picture::open(&file).unwrap()));
    let saved = vec![vec![vec![0.1, 0.1], vec![0.4, 0.1], vec![0.25, 0.6]]];
    let mut selection = Selection::new(canvas, &saved);
    assert_eq!(selection.outlines(), saved);
    selection.draw(&square([0.6, 0.6, 0.8, 0.8]), true);
    let outlines = selection.outlines();
    assert_eq!(outlines.len(), 2);
    assert!(is_inside(&outlines, 0.25, 0.3) && is_inside(&outlines, 0.7, 0.7));
    selection.draw(&square([0.1, 0.1, 0.4, 0.3]), false);
    let outlines = selection.outlines();
    assert!(!is_inside(&outlines, 0.25, 0.2) && is_inside(&outlines, 0.25, 0.4));
    selection.undo();
    selection.undo();
    assert_eq!(selection.outlines(), saved);
}

#[test]
fn islands_and_holes_that_are_too_small_are_left_out() {
    let (_dir, mut selection) = squares();
    selection.draw(&square([0.1, 0.1, 0.6, 0.6]), true);
    selection.draw(&square([0.2, 0.2, 0.21, 0.21]), false);
    selection.draw(&square([0.9, 0.1, 0.905, 0.105]), true);
    let outlines = selection.outlines();
    // Both were drawn by the user, so they stay.
    assert!(!is_inside(&outlines, 0.205, 0.205) && is_inside(&outlines, 0.9025, 0.1025));
    let start = vec![
        square([0.1, 0.1, 0.6, 0.6]),
        square([0.9, 0.1, 0.905, 0.105]),
    ];
    let (_dir, empty) = squares();
    let mut selection = Selection::new(empty.canvas().clone(), &start);
    selection.mark(&click(0.2, 0.2, true));
    assert_eq!(selection.outlines().len(), 1);
}

#[test]
fn marks_at_the_edge_count_and_those_outside_do_not() {
    let (_dir, mut selection) = squares();
    assert!(!selection.mark(&click(1.5, 0.5, true)));
    assert!(!selection.mark(&click(-0.3, 0.5, true)));
    assert!(!selection.undo());
    let across = Mark {
        points: vec![[-0.2, 0.05], [0.0, 0.05]],
        ..click(0.0, 0.0, true)
    };
    assert!(selection.mark(&across));
    let outlines = selection.outlines();
    assert!(is_inside(&outlines, 0.005, 0.05));
    let corners = outlines.iter().flatten().flatten();
    assert!(corners.into_iter().all(|v| (0.0..=1.0).contains(v)));
}

#[test]
fn what_is_outlined_can_be_measured() {
    let (dir, mut selection) = squares();
    selection.mark(&click(0.2, 0.2, true));
    let picture = Picture::open(&dir.path().join("squares.png")).unwrap();
    let outlines = selection.outlines();
    let read = read_areas(&picture, &[("blue", &outlines)]).remove(0);
    let read = read.unwrap();
    assert!(delta_e(read.base.colour, Lab::new(45.0, 0.0, -40.0)) < 1.0);
    assert!(!read.several_colours);
}

#[test]
fn a_few_strokes_outline_the_parts_of_a_figure() {
    let dir = tempfile::tempdir().unwrap();
    let mut overlaps = [Vec::new(), Vec::new(), Vec::new()];
    for figure in figures(dir.path()) {
        let canvas = Arc::new(Canvas::new(&figure.picture));
        for (_, part) in figure.parts() {
            let mut selection = Selection::new(canvas.clone(), &[]);
            let mut drawn = Mask::inside(&[]);
            for stroke in 0..5 {
                if let Some(mark) = part.correction(&drawn) {
                    selection.mark(&mark);
                    drawn = Mask::inside(&selection.outlines());
                }
                if stroke % 2 == 0 {
                    overlaps[stroke / 2].push(part.overlap(&drawn));
                }
            }
        }
    }
    let mean = |all: &Vec<f64>| all.iter().sum::<f64>() / all.len() as f64;
    let means = overlaps.each_ref().map(mean);
    println!("overlap after 1, 3 and 5 strokes: {means:.2?}");
    assert!(
        means[0] > 0.4 && means[1] > 0.75 && means[2] > 0.83,
        "{means:.2?}"
    );
}

fn game_colours() -> Vec<ResolvedPaint> {
    let codes: Vec<_> = built_in()
        .iter()
        .filter(|p| p.product_type.is_mixable() && p.chart_colour.is_some() && !p.discontinued)
        .filter(|p| p.code.starts_with("72.0"))
        .map(|p| p.code.as_str())
        .collect();
    // Every second one of the range is about what somebody owns.
    let codes: Vec<_> = codes.into_iter().step_by(2).take(38).collect();
    common::paints_with(&codes)
}

/// Recipes for a part of a picture, from dark to light.
fn recipes(paints: &[ResolvedPaint], picture: &Path, outlines: &[Outline]) -> [Option<Lab>; 3] {
    let request = json!({ "picture": picture,
        "areas": [{ "name": "part", "outlines": outlines, "steps": ["shadow", "base", "highlight"] }] });
    let request: PlanRequest = serde_json::from_value(request).unwrap();
    let plan = plan(&KubelkaMunk, paints, &request).unwrap();
    let mut colours = [None; 3];
    for step in &plan.areas[0].steps {
        let recipe = step.result.recommended.as_ref();
        colours[step.step as usize] = recipe.map(|r| r.predicted);
    }
    colours
}

/// SC-003 and SC-004.
#[test]
#[ignore = "needs a release build"]
fn five_strokes_give_recipes_like_those_of_the_exact_outline() {
    let dir = tempfile::tempdir().unwrap();
    let paints = game_colours();
    let (mut steps, mut near, mut missing) = (0, 0, 0);
    let mut slowest = Duration::ZERO;
    for figure in figures(dir.path()) {
        let canvas = Arc::new(Canvas::new(&figure.picture));
        for (name, part) in figure.parts() {
            let mut selection = Selection::new(canvas.clone(), &[]);
            let mut drawn = Mask::inside(&[]);
            for _ in 0..5 {
                let Some(mark) = part.correction(&drawn) else {
                    break;
                };
                let start = Instant::now();
                selection.mark(&mark);
                let outlines = selection.outlines();
                slowest = slowest.max(start.elapsed());
                drawn = Mask::inside(&outlines);
            }
            let file = dir.path().join(&figure.picture.file);
            let exact = recipes(&paints, &file, &part.outlines());
            let own = recipes(&paints, &file, &selection.outlines());
            for (exact, own) in exact.iter().zip(own) {
                let Some(exact) = exact else { continue };
                steps += 1;
                match own {
                    None => {
                        missing += 1;
                        println!("{} {name}: missing", figure.name);
                    }
                    Some(own) if delta_e(*exact, own) <= 5.0 => near += 1,
                    Some(own) => {
                        println!("{} {name}: {:.1}", figure.name, delta_e(*exact, own));
                    }
                }
            }
        }
    }
    println!("{near} of {steps} near, {missing} missing, slowest stroke {slowest:?}");
    assert_eq!(missing, 0);
    assert!(near * 100 >= steps * 85);
    assert!(slowest <= Duration::from_millis(100));
}
