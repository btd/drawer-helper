//! The brush in pictures of models: it follows grooves and edges.

mod details;
mod models;

use std::{fs, path::Path, sync::Arc, time::Instant};

use details::{PARTS, points};
use models::{box_with_belt, cuboid, folder_with, grooved_ball, owners_model};
use paint_core::{
    model::{ModelInput, Shape},
    outline::{Canvas, Mark, Selection},
    reference::Outline,
    stl::Direction,
};

/// Radius that places of an agent have too.
const BRUSH: f64 = 0.006;

/// What is seen of a model from the front, and where its places are.
struct Seen {
    canvas: Arc<Canvas>,
    /// `[left, top, right, bottom]` of the model in the picture, and its size across and up.
    frame: [f64; 4],
    low: [f64; 2],
    high: [f64; 2],
}

impl Seen {
    fn new(folder: &Path, input: ModelInput, low: [f64; 2], high: [f64; 2]) -> Self {
        let input = ModelInput {
            folder: Some(folder.into()),
            up: Direction::named("z"),
            ..input
        };
        let model = input.open().unwrap();
        let bytes = model.picture(&input.view(&model).unwrap()).shape;
        let shape = Shape::read(&bytes).unwrap();
        let filled = shape.depths.iter().enumerate().filter(|(_, d)| d.is_some());
        let mut frame = [f64::MAX, f64::MAX, 0.0, 0.0];
        for (at, _) in filled {
            let x = (at % shape.width) as f64;
            let y = (at / shape.width) as f64;
            frame[0] = frame[0].min(x / shape.width as f64);
            frame[1] = frame[1].min(y / shape.height as f64);
            frame[2] = frame[2].max((x + 1.0) / shape.width as f64);
            frame[3] = frame[3].max((y + 1.0) / shape.height as f64);
        }
        Self {
            canvas: Arc::new(Canvas::of_shape(&shape)),
            frame,
            low,
            high,
        }
    }

    /// The place in the picture of `[right, up]` in the model.
    fn at(&self, [x, z]: [f64; 2]) -> [f64; 2] {
        let [left, top, right, bottom] = self.frame;
        [
            left + (x - self.low[0]) / (self.high[0] - self.low[0]) * (right - left),
            bottom - (z - self.low[1]) / (self.high[1] - self.low[1]) * (bottom - top),
        ]
    }

    fn selection(&self) -> Selection {
        Selection::new(self.canvas.clone(), &[])
    }

    fn stroke(&self, places: &[[f64; 2]], adds: bool) -> Mark {
        Mark {
            points: places.iter().map(|p| self.at(*p)).collect(),
            radius: BRUSH,
            adds,
        }
    }

    fn assert(&self, selection: &Selection, inside: &[[f64; 2]], outside: &[[f64; 2]]) {
        let outlines = selection.outlines();
        for (places, expected) in [(inside, true), (outside, false)] {
            for place in places {
                assert_eq!(
                    is_inside(&outlines, self.at(*place)),
                    expected,
                    "{place:?} in {outlines:?}"
                );
            }
        }
    }
}

fn is_inside(outlines: &[Outline], [x, y]: [f64; 2]) -> bool {
    let crossed = |outline: &Outline| {
        let next = outline.iter().cycle().skip(1);
        let crossed = outline.iter().zip(next).filter(|(a, b)| {
            (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0]
        });
        crossed.count() % 2 == 1
    };
    outlines.iter().any(crossed)
}

fn belted() -> Seen {
    let folder = folder_with(&box_with_belt());
    Seen::new(
        folder.path(),
        ModelInput::default(),
        [-20.0, -2.0],
        [20.0, 40.0],
    )
}

const BELT: [[f64; 2]; 6] = [
    [-14.5, 14.5],
    [-6.0, 19.5],
    [-4.5, 14.5],
    [4.5, 19.5],
    [6.0, 14.5],
    [14.5, 19.5],
];
const ABOVE_BELT: [[f64; 2]; 3] = [[-14.5, 21.0], [0.0, 25.0], [14.5, 39.0]];
const BELOW_BELT: [[f64; 2]; 2] = [[-14.0, 13.0], [14.0, 2.0]];

#[test]
fn a_click_on_a_button_gives_the_button() {
    let seen = belted();
    let mut selection = seen.selection();
    assert!(selection.mark(&seen.stroke(&[[0.5, 30.5]], true)));
    seen.assert(
        &selection,
        &[[0.0, 30.0], [2.7, 30.0], [-2.7, 30.0], [0.0, 32.7]],
        &[[3.4, 30.0], [0.0, 33.4], [0.0, 25.0], [0.0, 17.0]],
    );
}

#[test]
fn a_stroke_across_its_pieces_gives_the_belt() {
    let seen = belted();
    let mut selection = seen.selection();
    selection.mark(&seen.stroke(&[[-10.0, 17.0], [10.0, 17.0]], true));
    seen.assert(&selection, &BELT, &ABOVE_BELT);
    seen.assert(&selection, &[], &BELOW_BELT);
}

#[test]
fn a_nearer_thing_ends_the_outline() {
    let seen = belted();
    let mut selection = seen.selection();
    selection.mark(&seen.stroke(&[[-10.0, 35.0]], true));
    seen.assert(&selection, &ABOVE_BELT, &BELT);
    seen.assert(&selection, &[[14.0, 30.0]], &[[0.0, 30.0], [2.5, 30.0]]);
}

#[test]
fn a_file_that_ends_without_a_groove_does_not_end_the_outline() {
    let halves = vec![
        ("one", cuboid([-15.0, -8.0, 0.0], [0.0, 8.0, 20.0])),
        ("two", cuboid([0.0, -8.0, 0.0], [15.0, 8.0, 20.0])),
    ];
    let folder = folder_with(&halves);
    let seen = Seen::new(
        folder.path(),
        ModelInput::default(),
        [-15.0, 0.0],
        [15.0, 20.0],
    );
    let mut selection = seen.selection();
    selection.mark(&seen.stroke(&[[-10.0, 10.0]], true));
    seen.assert(&selection, &[[-14.0, 1.0], [14.0, 19.0]], &[]);
}

#[test]
fn a_groove_with_a_gap_ends_the_outline() {
    let plate = |low: [f32; 2], high: [f32; 2], front: f32| {
        cuboid([low[0], front, low[1]], [high[0], 5.0, high[1]])
    };
    let mut plates = plate([-15.0, 0.0], [15.0, 9.8], 0.0);
    plates.extend(plate([-15.0, 10.2], [15.0, 20.0], 0.0));
    plates.extend(plate([-15.0, 9.0], [15.0, 11.0], 1.0));
    plates.extend(plate([3.0, 9.0], [3.08, 11.0], 0.0));
    let folder = folder_with(&[("plates", plates)]);
    let seen = Seen::new(
        folder.path(),
        ModelInput::default(),
        [-15.0, 0.0],
        [15.0, 20.0],
    );
    let mut selection = seen.selection();
    selection.mark(&seen.stroke(&[[0.0, 15.0]], true));
    seen.assert(
        &selection,
        &[[-14.0, 11.0], [14.0, 19.0]],
        &[[3.0, 9.0], [0.0, 5.0]],
    );
}

#[test]
fn a_neighbour_that_the_brush_only_grazes_is_not_taken() {
    let seen = belted();
    let mut selection = seen.selection();
    selection.mark(&seen.stroke(&[[-4.0, 14.27], [4.0, 14.27]], true));
    seen.assert(&selection, &BELT[2..4], &BELOW_BELT);
}

#[test]
fn a_neighbour_that_was_taken_is_taken_away_again() {
    let seen = belted();
    let mut selection = seen.selection();
    selection.mark(&seen.stroke(&[[0.0, 17.0], [0.0, 25.0]], true));
    seen.assert(&selection, &BELT[2..4], &[]);
    seen.assert(&selection, &ABOVE_BELT, &[]);
    selection.mark(&seen.stroke(&[[8.0, 30.0]], false));
    seen.assert(&selection, &BELT[2..4], &[[14.5, 39.0], [-14.5, 21.0]]);
}

/// The stroke leaves the belt for the body, but stays far from its middle.
#[test]
fn a_careless_stroke_takes_no_neighbour() {
    let seen = belted();
    let mut selection = seen.selection();
    let stroke = [[-4.0, 17.0], [0.0, 21.0], [4.0, 17.0]];
    selection.mark(&seen.stroke(&stroke, true));
    seen.assert(&selection, &BELT[2..4], &ABOVE_BELT);
    seen.assert(&selection, &[], &[[0.0, 21.0]]);
}

/// The groove runs through light and shadow.
#[test]
fn light_changes_nothing() {
    let folder = folder_with(&[("ball", grooved_ball())]);
    let coloured = ModelInput {
        part_colours: Some(true),
        ..ModelInput::default()
    };
    let ball = |input| Seen::new(folder.path(), input, [-20.0, -20.0], [20.0, 20.0]);
    let seen = ball(ModelInput::default());
    let from = |seen: &Seen, x: f64| {
        let mut selection = seen.selection();
        selection.mark(&seen.stroke(&[[x, 13.0]], true));
        selection
    };
    let light = from(&seen, -8.0);
    let dark = from(&seen, 8.0);
    for cap in [&light, &dark] {
        seen.assert(
            cap,
            &[[-11.0, 13.0], [11.0, 13.0], [0.0, 19.0]],
            &[[0.0, 0.0]],
        );
    }
    let coloured = ball(coloured);
    assert_eq!(from(&coloured, -8.0).outlines(), light.outlines());
}

#[test]
fn a_shape_file_gives_the_same_outline_again() {
    let folder = folder_with(&box_with_belt());
    let input = ModelInput {
        folder: Some(folder.path().into()),
        turn: Some([25.0, 10.0]),
        ..ModelInput::default()
    };
    let model = input.open().unwrap();
    let outlines = || {
        let drawn = model.picture(&input.view(&model).unwrap());
        let file = folder.path().join("shape.png");
        fs::write(&file, drawn.shape).unwrap();
        let shape = Shape::read(&fs::read(&file).unwrap()).unwrap();
        let mut selection = Selection::new(Arc::new(Canvas::of_shape(&shape)), &[]);
        let points = vec![[0.4, 0.5], [0.6, 0.55]];
        selection.mark(&Mark {
            points,
            radius: BRUSH,
            adds: true,
        });
        selection.outlines()
    };
    let first = outlines();
    assert!(!first.is_empty());
    assert_eq!(outlines(), first);
}

#[test]
fn marks_beside_the_model_do_nothing() {
    let seen = belted();
    let mut selection = seen.selection();
    assert!(!selection.mark(&seen.stroke(&[[-18.0, 30.0], [-17.0, 35.0]], true)));
    assert!(selection.outlines().is_empty());
    // Of a stroke that begins beside it, only the part on the model counts.
    assert!(selection.mark(&seen.stroke(&[[-18.0, 17.0], [-10.0, 17.0]], true)));
    seen.assert(&selection, &BELT[..2], &[[-17.0, 17.0]]);
}

#[test]
fn undo_drawing_and_saved_outlines_work_as_in_other_pictures() {
    let seen = belted();
    let mut selection = seen.selection();
    let mut states = vec![selection.outlines()];
    selection.mark(&seen.stroke(&[[0.0, 17.0], [0.0, 25.0]], true));
    states.push(selection.outlines());
    selection.mark(&seen.stroke(&[[8.0, 30.0]], false));
    states.push(selection.outlines());
    let corners = [[-12.0, 30.0], [-8.0, 30.0], [-8.0, 36.0], [-12.0, 36.0]];
    let drawn: Outline = corners.iter().map(|c| seen.at(*c).to_vec()).collect();
    assert!(selection.draw(&drawn, true));
    seen.assert(&selection, &[[-10.0, 33.0]], &[[-6.0, 33.0]]);
    for state in states.iter().rev() {
        assert!(selection.undo());
        assert_eq!(&selection.outlines(), state);
    }

    let mut saved = Selection::new(seen.canvas.clone(), &states[1]);
    assert_eq!(saved.outlines(), states[1]);
    saved.mark(&seen.stroke(&[[8.0, 30.0]], false));
    seen.assert(&saved, &BELT[2..4], &[[14.5, 39.0]]);
}

const GRID: usize = 1400;

/// Which places of a fine grid lie inside.
fn filled(outlines: &[Outline]) -> Vec<bool> {
    let mut filled = vec![false; GRID * GRID];
    for outline in outlines {
        for y in 0..GRID {
            let middle = (y as f64 + 0.5) / GRID as f64;
            let next = outline.iter().cycle().skip(1);
            let crossed = outline.iter().zip(next);
            let mut crossed: Vec<f64> = crossed
                .filter(|(a, b)| (a[1] > middle) != (b[1] > middle))
                .map(|(a, b)| a[0] + (middle - a[1]) / (b[1] - a[1]) * (b[0] - a[0]))
                .collect();
            crossed.sort_by(f64::total_cmp);
            for span in crossed.as_chunks::<2>().0 {
                let [from, to] = span.map(|x| (x * GRID as f64).round() as usize);
                filled[y * GRID + from..y * GRID + to.min(GRID)].fill(true);
            }
        }
    }
    filled
}

fn overlap(a: &[bool], b: &[bool]) -> f64 {
    let shared = a.iter().zip(b).filter(|(a, b)| **a && **b).count();
    let all = a.iter().zip(b).filter(|(a, b)| **a || **b).count();
    shared as f64 / all.max(1) as f64
}

/// SC-010 and SC-011. `PAINT_HELPER_OUT` names a folder for the outlines, to look at them.
#[test]
#[ignore = "needs the owner's model, and a release build for the times"]
fn few_strokes_outline_the_details_of_the_owners_model() {
    let mut reached = [0, 0];
    let mut slowest = 0.0_f64;
    let mut written = String::new();
    for part in &PARTS {
        let input = ModelInput {
            folder: Some(owners_model()),
            files: Some(vec![part.file.into()]),
            up: Direction::named("y"),
            turn: Some([part.around, 0.0]),
            ..ModelInput::default()
        };
        let model = input.open().unwrap();
        let drawn = model.picture(&input.view(&model).unwrap());
        let started = Instant::now();
        let canvas = Arc::new(Canvas::of_shape(&Shape::read(&drawn.shape).unwrap()));
        println!("{}: prepared in {:.0?}", part.file, started.elapsed());
        let traced = |name: &str| {
            let detail = part.details.iter().find(|d| d.name == name).unwrap();
            points(detail.outline).iter().map(|p| p.to_vec()).collect()
        };
        for detail in part.details {
            let mut truth = filled(&[traced(detail.name)]);
            for other in detail.without {
                let other = filled(&[traced(other)]);
                truth.iter_mut().zip(other).for_each(|(own, o)| *own &= !o);
            }
            let mut results = Vec::new();
            for (kind, strokes) in [detail.careful, detail.careless].into_iter().enumerate() {
                let mut selection = Selection::new(canvas.clone(), &[]);
                let strokes: Vec<&str> = strokes.split(" | ").collect();
                assert!(strokes.len() <= 3);
                let mut after = Vec::new();
                for stroke in strokes {
                    let mark = Mark {
                        points: points(&stroke[1..]),
                        radius: BRUSH,
                        adds: stroke.starts_with('+'),
                    };
                    let started = Instant::now();
                    selection.mark(&mark);
                    let outlines = selection.outlines();
                    slowest = slowest.max(started.elapsed().as_secs_f64());
                    after.push(overlap(&filled(&outlines), &truth) * 100.0);
                }
                reached[kind] += usize::from(*after.last().unwrap() >= 85.0);
                results.push(format!("{after:3.0?}"));
                let outlines = serde_json::to_string(&selection.outlines()).unwrap();
                written += &format!("{}|{}|{kind}|{outlines}\n", part.file, detail.name);
            }
            println!(
                "  {:14} {:18} careless {}",
                detail.name, results[0], results[1]
            );
        }
    }
    println!(
        "at least 85 %: {reached:?} of 15; slowest stroke {:.0} ms",
        slowest * 1000.0
    );
    if let Some(out) = std::env::var_os("PAINT_HELPER_OUT") {
        fs::write(Path::new(&out).join("outlines.txt"), written).unwrap();
    }
    assert!(reached.iter().all(|count| *count >= 13), "{reached:?}");
    assert!(slowest < 0.1, "{slowest}");
}
