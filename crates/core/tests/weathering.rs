#[path = "common/shapes.rs"]
mod shapes;

use image::{Rgb, RgbImage, imageops};
use paint_core::{
    colour::{Colour, Lab},
    effects::{Effect, HowMuch},
    ground::Ground,
    painting::Coat,
    plan::Tones,
    reference::Outline,
    relief::Relief,
    strokes::{Cover, Rect, Stroke},
    weathering::{Layer, Paintwork, Shows, amounts, each_alone, weather, weathered},
};
use shapes::{Seen, everything, seen, slanted};

fn rgb(hex: [u8; 3]) -> Lab {
    Colour::Rgb(hex).lab()
}

/// In a colour that is far from that of the area.
fn layer(effect: Effect, strokes: Option<Vec<Stroke>>) -> Layer {
    let colours = effect.steps().iter().map(|step| effect.usual_colour(*step));
    let colours: Vec<_> = colours.collect();
    Layer {
        effect,
        how_much: HowMuch::Some,
        colour: colours[0].unwrap_or_else(|| rgb([60, 80, 200])),
        second: colours
            .get(1)
            .map(|c| c.unwrap_or_else(|| rgb([0, 255, 0]))),
        shows: vec![Shows::OnMetal],
        strokes,
    }
}

struct Painted {
    clean: RgbImage,
    ground: Ground,
}

impl Painted {
    fn of(seen: &Seen, areas: &[&[Outline]]) -> Self {
        let size = [seen.shape.width, seen.shape.height].map(|v| v as u32);
        let clean = RgbImage::from_pixel(size[0], size[1], Rgb([190, 192, 195]));
        let relief = Relief::of_shape(&seen.shape, seen.zoom);
        let ground = Ground::new(&clean, areas, Some(&relief), 0.0);
        Self { clean, ground }
    }

    fn with(&self, layers: &[Layer]) -> RgbImage {
        weathered(&self.clean, &self.ground, layers)
    }

    /// Pixels that are not as before.
    fn changed(&self, picture: &RgbImage) -> Vec<usize> {
        let pairs = self.clean.pixels().zip(picture.pixels());
        let differs = |(a, b): (&Rgb<u8>, &Rgb<u8>)| change(*a, *b) > 6;
        let all = pairs.map(differs).enumerate();
        all.filter(|(_, differs)| *differs)
            .map(|(at, _)| at)
            .collect()
    }
}

fn change(a: Rgb<u8>, b: Rgb<u8>) -> u32 {
    let parts = a.0.iter().zip(b.0);
    parts.map(|(a, b)| u32::from(a.abs_diff(b))).sum()
}

fn across() -> Vec<Stroke> {
    vec![
        Stroke::line(&[[0.2, 0.35], [0.6, 0.55]], 0.1, false).unwrap(),
        Stroke::line(&[[0.4, 0.3], [0.4, 0.7]], 0.02, true).unwrap(),
    ]
}

#[test]
fn chips_lie_on_edges() {
    let cube = slanted(shapes::cube(), 2.0);
    let whole = everything();
    let painted = Painted::of(&cube, &[&whole]);
    let real = cube.edges_of_a_box();
    for how_much in HowMuch::ALL {
        let chips = Layer {
            how_much,
            ..layer(Effect::Chips, None)
        };
        let chips = painted.changed(&painted.with(&[chips]));
        assert!(chips.len() > 200, "{how_much:?}: {}", chips.len());
        let sample = chips.iter().step_by(chips.len() / 200);
        let (near, all) = sample.fold((0, 0), |(near, all), at| {
            let is_near = cube.distance(*at, &real) <= 8.0;
            (near + usize::from(is_near), all + 1)
        });
        assert!(near * 100 >= all * 90, "{how_much:?}: {near} of {all}");
    }
}

#[test]
fn a_ball_has_no_chips() {
    let ball = slanted(shapes::ball(), 2.0);
    let whole = everything();
    let painted = Painted::of(&ball, &[&whole]);
    let chips = painted.changed(&painted.with(&[layer(Effect::Chips, None)]));
    let there = ball.shape.depths.iter().flatten().count();
    assert!(chips.len() * 200 < there, "{} of {there}", chips.len());
}

#[test]
fn rust_starts_in_hollows() {
    let plate = seen(shapes::panels(), [0.0, 0.0], 1.0);
    let whole = everything();
    let painted = Painted::of(&plate, &[&whole]);
    let rust = painted.changed(&painted.with(&[layer(Effect::Rust, None)]));
    assert!(rust.len() > 2000, "{}", rust.len());
    let relief = Relief::of_shape(&plate.shape, plate.zoom);
    let width = plate.shape.width;
    let mut below = vec![false; painted.clean.pixels().len()];
    for at in 0..below.len() {
        let place = relief.at((at % width) as u32, (at / width) as u32);
        let is_hollow = place.is_some_and(|p| p.hollow > 0.35);
        below[at] = is_hollow || (at >= width && below[at - width]);
    }
    assert!(rust.iter().all(|at| below[*at]));
}

#[test]
fn nothing_lies_outside_of_the_strokes() {
    let plate = seen(shapes::panels(), [20.0, 10.0], 1.0);
    let whole = everything();
    let painted = Painted::of(&plate, &[&whole]);
    let size = painted.clean.dimensions();
    let cover = Cover::of(&across(), size, Rect::whole(size));
    for effect in Effect::ALL {
        let changed = painted.changed(&painted.with(&[layer(effect, Some(across()))]));
        assert!(!changed.is_empty(), "{effect:?}");
        let covered = |at: &usize| cover.at(*at as u32 % size.0, *at as u32 / size.0) > 0.0;
        assert!(changed.iter().all(covered), "{effect:?}");
    }
}

#[test]
fn nothing_lies_beside_the_model() {
    let ball = seen(shapes::ball(), [0.0, 0.0], 1.0);
    let whole = everything();
    let painted = Painted::of(&ball, &[&whole]);
    let width = ball.shape.width;
    let there: Vec<_> = ball.shape.depths.iter().map(Option::is_some).collect();
    for effect in [Effect::Glaze, Effect::Mud, Effect::Blood] {
        let changed = painted.changed(&painted.with(&[layer(effect, None)]));
        assert!(changed.len() > 100, "{effect:?}");
        let is_near = |at: &usize| {
            let around = [at - 2, at + 2, at - 2 * width, at + 2 * width];
            there[*at] || around.iter().any(|at| there[*at])
        };
        assert!(changed.iter().all(is_near), "{effect:?}");
    }
}

#[test]
fn a_further_stroke_changes_nothing_below_the_first() {
    let plate = seen(shapes::panels(), [20.0, 10.0], 1.0);
    let whole = everything();
    let painted = Painted::of(&plate, &[&whole]);
    let size = painted.clean.dimensions();
    let mut more = across();
    more.push(Stroke::line(&[[0.5, 0.3], [0.8, 0.8]], 0.08, false).unwrap());
    let cover = Cover::of(&across(), size, Rect::whole(size));
    for effect in Effect::ALL {
        let first = painted.with(&[layer(effect, Some(across()))]);
        assert_eq!(first, painted.with(&[layer(effect, Some(across()))]));
        let second = painted.with(&[layer(effect, Some(more.clone()))]);
        let pixels = first.enumerate_pixels().zip(second.pixels());
        for ((x, y, before), after) in pixels {
            assert!(
                cover.at(x, y) < 1.0 || before == after,
                "{effect:?} {x} {y}"
            );
        }
    }
}

#[test]
fn one_part_is_drawn_as_in_the_whole() {
    let plate = seen(shapes::panels(), [20.0, 10.0], 1.0);
    let whole = everything();
    let painted = Painted::of(&plate, &[&whole]);
    let (width, height) = painted.clean.dimensions();
    let layers = Effect::ALL.map(|effect| layer(effect, Some(across())));
    let all = painted.with(&layers);
    let mut parts = painted.clean.clone();
    let (x, y) = (width * 2 / 5, height / 2 + 3);
    for (left, right) in [(0, x), (x, width)] {
        for (top, bottom) in [(0, y), (y, height)] {
            let part = Rect {
                left,
                top,
                right,
                bottom,
            };
            weather(&mut parts, &painted.clean, &painted.ground, &layers, part);
        }
    }
    assert!(parts == all);
}

#[test]
fn more_covers_more_and_the_same_places_too() {
    for (effect, shape) in Effect::ALL.map(|effect| match effect {
        Effect::Chips => (effect, slanted(shapes::cube(), 2.0)),
        _ => (effect, seen(shapes::panels(), [0.0, 0.0], 1.0)),
    }) {
        let whole = everything();
        let painted = Painted::of(&shape, &[&whole]);
        let sums = HowMuch::ALL.map(|how_much| {
            let own = Layer {
                how_much,
                ..layer(effect, None)
            };
            let picture = painted.with(&[own]);
            let pairs = painted.clean.pixels().zip(picture.pixels());
            pairs.map(|(a, b)| u64::from(change(*a, *b))).sum::<u64>()
        });
        let [little, some, lot] = sums;
        assert!(little > 0, "{effect:?}");
        assert!(some * 100 > little * 130, "{effect:?}: {sums:?}");
        assert!(lot * 100 > some * 120, "{effect:?}: {sums:?}");
    }
}

#[test]
fn a_small_copy_shows_the_same() {
    let plate = seen(shapes::panels(), [20.0, 10.0], 1.0);
    let whole = everything();
    let painted = Painted::of(&plate, &[&whole]);
    let (width, height) = painted.clean.dimensions();
    let small = imageops::resize(
        &painted.clean,
        width / 2,
        height / 2,
        imageops::FilterType::Triangle,
    );
    let relief = Relief::of_shape(&plate.shape, plate.zoom);
    let ground = Ground::new(&small, &[&whole], Some(&relief), 0.0);
    for effect in Effect::ALL {
        let large = painted.with(&[layer(effect, None)]);
        let large = imageops::resize(&large, 40, 40, imageops::FilterType::Triangle);
        let small = weathered(&small, &ground, &[layer(effect, None)]);
        let small = imageops::resize(&small, 40, 40, imageops::FilterType::Triangle);
        let pairs = large.pixels().zip(small.pixels());
        let off: u32 = pairs.map(|(a, b)| change(*a, *b)).sum();
        let mean = f64::from(off) / 1600.0;
        assert!(mean < 12.0, "{effect:?}: {mean}");
    }
}

#[test]
fn bare_metal_is_seen_only_on_metal() {
    let cube = slanted(shapes::cube(), 2.0);
    let half = |from: f64, to: f64| -> Vec<Outline> {
        let corners = [[from, 0.0], [to, 0.0], [to, 1.0], [from, 1.0]];
        vec![corners.map(|c| c.to_vec()).to_vec()]
    };
    let (left, right) = (half(0.0, 0.5), half(0.5, 1.0));
    let painted = Painted::of(&cube, &[&left, &right]);
    let chips = Layer {
        shows: vec![Shows::OnMetal, Shows::Yes],
        ..layer(Effect::Chips, None)
    };
    let picture = painted.with(&[chips]);
    let green = picture.enumerate_pixels().filter(|(.., p)| {
        let [r, g, _] = p.0;
        g > r.saturating_add(40)
    });
    let columns: Vec<_> = green.map(|(x, ..)| x).collect();
    assert!(columns.len() > 100, "{}", columns.len());
    assert!(columns.iter().all(|x| *x < picture.width().div_ceil(2)));
}

#[test]
fn an_area_that_does_not_suit_stays_clean_also_below_another() {
    let plate = seen(shapes::panels(), [20.0, 10.0], 1.0);
    let whole = everything();
    let corners = [[0.4, 0.4], [0.6, 0.4], [0.6, 0.6], [0.4, 0.6]];
    let top: Vec<Outline> = vec![corners.map(|c| c.to_vec()).to_vec()];
    let painted = Painted::of(&plate, &[&whole, &top]);
    let (width, height) = painted.clean.dimensions();
    for effect in Effect::ALL {
        let own = Layer {
            shows: vec![Shows::Yes, Shows::No],
            ..layer(effect, None)
        };
        let changed = painted.changed(&painted.with(&[own]));
        assert!(!changed.is_empty());
        let inside = |at: &usize| {
            let (x, y) = (*at as u32 % width, *at as u32 / width);
            let within = |v: u32, of: u32| v > of * 2 / 5 + 1 && v + 2 < of * 3 / 5;
            within(x, width) && within(y, height)
        };
        assert!(!changed.iter().any(inside), "{effect:?}");
    }
}

#[test]
fn small_pictures_show_each_effect_and_can_be_told_apart() {
    let plate = seen(shapes::panels(), [20.0, 10.0], 1.0);
    let whole = everything();
    let painted = Painted::of(&plate, &[&whole]);
    let layers = Effect::ALL.map(|effect| layer(effect, None));
    let alone = each_alone(&painted.clean, &painted.ground, &layers);
    assert!(alone.iter().all(Option::is_some));
    let nowhere = Layer {
        shows: vec![Shows::No],
        ..layer(Effect::Mud, None)
    };
    assert_eq!(
        each_alone(&painted.clean, &painted.ground, &[nowhere]),
        [None]
    );
    for layer in &layers {
        let [little, some, lot] = amounts(&painted.clean, &painted.ground, layer).unwrap();
        for (a, b) in [(&little, &some), (&some, &lot)] {
            let pairs = a.pixels().zip(b.pixels());
            let off: u32 = pairs.map(|(a, b)| change(*a, *b)).sum();
            let mean = f64::from(off) / a.pixels().len() as f64;
            assert!(mean > 1.0, "{:?}: {mean}", layer.effect);
        }
    }
}

#[test]
fn a_picture_without_a_shape_gets_all_effects() {
    let picture = RgbImage::from_fn(700, 500, |x, y| {
        let is_line = y % 90 < 6 || x % 130 < 4;
        let light = 120 + (x * 90 / 700) as u8;
        Rgb([if is_line { 25 } else { light }; 3])
    });
    let whole = everything();
    let coats = [Coat::new(Tones::plain(rgb([190, 195, 200])), &whole)];
    let painted = |layers: &[Layer]| {
        let work = Paintwork {
            coats: &coats,
            layers,
            relief: None,
            above: 0.0,
        };
        work.on(&picture)
    };
    let clean = painted(&[]);
    for effect in Effect::ALL {
        let with = painted(&[layer(effect, None)]);
        let pairs = clean.pixels().zip(with.pixels());
        let changed = pairs.filter(|(a, b)| change(**a, **b) > 30).count();
        assert!(changed > 1000, "{effect:?}: {changed}");
    }
}
