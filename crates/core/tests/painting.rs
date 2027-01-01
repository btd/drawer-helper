mod common;
#[path = "common/shapes.rs"]
mod shapes;

use image::RgbImage;
use paint_core::{
    colour::{Colour, Lab, delta_e},
    highlights::Choices,
    painting::{Coat, details, grey_copy, painted},
    plan::{Step, Tones},
    relief::Relief,
    strokes::{LeaveOut, Stroke},
};
use shapes::{Seen, everything, seen, slanted};

#[test]
fn a_grey_copy_keeps_the_lightness_of_the_picture() {
    let colours = [[180, 40, 30], [20, 90, 200], [250, 240, 90], [0, 0, 0]];
    let picture = RgbImage::from_fn(4, 1, |x, _| image::Rgb(colours[x as usize]));
    let copy = grey_copy(&picture, &[], None);
    assert_eq!(copy.dimensions(), picture.dimensions());
    for (own, grey) in picture.pixels().zip(copy.pixels()) {
        let (own, grey) = (common::lab(own.0), common::lab(grey.0));
        assert!((own.l - grey.l).abs() < 0.5, "{own:?} {grey:?}");
        assert!(grey.a.abs() < 0.1 && grey.b.abs() < 0.1, "{grey:?}");
    }
}

#[test]
fn a_grey_copy_shows_the_lightness_of_the_planned_colours() {
    let picture = RgbImage::from_pixel(100, 100, image::Rgb([180, 40, 30]));
    let part = |x0: f64, x1: f64| {
        let corners = [[x0, 0.0], [x1, 0.0], [x1, 1.0], [x0, 1.0]];
        vec![corners.map(|c| c.to_vec()).to_vec()]
    };
    let (left, middle) = (part(0.0, 0.5), part(0.4, 0.7));
    let areas = [
        Coat::new(Tones::plain(Lab::new(80.0, 40.0, -20.0)), &left),
        Coat::new(Tones::plain(Lab::new(20.0, 0.0, 30.0)), &middle),
    ];
    let copy = grey_copy(&picture, &areas, None);
    let at = |x: u32| common::lab(copy.get_pixel(x, 50).0);
    let own = common::lab([180, 40, 30]).l;
    // Where they overlap, the later one lies on top. Without an area, it is the picture.
    for (x, l) in [(20, 80.0), (45, 20.0), (60, 20.0), (90, own)] {
        assert!((at(x).l - l).abs() < 0.5, "{x}: {:?}", at(x));
        assert!(at(x).a.abs() < 0.1 && at(x).b.abs() < 0.1);
    }
}

fn hex(text: &str) -> Lab {
    Colour::Hex(text.into()).lab()
}

#[test]
fn a_painted_area_has_the_planned_colours_with_its_light_and_shadow() {
    let ramp = RgbImage::from_fn(200, 10, |x, _| image::Rgb([(30 + x) as u8; 3]));
    let tones = Tones {
        shadow: Some(hex("#200808")),
        highlight: Some(hex("#F09070")),
        ..Tones::plain(hex("#A02020"))
    };
    let area = everything();
    let copy = painted(&ramp, &[Coat::new(tones, &area)], None);
    let at = |x: u32| common::lab(copy.get_pixel(x, 5).0);
    let near = |x: u32, wanted: Lab| {
        let off = delta_e(at(x), wanted);
        assert!(off < 3.0, "{x}: {off}");
    };
    near(0, tones.shadow.unwrap());
    near(100, tones.base);
    near(199, tones.highlight.unwrap());
    for x in 1..200 {
        assert!(at(x).l + 1.0 >= at(x - 1).l, "lighter to the right: {x}");
    }
}

#[test]
fn one_colour_keeps_the_shape_and_a_flat_area_stays_flat() {
    let area = everything();
    let blue = Tones::plain(hex("#2040A0"));
    let ramp = RgbImage::from_fn(200, 10, |x, _| image::Rgb([(30 + x) as u8; 3]));
    let copy = painted(&ramp, &[Coat::new(blue, &area)], None);
    let at = |x: u32| common::lab(copy.get_pixel(x, 5).0);
    assert!(at(0).l + 10.0 < at(100).l && at(100).l + 5.0 < at(199).l);

    let flat = RgbImage::from_fn(20, 20, |x, y| image::Rgb([128 + ((x + y) % 2) as u8; 3]));
    let copy = painted(&flat, &[Coat::new(blue, &area)], None);
    for pixel in copy.pixels() {
        assert!(delta_e(common::lab(pixel.0), blue.base) < 1.0, "{pixel:?}");
    }

    let black = painted(
        &ramp,
        &[Coat::new(Tones::plain(hex("#101010")), &area)],
        None,
    );
    assert!(
        common::lab(black.get_pixel(199, 5).0).l < 15.0,
        "black stays black"
    );

    let white = painted(
        &ramp,
        &[Coat::new(Tones::plain(hex("#FFFFFF")), &area)],
        None,
    );
    let at = |x: u32| common::lab(white.get_pixel(x, 5).0).l;
    assert!(at(100) + 5.0 < at(195), "white shows its shape");
    assert!(at(195) > 98.0);
}

#[test]
fn only_the_areas_are_painted_and_the_later_one_lies_on_top() {
    let picture = RgbImage::from_pixel(100, 10, image::Rgb([128; 3]));
    let part = |x0: f64, x1: f64| {
        let corners = [[x0, 0.0], [x1, 0.0], [x1, 1.0], [x0, 1.0]];
        vec![corners.map(|c| c.to_vec()).to_vec()]
    };
    let (left, middle) = (part(0.0, 0.5), part(0.4, 0.7));
    let (red, green) = (Tones::plain(hex("#A02020")), Tones::plain(hex("#208020")));
    let copy = painted(
        &picture,
        &[Coat::new(red, &left), Coat::new(green, &middle)],
        None,
    );
    let near = |x: u32, wanted: Lab| {
        assert!(
            delta_e(common::lab(copy.get_pixel(x, 5).0), wanted) < 1.0,
            "{x}"
        );
    };
    near(10, red.base);
    near(45, green.base);
    near(65, green.base);
    assert_eq!(copy.get_pixel(90, 5).0, [128; 3]);
    assert_eq!(painted(&picture, &[Coat::new(red, &[])], None), picture);
    // What has no paint yet is grey, like primer.
    let render = RgbImage::from_pixel(100, 10, image::Rgb([180, 40, 30]));
    let copy = painted(&render, &[Coat::new(green, &middle)], None);
    assert_eq!(
        copy.get_pixel(90, 5),
        grey_copy(&render, &[], None).get_pixel(90, 5)
    );
}

// Highlights

fn dark() -> Tones {
    Tones {
        shadow: Some(hex("#101418")),
        ..Tones::plain(hex("#303840"))
    }
}

fn light() -> Option<Lab> {
    Some(hex("#C0D0E0"))
}

/// The same with a highlight that has the colour of the base, so that only light is missing.
fn unlit(step: Step) -> Tones {
    let base = Some(dark().base);
    match step {
        Step::DryBrush => Tones {
            dry_brush: base,
            ..dark()
        },
        _ => Tones {
            edges: base,
            ..dark()
        },
    }
}

/// The whole picture of a shape, painted at the size of the shape file.
fn painted_shape(shape: &Seen, tones: Tones) -> RgbImage {
    let relief = Relief::of_shape(&shape.shape, shape.zoom);
    let (width, height) = (shape.shape.width as u32, shape.shape.height as u32);
    let ground = RgbImage::from_pixel(width, height, image::Rgb([90; 3]));
    painted(&ground, &[Coat::new(tones, &everything())], Some(&relief))
}

/// The pixels that look different.
fn changed(a: &RgbImage, b: &RgbImage) -> Vec<usize> {
    let pixels = a.pixels().zip(b.pixels()).enumerate();
    pixels
        .filter(|(_, (a, b))| delta_e(common::lab(a.0), common::lab(b.0)) > 8.0)
        .map(|(at, _)| at)
        .collect()
}

#[test]
fn an_edge_highlight_is_a_thin_line_on_the_edges() {
    for zoom in [1.0, 2.0] {
        let cube = slanted(shapes::cube(), zoom);
        let edges = Tones {
            edges: light(),
            ..dark()
        };
        let line = changed(
            &painted_shape(&cube, unlit(Step::Edges)),
            &painted_shape(&cube, edges),
        );
        let real = cube.edges_of_a_box();
        assert!(line.len() > real.len(), "{} {}", line.len(), real.len());
        let sampled: Vec<_> = line.iter().step_by(9).collect();
        let near = |at: &&&usize| cube.distance(***at, &real) <= 3.0 * zoom as f32;
        let good = sampled.iter().filter(near).count();
        assert!(
            good * 10 >= sampled.len() * 9,
            "{good} of {}",
            sampled.len()
        );
    }
}

#[test]
fn a_dry_brush_leaves_hollows_free_and_has_grain() {
    let with_dry = Tones {
        dry_brush: light(),
        ..dark()
    };
    for shape in [shapes::folds(), shapes::panels(), shapes::fine_roughness()] {
        let shape = seen(shape, [0.0, 0.0], 1.0);
        let relief = Relief::of_shape(&shape.shape, shape.zoom);
        let (without, with) = (
            painted_shape(&shape, unlit(Step::DryBrush)),
            painted_shape(&shape, with_dry),
        );
        let width = without.width() as usize;
        let brushed = changed(&without, &with);
        assert!(brushed.len() > 1000, "{}", brushed.len());
        let place = |at: usize| relief.at((at % width) as u32, (at / width) as u32);
        let wrong = |at: &&usize| place(**at).is_some_and(|p| p.hollow > 0.5);
        assert_eq!(brushed.iter().filter(wrong).count(), 0);
        let steps = brushed.windows(2).filter(|w| w[1] != w[0] + 1).count();
        assert!(steps * 40 > brushed.len(), "grain, not a surface: {steps}");
    }
}

#[test]
fn layers_get_smaller_towards_the_light() {
    let ball = seen(shapes::ball(), [0.0, 0.0], 1.0);
    let layers = Tones {
        highlight: light(),
        ..dark()
    };
    let copy = painted_shape(&ball, layers);
    let top = hex("#C0D0E0");
    let mut covered = [0_usize; 3];
    for pixel in copy.pixels() {
        let colour = common::lab(pixel.0);
        let share = (colour.l - dark().base.l) / (top.l - dark().base.l);
        for (band, count) in covered.iter_mut().enumerate() {
            *count += usize::from(share > (band + 1) as f64 / 3.0 - 0.06);
        }
    }
    let smaller = |w: &[usize]| w[1] * 10 < w[0] * 9;
    assert!(
        covered.windows(2).all(smaller) && covered[2] > 1000,
        "{covered:?}"
    );
}

#[test]
fn highlights_look_the_same_every_time_and_lie_on_each_other() {
    let ball = seen(shapes::fine_roughness(), [0.0, 0.0], 1.0);
    let all = Tones {
        highlight: Some(hex("#506070")),
        dry_brush: Some(hex("#8090A0")),
        edges: light(),
        ..dark()
    };
    let copy = painted_shape(&ball, all);
    assert_eq!(copy, painted_shape(&ball, all));
    let layers = Tones {
        dry_brush: None,
        edges: None,
        ..all
    };
    let lightest = |copy: &RgbImage| {
        let light = copy.pixels().map(|p| common::lab(p.0).l);
        light.fold(0.0, f64::max)
    };
    assert!(lightest(&copy) > lightest(&painted_shape(&ball, layers)) + 10.0);
}

#[test]
fn a_grey_copy_has_the_highlights_too() {
    let cube = slanted(shapes::cube(), 1.0);
    let relief = Relief::of_shape(&cube.shape, cube.zoom);
    let ground = RgbImage::from_pixel(700, 700, image::Rgb([90; 3]));
    let area = everything();
    let edges = Tones {
        edges: light(),
        ..dark()
    };
    let of = |tones| grey_copy(&ground, &[Coat::new(tones, &area)], Some(&relief));
    let (without, with) = (of(unlit(Step::Edges)), of(edges));
    assert!(changed(&without, &with).len() > 500);
    assert!(with.pixels().all(|p| p.0[0].abs_diff(p.0[2]) <= 1));
}

// Highlights in places

/// The left half of a picture, without the soft border of a brush.
fn left_half() -> Stroke {
    let corners = [[0.0, 0.0], [0.5, 0.0], [0.5, 1.0], [0.0, 1.0]];
    Stroke::shape(&corners.map(|c| c.to_vec()).to_vec(), false).unwrap()
}

fn all_highlights() -> Tones {
    Tones {
        highlight: Some(hex("#506070")),
        dry_brush: Some(hex("#8090A0")),
        edges: light(),
        ..dark()
    }
}

#[test]
fn a_highlight_that_is_left_out_in_places_is_missing_only_there() {
    let cube = slanted(shapes::cube(), 1.0);
    let relief = Relief::of_shape(&cube.shape, cube.zoom);
    let ground = RgbImage::from_pixel(700, 700, image::Rgb([90; 3]));
    let tones = all_highlights();
    for step in Step::HIGHLIGHTS {
        let mut left_out = LeaveOut::default();
        left_out.of_mut(step).push(left_half());
        let mut without = tones;
        *match step {
            Step::Highlight => &mut without.highlight,
            Step::DryBrush => &mut without.dry_brush,
            _ => &mut without.edges,
        } = None;
        let of = |tones, leave_out: &LeaveOut| {
            let coat = Coat {
                leave_out: leave_out.clone(),
                ..Coat::new(tones, &everything())
            };
            let coat = std::slice::from_ref(&coat);
            let colour = painted(&ground, coat, Some(&relief));
            [colour, grey_copy(&ground, coat, Some(&relief))]
        };
        let everywhere = LeaveOut::default();
        let (with, without) = (of(tones, &everywhere), of(without, &everywhere));
        let places = of(tones, &left_out);
        for ((with, without), places) in with.iter().zip(&without).zip(&places) {
            assert!(with != without, "{step:?}");
            for (x, y, pixel) in places.enumerate_pixels() {
                let like = if x < 350 { without } else { with };
                assert_eq!(pixel, like.get_pixel(x, y), "{step:?} {x} {y}");
            }
        }
    }
}

#[test]
fn a_highlight_comes_back_where_it_is_erased_from_what_is_left_out() {
    let cube = slanted(shapes::cube(), 1.0);
    let relief = Relief::of_shape(&cube.shape, cube.zoom);
    let ground = RgbImage::from_pixel(700, 700, image::Rgb([90; 3]));
    let whole = Coat::new(all_highlights(), &everything());
    let mut again = whole.clone();
    let back = Stroke {
        erases: true,
        ..left_half()
    };
    again.leave_out.edges = vec![left_half(), back];
    let of = |coat: &Coat| painted(&ground, std::slice::from_ref(coat), Some(&relief));
    assert_eq!(of(&whole), of(&again));
}

// Small pictures

fn all_tones() -> Tones {
    Choices::of(Tones::plain(hex("#6A3B35"))).tones
}

/// How much of a picture is clearly another colour than in the other one.
fn differing(a: &RgbImage, b: &RgbImage) -> f64 {
    let far = |(a, b): (&image::Rgb<u8>, &image::Rgb<u8>)| {
        let sum: u32 =
            a.0.iter()
                .zip(b.0)
                .map(|(a, b)| u32::from(a.abs_diff(b)))
                .sum();
        sum > 24
    };
    let pixels = a.pixels().zip(b.pixels()).filter(|p| far(*p)).count();
    pixels as f64 / a.pixels().len() as f64
}

#[test]
fn small_pictures_show_the_same_square_where_all_highlights_can_be_seen() {
    let shapes = [
        ("folds", seen(shapes::folds(), [30.0, 20.0], 1.0)),
        ("fur", seen(shapes::fine_roughness(), [30.0, 20.0], 1.0)),
        ("panels", slanted(shapes::panels(), 1.0)),
        ("cube", seen(shapes::cube(), [30.0, 25.0], 1.0)),
    ];
    for (name, seen) in &shapes {
        let relief = Relief::of_shape(&seen.shape, seen.zoom);
        let found = details(
            seen.drawn.picture.image(),
            &everything(),
            &all_tones(),
            Some(&relief),
        )
        .unwrap();
        let [x, y, side] = found.square;
        let (width, height) = seen.drawn.picture.image().dimensions();
        assert!(x + side <= width && y + side <= height, "{name}");
        assert!(side >= 240, "{name}: {side}");
        for picture in &found.pictures {
            assert_eq!(picture.dimensions(), (side, side), "{name}");
        }
        let [shadow, layers, dry, edges] = &found.pictures;
        assert!(differing(shadow, layers) > 0.02, "{name}");
        for (a, b) in [(layers, dry), (dry, edges), (layers, edges)] {
            // Also in black and white.
            for (a, b) in [
                (a.clone(), b.clone()),
                (grey_copy(a, &[], None), grey_copy(b, &[], None)),
            ] {
                let share = differing(&a, &b);
                assert!(share > 0.02, "{name}: {share}");
            }
        }
    }
}

#[test]
fn the_shadow_is_drawn_alone_as_on_the_large_picture() {
    let picture = RgbImage::from_fn(600, 600, |x, _| image::Rgb([40 + (x / 4) as u8; 3]));
    let tones = all_tones();
    let alone = Tones {
        shadow: tones.shadow,
        ..Tones::plain(tones.base)
    };
    let found = details(&picture, &everything(), &tones, None).unwrap();
    let large = painted(&picture, &[Coat::new(alone, &everything())], None);
    let [x, y, side] = found.square;
    let part = image::imageops::crop_imm(&large, x, y, side, side).to_image();
    assert_eq!(found.pictures[0], part);
}

#[test]
fn the_square_finds_the_edges_of_a_large_plate() {
    let seen = slanted(shapes::plate(), 1.0);
    let relief = Relief::of_shape(&seen.shape, seen.zoom);
    let found = details(
        seen.drawn.picture.image(),
        &everything(),
        &all_tones(),
        Some(&relief),
    )
    .unwrap();
    let [x, y, side] = found.square;
    let inside = |v: u32, from: u32| (from..from + side).contains(&v);
    // The shape may have another size than its picture.
    let (width, own) = (seen.drawn.picture.image().width(), seen.shape.width as u32);
    let seen_there = |at: &usize| {
        let at = *at as u32;
        inside((at % own) * width / own, x) && inside((at / own) * width / own, y)
    };
    assert!(
        seen.edges_of_a_box()
            .iter()
            .filter(|e| seen_there(e))
            .count()
            > 100
    );
}

#[test]
fn small_and_narrow_areas_have_small_pictures_too() {
    let light = |x: u32, y: u32| image::Rgb([(60 + (x * 7 + y * 3) % 140) as u8; 3]);
    let picture = RgbImage::from_fn(600, 400, light);
    let part = |x0: f64, y0: f64, x1: f64, y1: f64| {
        let corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        vec![corners.map(|c| c.to_vec()).to_vec()]
    };
    for area in [
        part(0.0, 0.0, 0.02, 0.03),
        part(0.97, 0.0, 1.0, 1.0),
        part(0.0, 0.5, 1.0, 0.52),
        everything(),
    ] {
        let found = details(&picture, &area, &all_tones(), None).unwrap();
        let [x, y, side] = found.square;
        assert!(x + side <= 600 && y + side <= 400 && side >= 240);
    }
    assert!(details(&picture, &[], &all_tones(), None).is_none());
    let tiny = RgbImage::from_fn(50, 30, light);
    let found = details(&tiny, &everything(), &all_tones(), None).unwrap();
    assert_eq!(found.square[2], 30);
}
