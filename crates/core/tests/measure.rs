mod common;

use common::*;
use paint_core::{
    colour::{Colour, Direction, Lab},
    learning::Fit,
    measure::{MeasureRequest, Outcome, TileInput, drift},
    message::{MeasureWarning, MixProblem, TileProblem},
    shelf::ShelfStore,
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

// Mixes

const BLUE: &str = "72.021";
const WHITE: &str = "72.001";
const MIX: [(&str, u8); 2] = [(BLUE, 2), (WHITE, 1)];

/// A card with grey, a blue, a white and two places with the same mixed blue.
struct Palette {
    dir: tempfile::TempDir,
    store: ShelfStore,
    photo: std::path::PathBuf,
}

const BLUE_AT: [f64; 4] = [0.22, 0.42, 0.38, 0.58];
const WHITE_AT: [f64; 4] = [0.42, 0.42, 0.58, 0.58];
const MIXED_AT: [f64; 4] = [0.62, 0.42, 0.78, 0.58];
const MIXED: Rgb = [70, 110, 165];

fn palette() -> Palette {
    let dir = tempfile::tempdir().unwrap();
    let photo = Card::new()
        .patch(cell(0, 0), [192; 3])
        .patch(BLUE_AT, [30, 70, 140])
        .patch(WHITE_AT, [235, 236, 238])
        .patch(MIXED_AT, MIXED)
        .patch(cell(0, 4), [200, 30, 40])
        .save(dir.path(), "palette.png");
    let store = store_in(dir.path());
    Palette { dir, store, photo }
}

impl Palette {
    fn request(&self, tiles: Vec<TileInput>) -> MeasureRequest {
        request(&self.photo, vec![grey_reference(cell(0, 0), 192)], tiles)
    }

    fn measure(&self, tiles: Vec<TileInput>) -> paint_core::measure::Measurement {
        self.store.measure(&self.request(tiles)).unwrap()
    }

    fn save(&self, tiles: Vec<TileInput>) -> paint_core::swatches::SavedPhoto {
        let request = self.request(tiles);
        let revision = self.store.measure(&request).unwrap().revision;
        let saved = self.store.save_photo(&request, revision.as_deref());
        saved.unwrap()
    }

    fn file(&self) -> Option<String> {
        std::fs::read_to_string(self.dir.path().join("swatches.json")).ok()
    }
}

fn expected(measurement: &paint_core::measure::Measurement, tile: usize) -> Lab {
    let mix = measurement.tiles[tile].mix.as_ref().unwrap();
    mix.expected.unwrap()
}

#[test]
fn a_mix_is_measured_and_compared_with_what_was_expected() {
    let p = palette();
    let found = p.measure(vec![mix_tile(MIXED_AT, &MIX)]);
    let tile = &found.tiles[0];
    let mix = tile.mix.as_ref().unwrap();
    assert_eq!(tile.outcome, Outcome::Measured);
    assert!(tile.paint.is_none() && tile.label.is_none());
    assert_eq!(tile.name(), "2 drops Magic Blue + 1 drop Dead White");
    let colour = tile.colour.unwrap();
    assert!(paint_core::colour::delta_e(colour, lab(MIXED)) < 1.0);
    let distance = paint_core::colour::delta_e(mix.expected.unwrap(), colour);
    assert_eq!(mix.delta_e, Some(distance));
    assert_eq!(mix.fit, Some(Fit::Fits));
    assert!(tile.difference().is_some());
    let not_measured: Vec<_> = mix.not_measured.iter().map(|p| &*p.code).collect();
    assert_eq!(not_measured, [BLUE, WHITE]);
    assert!(p.file().is_none());
}

#[test]
fn paints_of_the_same_photo_count_for_the_expected_colour() {
    let p = palette();
    let alone = p.measure(vec![mix_tile(MIXED_AT, &MIX)]);
    let tiles = || {
        vec![
            mix_tile(MIXED_AT, &MIX),
            tile(BLUE_AT, BLUE),
            tile(WHITE_AT, WHITE),
        ]
    };
    let together = p.measure(tiles());
    assert_ne!(expected(&alone, 0), expected(&together, 0));
    let mix = together.tiles[0].mix.as_ref().unwrap();
    assert!(mix.not_measured.is_empty());

    // Saved, it is expected to be the same as before saving.
    let saved = p.save(tiles());
    assert_eq!((saved.saved.len(), saved.mixes.len()), (2, 1));
    let again = p.measure(tiles());
    assert_eq!(expected(&together, 0), expected(&again, 0));
    // Without its paints in the photo, their saved colours from it do not count either.
    let without = p.measure(vec![mix_tile(MIXED_AT, &MIX)]);
    assert_eq!(expected(&alone, 0), expected(&without, 0));
}

#[test]
fn a_mix_is_expected_to_be_what_other_photos_taught() {
    let p = palette();
    p.save(vec![mix_tile(MIXED_AT, &MIX)]);
    let other = Card::new()
        .patch(cell(0, 0), [192; 3])
        .patch(MIXED_AT, MIXED)
        .patch(cell(4, 4), [10, 200, 10]);
    let other = other.save(p.dir.path(), "other.png");
    let reference = vec![grey_reference(cell(0, 0), 192)];
    let request = request(&other, reference, vec![mix_tile(MIXED_AT, &MIX)]);
    let found = p.store.measure(&request).unwrap();
    assert!(found.tiles[0].mix.as_ref().unwrap().delta_e.unwrap() < 0.1);
}

#[test]
fn a_mix_that_no_strength_explains_is_pointed_out() {
    let p = palette();
    let found = p.measure(vec![mix_tile(cell(0, 4), &MIX)]);
    assert_eq!(found.tiles[0].mix.as_ref().unwrap().fit, Some(Fit::Alone));
}

#[test]
fn a_reference_can_be_in_a_measured_mix() {
    let p = palette();
    let reference = vec![paint_reference(WHITE_AT, WHITE)];
    let request = request(&p.photo, reference, vec![mix_tile(MIXED_AT, &MIX)]);
    let saved = p.store.save_photo(&request, None).unwrap();
    assert_eq!((saved.mixes.len(), saved.not_saved.len()), (1, 0));
}

/// A mixable paint without a colour, and another one of its range.
fn without_colour(store: &ShelfStore) -> (String, String) {
    let paints = store.paints().unwrap();
    let of_vallejo = || paints.iter().filter(|p| p.vendor == "Vallejo" && p.mixable);
    of_vallejo()
        .filter(|p| p.lab().is_none())
        .find_map(|p| {
            let other = of_vallejo().find(|o| o.lab().is_some() && o.mixes_with(p))?;
            Some((p.code.clone(), other.code.clone()))
        })
        .unwrap()
}

#[test]
fn a_paint_whose_only_colour_is_from_the_same_photo_can_be_in_a_mix() {
    let p = palette();
    let (unknown, other) = without_colour(&p.store);
    let mix = || mix_tile(MIXED_AT, &[(&unknown, 1), (&other, 1)]);
    let found = p.measure(vec![mix(), tile(BLUE_AT, BLUE)]);
    let refused = &found.tiles[0];
    assert_eq!(refused.outcome, Outcome::NotMeasured);
    let message = refused.message.as_ref().unwrap();
    let no_colour = |m: &TileProblem| matches!(m, TileProblem::Mix(MixProblem::NoColour(_)));
    assert!(no_colour(message), "{message}");

    let both = || vec![mix(), tile(BLUE_AT, &unknown)];
    assert_eq!(p.measure(both()).tiles[0].outcome, Outcome::Measured);
    assert_eq!(p.save(both()).mixes.len(), 1);
    // Its colour is known only from this photo, and is gone without the tile.
    let found = p.measure(vec![mix(), tile(BLUE_AT, BLUE)]);
    assert!(no_colour(found.tiles[0].message.as_ref().unwrap()));
}

#[test]
fn a_wrong_mix_is_refused_with_its_reason() {
    let p = palette();
    let good = || tile(BLUE_AT, BLUE);
    let refused = |mix: TileInput| {
        let found = p.measure(vec![mix, good()]);
        assert_eq!(found.tiles[0].outcome, Outcome::NotMeasured);
        assert!(found.tiles[0].mix.is_none());
        match found.tiles[0].message.clone() {
            Some(TileProblem::Mix(problem)) => problem,
            other => panic!("{other:?}"),
        }
    };
    let of = |parts: &[(&str, u8)]| refused(mix_tile(MIXED_AT, parts));
    assert_eq!(of(&[(BLUE, 1)]), MixProblem::Paints(1));
    let four = [(BLUE, 1), (WHITE, 1), ("72.005", 1), ("72.008", 1)];
    assert_eq!(of(&four), MixProblem::Paints(4));
    assert!(matches!(of(&[(BLUE, 1), (BLUE, 2)]), MixProblem::Twice(_)));
    assert_eq!(of(&[(BLUE, 6), (WHITE, 1)]), MixProblem::Drops);
    assert_eq!(of(&[(BLUE, 0), (WHITE, 1)]), MixProblem::Drops);
    let model_colour = of(&[(BLUE, 1), ("70.951", 1)]);
    assert!(
        matches!(model_colour, MixProblem::Series(_)),
        "{model_colour}"
    );
    let metallic = of(&[(BLUE, 1), ("72.052", 1)]);
    assert!(matches!(metallic, MixProblem::NotMixable { .. }));
    let mut half = mix_tile(MIXED_AT, &MIX);
    half.mix[0].drops = 1.5;
    assert_eq!(refused(half), MixProblem::Drops);
    let mut both = mix_tile(MIXED_AT, &MIX);
    both.paint = Some(vallejo(BLUE));
    assert_eq!(refused(both), MixProblem::PaintToo);
}

#[test]
fn a_mix_with_an_unknown_paint_is_not_settled() {
    let p = palette();
    let found = p.measure(vec![mix_tile(MIXED_AT, &[(BLUE, 2), ("99.999", 1)])]);
    let tile = &found.tiles[0];
    assert_eq!(tile.outcome, Outcome::Unsure);
    assert!(tile.colour.is_some() && tile.mix.is_none());
    assert!(matches!(tile.message, Some(TileProblem::NoMatch(_))));
    assert!(tile.name().contains("99.999"), "{}", tile.name());
}

#[test]
fn mixes_say_nothing_about_the_reference() {
    let p = palette();
    let tiles = ["72.005", "72.008", "72.023", "72.096", "72.098"]
        .map(|code| mix_tile(MIXED_AT, &[(code, 1), (WHITE, 1)]));
    let found = p.measure(tiles.to_vec());
    let is_drift = |w: &MeasureWarning| matches!(w, MeasureWarning::Drift { .. });
    assert!(!found.warnings.iter().any(is_drift));
}

#[test]
fn a_saved_mix_teaches_and_says_which_paints() {
    let p = palette();
    let saved = p.save(vec![mix_tile(MIXED_AT, &MIX)]);
    assert!(saved.before.is_none() && saved.saved.is_empty());
    assert_eq!(saved.also_changed, 0);
    let mut learned: Vec<_> = saved.learned.iter().map(|c| &*c.after.code).collect();
    learned.sort_unstable();
    assert_eq!(learned, [WHITE, BLUE]);
    assert!(paint(&p.store, BLUE).learned.is_some());
    // Saved again, nothing is new.
    let again = p.save(vec![mix_tile(MIXED_AT, &MIX)]);
    assert!(again.learned.is_empty() && again.before.is_some());
    // And without the mix, it is forgotten.
    let without = p.save(vec![tile(BLUE_AT, BLUE)]);
    assert_eq!((without.learned.len(), without.mixes.len()), (2, 0));
}

#[test]
fn saving_a_new_photo_can_be_undone() {
    let p = palette();
    let saved = p.save(vec![mix_tile(MIXED_AT, &MIX), tile(BLUE_AT, BLUE)]);
    let changed = p.store.undo_saving(&saved.saving()).unwrap();
    assert_eq!(changed.len(), 1);
    assert!(p.store.swatches().unwrap().photos.is_empty());
    assert!(paint(&p.store, BLUE).learned.is_none());
    assert!(p.store.undo_saving(&saved.saving()).is_err());
}

#[test]
fn saving_a_photo_again_can_be_undone() {
    let p = palette();
    p.save(vec![mix_tile(MIXED_AT, &MIX), tile(BLUE_AT, BLUE)]);
    let other = Card::new().patch(cell(0, 0), [192; 3]);
    let other = other
        .patch(cell(2, 2), [90, 20, 20])
        .save(p.dir.path(), "other.png");
    let reference = vec![grey_reference(cell(0, 0), 192)];
    let request = request(&other, reference, vec![tile(cell(2, 2), "72.008")]);
    p.store.save_photo(&request, None).unwrap();
    let before = p.file();

    let saved = p.save(vec![mix_tile(MIXED_AT, &[(BLUE, 1), (WHITE, 1)])]);
    assert_ne!(p.file(), before);
    p.store.undo_saving(&saved.saving()).unwrap();
    assert_eq!(p.file(), before);
}

#[test]
fn a_photo_that_changed_since_is_not_undone() {
    let p = palette();
    let first = p.save(vec![mix_tile(MIXED_AT, &MIX)]);
    p.save(vec![mix_tile(MIXED_AT, &[(BLUE, 1), (WHITE, 1)])]);
    let before = p.file();
    let problem = p.store.undo_saving(&first.saving()).unwrap_err();
    assert!(problem.to_string().contains("palette.png"), "{problem}");
    assert_eq!(p.file(), before);
}
