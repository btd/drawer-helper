mod common;

use common::{Fill, dirty, even, outline, picture, smooth, tones};
use paint_core::{
    colour::{Lab, delta_e},
    photo::Picture,
    reference::{Outline, Reading, read_areas},
};

const ALL: [f64; 4] = [0.0, 0.0, 1.0, 1.0];

fn open(size: (u32, u32), parts: &[([f64; 4], Fill)]) -> Picture {
    let dir = tempfile::tempdir().unwrap();
    Picture::open(&picture(dir.path(), "picture.png", size, parts)).unwrap()
}

fn read(fill: Fill) -> Reading {
    let picture = open((80, 80), &[(ALL, fill)]);
    let outlines = [outline(ALL)];
    read_areas(&picture, &[("area", &outlines)])
        .remove(0)
        .unwrap()
}

fn colours(reading: &Reading) -> Vec<Lab> {
    let steps = [reading.shadow, Some(reading.base), reading.highlight];
    steps.iter().flatten().map(|t| t.colour).collect()
}

const BASES: [[f64; 3]; 6] = [
    [45.0, -25.0, -12.0],
    [50.0, 45.0, 30.0],
    [60.0, 2.0, 3.0],
    [35.0, 20.0, -35.0],
    [70.0, 8.0, 45.0],
    [25.0, 3.0, -5.0],
];

fn dirt() -> [Lab; 3] {
    [
        Lab::new(4.0, 0.0, 0.0),
        Lab::new(98.0, 0.0, 0.0),
        Lab::new(60.0, 50.0, 60.0),
    ]
}

#[test]
fn finds_the_true_colours_in_all_shares_and_with_dirt() {
    let shares = [
        [0.34, 0.33, 0.33],
        [0.25, 0.60, 0.15],
        [0.60, 0.28, 0.12],
        [0.12, 0.20, 0.68],
    ];
    for [l, a, b] in BASES {
        let truth = [
            Lab::new(l - 15.0, a * 0.8, b * 0.8),
            Lab::new(l, a, b),
            Lab::new(l + 15.0, a * 0.8, b * 0.8),
        ];
        for share in shares {
            for noise in [0.5, 1.5] {
                for dirt in std::iter::once(None).chain(dirt().map(Some)) {
                    let mut fill = tones(truth.into_iter().zip(share).collect(), noise);
                    if let Some(dirt) = dirt {
                        fill = dirty(fill, dirt, 0.05);
                    }
                    let found = colours(&read(fill));
                    assert_eq!(found.len(), 3, "{truth:?} {share:?} {dirt:?}");
                    for (found, truth) in found.iter().zip(truth) {
                        assert!(delta_e(*found, truth) < 2.0, "{found:?} {truth:?} {dirt:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn a_little_dirt_hardly_changes_smooth_shading() {
    for [l, a, b] in BASES {
        let base = Lab::new(l, a, b);
        let clean = colours(&read(smooth(base)));
        for dirt in dirt() {
            let found = colours(&read(dirty(smooth(base), dirt, 0.05)));
            assert_eq!(found.len(), clean.len());
            for (found, clean) in found.iter().zip(&clean) {
                assert!(delta_e(*found, *clean) <= 2.0, "{found:?} {clean:?}");
            }
        }
    }
}

#[test]
fn an_even_area_has_only_a_base() {
    for [l, a, b] in BASES {
        let reading = read(even(Lab::new(l, a, b)));
        assert!(reading.shadow.is_none() && reading.highlight.is_none());
        assert!(delta_e(reading.base.colour, Lab::new(l, a, b)) < 1.0);
        assert!(!reading.several_colours);
    }
}

#[test]
fn the_larger_of_two_tones_is_the_base() {
    let (dark, light) = (Lab::new(30.0, 10.0, 10.0), Lab::new(60.0, 10.0, 10.0));
    let mostly_dark = read(tones(vec![(dark, 0.7), (light, 0.3)], 0.5));
    assert!(mostly_dark.shadow.is_none());
    assert!(delta_e(mostly_dark.base.colour, dark) < 1.0);
    let highlight = mostly_dark.highlight.unwrap();
    assert!(delta_e(highlight.colour, light) < 1.0);
    assert!((highlight.share - 0.3).abs() < 0.03);

    let mostly_light = read(tones(vec![(dark, 0.3), (light, 0.7)], 0.5));
    assert!(mostly_light.highlight.is_none());
    assert!(delta_e(mostly_light.base.colour, light) < 1.0);
    assert!(delta_e(mostly_light.shadow.unwrap().colour, dark) < 1.0);
}

#[test]
fn clearly_different_hues_are_reported() {
    let (blue, orange) = (Lab::new(45.0, -10.0, -25.0), Lab::new(55.0, 40.0, 45.0));
    let several = |share: f64| {
        let parts = [(ALL, even(blue)), ([0.0, 0.0, share, 1.0], even(orange))];
        let outlines = [outline(ALL)];
        let picture = open((100, 100), &parts);
        read_areas(&picture, &[("area", &outlines)])
            .remove(0)
            .unwrap()
            .several_colours
    };
    assert!(!several(0.14));
    assert!(several(0.15));
}

#[test]
fn a_pixel_in_two_areas_belongs_to_the_last_one() {
    let (red, green) = (Lab::new(45.0, 50.0, 30.0), Lab::new(50.0, -30.0, 30.0));
    let belt = [0.0, 0.4, 1.0, 0.6];
    let picture = open((100, 100), &[(ALL, even(red)), (belt, even(green))]);
    let (cloak, belt) = ([outline(ALL)], [outline(belt)]);
    let found = read_areas(&picture, &[("cloak", &cloak), ("belt", &belt)]);
    let [cloak_read, belt_read] = [0, 1].map(|i| found[i].clone().unwrap());
    assert_eq!((cloak_read.pixels, belt_read.pixels), (8000, 2000));
    assert!(delta_e(cloak_read.base.colour, red) < 1.0);
    assert!(delta_e(belt_read.base.colour, green) < 1.0);

    let covered = read_areas(&picture, &[("belt", &belt), ("cloak", &cloak)]);
    let message = covered[0].clone().unwrap_err();
    assert!(message.contains("cloak"), "{message}");
    assert_eq!(covered[1].clone().unwrap().pixels, 10_000);
}

#[test]
fn an_area_may_have_several_parts_of_any_shape() {
    let picture = open((100, 100), &[(ALL, even(Lab::new(50.0, 0.0, 0.0)))]);
    let triangle = vec![vec![0.0, 0.0], vec![0.5, 0.0], vec![0.0, 0.5]];
    let parts = [triangle, outline([0.6, 0.6, 0.8, 0.8])];
    let reading = read_areas(&picture, &[("trim", &parts)]).remove(0).unwrap();
    assert!((1625..=1675).contains(&reading.pixels), "{reading:?}");
}

#[test]
fn an_area_needs_64_pixels() {
    let picture = open((100, 100), &[(ALL, even(Lab::new(50.0, 0.0, 0.0)))]);
    let size = |width: f64| {
        let area = [outline([0.1, 0.1, 0.1 + width, 0.18])];
        read_areas(&picture, &[("gem", &area)]).remove(0)
    };
    assert_eq!(size(0.08).unwrap().pixels, 64);
    let message = size(0.07).unwrap_err();
    assert!(
        message.contains("56") && message.contains("64"),
        "{message}"
    );
}

#[test]
fn an_invalid_outline_is_explained_and_does_not_affect_others() {
    let picture = open((100, 100), &[(ALL, even(Lab::new(50.0, 0.0, 0.0)))]);
    let good = [outline(ALL)];
    let bad: [Outline; 5] = [
        vec![vec![0.1, 0.1], vec![0.5, 0.5]],
        vec![vec![0.1, 0.1], vec![0.5, 0.5], vec![1.2, 0.5]],
        vec![vec![0.1, 0.1], vec![0.5, 0.5], vec![0.5]],
        vec![vec![0.1, 0.1], vec![0.5, 0.5], vec![0.5, f64::NAN]],
        vec![],
    ];
    for bad in bad {
        let bad = [bad];
        let found = read_areas(&picture, &[("cloak", &good), ("belt", &bad)]);
        assert_eq!(found[0].clone().unwrap().pixels, 10_000);
        let message = found[1].clone().unwrap_err();
        assert!(message.contains("at least 3 points"), "{message}");
        assert!(message.contains("[[0.2"), "{message}");
    }
}

#[test]
fn outlines_fit_the_upright_picture() {
    let dir = tempfile::tempdir().unwrap();
    let (red, green) = (Lab::new(45.0, 50.0, 30.0), Lab::new(50.0, -30.0, 30.0));
    let parts = [
        (ALL, even(red)),
        // With orientation 6, the stored left edge is the upper edge of the upright picture.
        ([0.0, 0.0, 0.3, 1.0], even(green)),
    ];
    let path = picture(dir.path(), "picture.jpg", (200, 100), &parts);
    let jpeg = std::fs::read(&path).unwrap();
    let exif =
        b"\xFF\xE1\x00\x22Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
    let turned = [&jpeg[..2], exif, &jpeg[2..]].concat();
    std::fs::write(&path, turned).unwrap();
    let picture = Picture::open(&path).unwrap();
    let top = [outline([0.1, 0.0, 0.9, 0.25])];
    let reading = read_areas(&picture, &[("hood", &top)]).remove(0).unwrap();
    assert!(delta_e(reading.base.colour, green) < 3.0, "{reading:?}");
}
