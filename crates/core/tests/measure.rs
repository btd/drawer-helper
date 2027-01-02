mod common;

use common::*;
use paint_core::{
    colour::{Colour, Direction, Lab},
    measure::drift,
    message::MeasureWarning,
};

/// Chart and measured colour of 18 paints of one real card.
const REAL: [(&str, &str); 18] = [
    ("#7D1F1F", "#7A2B31"),
    ("#C778A5", "#D271BC"),
    ("#862351", "#933153"),
    ("#4B2753", "#3C3057"),
    ("#302337", "#2D2E4C"),
    ("#016160", "#1A7098"),
    ("#00A27D", "#299D8F"),
    ("#007155", "#018684"),
    ("#1F3727", "#334343"),
    ("#406037", "#3B6E4D"),
    ("#576033", "#527648"),
    ("#4F8436", "#559B2C"),
    ("#6F6D61", "#676B73"),
    ("#C22222", "#BE343A"),
    ("#461E26", "#3C262D"),
    ("#2D1E33", "#272530"),
    ("#1B3E54", "#313E4C"),
    ("#83C192", "#7CD1C1"),
];

fn hex(text: &str) -> Lab {
    Colour::Hex(text.into()).lab()
}

/// Pairs that moved by these amounts in blue.
fn moved(by: &[f64]) -> Vec<(Lab, Lab)> {
    let grey = |b| Lab::new(50.0, 0.0, b);
    by.iter().map(|b| (grey(0.0), grey(-b))).collect()
}

#[test]
fn most_colours_of_a_real_card_moved_the_same_way() {
    let real: Vec<_> = REAL.iter().map(|(a, b)| (hex(a), hex(b))).collect();
    let (direction, moved, paints) = drift(&real).unwrap();
    assert_eq!((direction, paints), (Direction::Bluer, 18));
    assert!((13..=16).contains(&moved), "{moved}");
}

#[test]
fn a_drift_needs_enough_paints_that_moved_far_enough_together() {
    let bluer = |moved, paints| Some((Direction::Bluer, moved, paints));
    assert_eq!(drift(&moved(&[9.0; 4])), None);
    assert_eq!(drift(&moved(&[5.0; 5])), bluer(5, 5));
    assert_eq!(drift(&moved(&[4.99; 5])), None);
    // Seven of ten moved.
    let share = |far: usize| {
        let by: Vec<_> = (0..10).map(|n| if n < far { 9.0 } else { 0.0 }).collect();
        drift(&moved(&by))
    };
    assert_eq!(share(7), bluer(7, 10));
    assert_eq!(share(6), None);
    // Two units count as moved.
    let limit = |last| drift(&moved(&[9.0, 9.0, 9.0, last, 0.0]));
    assert_eq!(limit(2.0), bluer(4, 5));
    assert_eq!(limit(1.99), None);
}

#[test]
fn moves_in_different_directions_are_no_drift() {
    let grey = Lab::new(50.0, 0.0, 0.0);
    let places = [
        (9.0, 0.0, 0.0),
        (-9.0, 0.0, 0.0),
        (0.0, 9.0, 0.0),
        (0.0, -9.0, 0.0),
        (0.0, 0.0, 9.0),
        (0.0, 0.0, -9.0),
    ];
    let own = places.map(|(l, a, b)| (grey, Lab::new(50.0 + l, a, b)));
    assert_eq!(drift(&own), None);
    let every = [
        Direction::Lighter,
        Direction::Darker,
        Direction::Redder,
        Direction::Greener,
        Direction::Yellower,
        Direction::Bluer,
    ];
    for (pair, direction) in own.into_iter().zip(every) {
        assert_eq!(drift(&[pair; 6]), Some((direction, 6, 6)));
    }
}

#[test]
fn a_wrong_reference_is_pointed_out_when_measuring() {
    let dir = tempfile::tempdir().unwrap();
    let store = store_in(dir.path());
    let codes = ["72.021", "72.008", "72.023", "72.029", "72.030"];
    let mut card = Card::new().patch(cell(0, 0), [192; 3]);
    let mut tiles = Vec::new();
    for (n, code) in (0..).zip(codes) {
        let chart = paint(&store, code).chart_colour.unwrap();
        let hex = paint_core::colour::screen_hex(chart.lab());
        let rgb = [1, 3, 5].map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap());
        card = card.patch(cell(n, 2), rgb);
        tiles.push(tile(cell(n, 2), code));
    }
    let photo = card.save(dir.path(), "card.png");
    let drift = |value| {
        let reference = vec![grey_reference(cell(0, 0), value)];
        let request = request(&photo, reference, tiles.clone());
        let warnings = store.measure(&request).unwrap().warnings;
        let mut drifts = warnings.into_iter();
        drifts.find(|w| matches!(w, MeasureWarning::Drift { .. }))
    };
    assert_eq!(drift(192), None);
    let text = drift(240).unwrap().to_string();
    assert!(text.starts_with("5 of 5 colours are lighter"), "{text}");
}

#[test]
fn an_open_picture_can_be_measured_without_tiles() {
    let dir = tempfile::tempdir().unwrap();
    let store = store_in(dir.path());
    let photo = Card::new()
        .patch(cell(0, 0), [192; 3])
        .patch(cell(2, 2), [255; 3]);
    let photo = photo.save(dir.path(), "card.png");
    let picture = std::sync::Arc::new(paint_core::photo::Picture::open(&photo).unwrap());
    let measure = |tiles: &[_]| {
        let reference = [grey_reference(cell(0, 0), 192)];
        store
            .measure_picture(picture.clone(), &reference, tiles)
            .unwrap()
    };
    assert!(measure(&[]).tiles.is_empty());
    let too_bright = measure(&[tile(cell(2, 2), "72.021")]);
    assert!(too_bright.tiles[0].message.is_some());
}

/// Silver as it is, beside paints that fit their charts.
#[test]
fn a_metallic_is_compared_with_its_estimate_and_says_nothing_about_the_light() {
    let dir = tempfile::tempdir().unwrap();
    let store = store_in(dir.path());
    let codes = [
        "72.052", "72.053", "72.054", "72.056", "72.057", "72.058", "72.059",
    ];
    let mut card = Card::new().patch(cell(0, 0), [192; 3]);
    let mut tiles = Vec::new();
    for (n, code) in (0..).zip(codes) {
        let at = cell(n % 4, 1 + n / 4);
        let hex = paint_core::colour::screen_hex(paint(&store, code).lab().unwrap());
        let rgb = [1, 3, 5].map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap());
        card = card.patch(at, rgb);
        tiles.push(tile(at, code));
    }
    let photo = card.save(dir.path(), "card.png");
    let reference = vec![grey_reference(cell(0, 0), 192)];
    let found = store.measure(&request(&photo, reference, tiles)).unwrap();
    for tile in &found.tiles {
        let differs = tile.catalogue_delta_e.unwrap();
        assert!(differs < 1.5, "{:?} {differs}", tile.paint);
    }
    let is_drift = |w: &MeasureWarning| matches!(w, MeasureWarning::Drift { .. });
    assert!(!found.warnings.iter().any(is_drift));
}
