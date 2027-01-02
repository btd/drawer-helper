mod common;

use std::{fs, path::Path};

use common::*;
use paint_core::{
    catalogue::{ColourUsed, PaintRef},
    colour::{Colour, Lab, delta_e},
    measure::Outcome,
    shelf::{PaintChange, ShelfStore},
    swatches::Swatches,
};
use serde_json::{Value, json};

const PRIMER: &str = "74.601";

fn read(content: &str) -> Result<Swatches, String> {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("swatches.json"), content).unwrap();
    store_in(dir.path()).swatches().map_err(|e| e.to_string())
}

fn id(n: u32) -> String {
    format!("{n:064x}")
}

/// A saved photo under even light, so the uncorrected values are the colours.
fn saved(n: u32, references: Value, readings: &[(&str, [f64; 3])]) -> Value {
    let readings: Vec<_> = readings
        .iter()
        .map(|(code, raw)| json!({ "vendor": "Vallejo", "code": code, "area": cell(2, 2), "raw": raw }))
        .collect();
    json!({ "id": id(n), "file": format!("card-{n}.jpg"), "added": "2026-12-29",
        "references": references, "readings": readings })
}

fn grey_card() -> Value {
    json!([{ "colour": "#C0C0C0", "area": cell(0, 0), "raw": [192.0, 192.0, 192.0] }])
}

/// The primer as reference, with the photo value it had.
fn primer(value: f64) -> Value {
    json!([{ "paint": { "vendor": "Vallejo", "code": PRIMER }, "area": cell(0, 0), "raw": grey(value) }])
}

fn with_photos(photos: &[Value]) -> (tempfile::TempDir, ShelfStore) {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), photos);
    let store = store_in(dir.path());
    (dir, store)
}

fn write(dir: &Path, photos: &[Value]) {
    let file = json!({ "version": 1, "photos": photos });
    fs::write(dir.join("swatches.json"), file.to_string()).unwrap();
}

fn colour(store: &ShelfStore, code: &str) -> Lab {
    paint(store, code).lab().unwrap()
}

fn close(a: Lab, b: Lab) -> bool {
    delta_e(a, b) < 0.1
}

fn grey(value: f64) -> [f64; 3] {
    [value; 3]
}

fn set(store: &ShelfStore, code: &str, colour: Option<&str>) {
    let change = PaintChange {
        measured_colour: Some(colour.map(|c| Colour::Hex(c.into()))),
        ..Default::default()
    };
    store.update(&vallejo(code), change).unwrap();
}

// File format

#[test]
fn a_missing_file_has_no_photos() {
    let dir = tempfile::tempdir().unwrap();
    assert!(store_in(dir.path()).swatches().unwrap().photos.is_empty());
}

#[test]
fn reads_a_valid_file() {
    let photo = saved(
        1,
        json!([
            { "paint": { "vendor": "Vallejo", "code": PRIMER }, "area": cell(0, 0), "raw": [139.2, 140.1, 139.0] },
            { "colour": "#F0F0F0", "label": "paper", "estimated": true, "area": cell(1, 0), "raw": [160, 160.5, 158.9] }
        ]),
        &[("72.021", [16.1, 80.3, 104.2])],
    );
    let swatches = read(&json!({ "version": 1, "photos": [photo] }).to_string()).unwrap();
    assert_eq!(swatches.photos[0].references.len(), 2);
    assert_eq!(swatches.photos[0].readings[0].raw, [16.1, 80.3, 104.2]);
}

#[test]
fn names_the_file_the_photo_and_the_entry() {
    for (content, problem) in [
        ("{", "EOF"),
        ("[]", "object"),
        (r#"{"photos": []}"#, "version"),
        (r#"{"version": 2, "photos": []}"#, "version is 2"),
        (r#"{"version": 1}"#, "photos"),
        (r#"{"version": 1, "photos": [], "x": 1}"#, "unknown field x"),
    ] {
        let message = read(content).unwrap_err();
        assert!(
            message.contains("swatches.json") && message.contains(problem),
            "{message}"
        );
    }
    let good = saved(1, grey_card(), &[("72.021", grey(100.0))]);
    type Edit = fn(&mut Value);
    let cases: [(&str, Edit); 26] = [
        ("photo 1", |p| p["x"] = json!(1)),
        ("id", |p| p["id"] = json!("abc")),
        ("id", |p| p["id"] = json!("A".repeat(64))),
        ("file", |p| p["file"] = json!("")),
        ("file", |p| p["file"] = json!("a/b.jpg")),
        ("added", |p| p["added"] = json!("29.12.2026")),
        ("added", |p| p["added"] = json!("2026-13-29")),
        ("references", |p| p["references"] = json!([])),
        ("readings", |p| p["readings"] = json!([])),
        ("reference 1", |p| p["references"][0]["x"] = json!(1)),
        ("reference 1", |p| {
            p["references"][0]["paint"] = json!({ "vendor": "Vallejo", "code": PRIMER })
        }),
        ("reference 1", |p| {
            p["references"][0].as_object_mut().unwrap().remove("colour");
        }),
        ("reference 1", |p| {
            p["references"][0]["colour"] = json!("grey")
        }),
        ("reference 1", |p| {
            p["references"][0]["area"] = json!([0.5, 0.1, 0.4, 0.2])
        }),
        ("reference 1", |p| p["references"][0]["raw"] = json!([1, 2])),
        ("reference 1", |p| {
            p["references"][0]["raw"] = json!([1, 2, 256])
        }),
        ("label", |p| {
            p["references"] = json!([{ "paint": { "vendor": "Vallejo", "code": PRIMER },
            "label": "x", "area": cell(0, 0), "raw": [100, 100, 100] }])
        }),
        ("estimated", |p| {
            p["references"] = json!([{ "paint": { "vendor": "Vallejo", "code": PRIMER },
            "estimated": true, "area": cell(0, 0), "raw": [100, 100, 100] }])
        }),
        ("99.999", |p| {
            p["references"] = json!([{ "paint": { "vendor": "Vallejo", "code": "99.999" },
            "area": cell(0, 0), "raw": [100, 100, 100] }])
        }),
        ("reading 1", |p| p["readings"][0]["x"] = json!(1)),
        ("reading 1", |p| p["readings"][0]["code"] = json!("99.999")),
        ("reading 1", |p| {
            p["readings"][0]["area"] = json!([0, 0, 2, 1])
        }),
        ("reading 1", |p| p["readings"][0]["raw"] = json!([-1, 0, 0])),
        ("reading 1", |p| {
            p["readings"][0].as_object_mut().unwrap().remove("raw");
        }),
        ("reading 1", |p| {
            p["readings"][0].as_object_mut().unwrap().remove("vendor");
        }),
        ("reading 1", |p| {
            p["references"] = json!([{ "paint": { "vendor": "Vallejo", "code": "72.021" },
                "area": cell(0, 0), "raw": [100, 100, 100] }]);
        }),
    ];
    for (problem, edit) in cases {
        let mut photo = good.clone();
        edit(&mut photo);
        let message = read(&json!({ "version": 1, "photos": [photo] }).to_string()).unwrap_err();
        for part in ["swatches.json", "photo 1", problem] {
            assert!(message.contains(part), "{part}: {message}");
        }
    }
    let twice = json!({ "version": 1, "photos": [good, good] }).to_string();
    assert!(read(&twice).unwrap_err().contains("photo 2"));
}

// Saving one photo

struct Shot {
    dir: tempfile::TempDir,
    store: ShelfStore,
    photo: std::path::PathBuf,
}

/// A card with grey at (0, 0), blue at (2, 2) and red at (3, 2).
fn shot() -> Shot {
    let dir = tempfile::tempdir().unwrap();
    let photo = Card::new()
        .patch(cell(0, 0), [192; 3])
        .patch(cell(2, 2), [30, 90, 160])
        .patch(cell(3, 2), [200, 30, 40])
        .save(dir.path(), "card.png");
    let store = store_in(dir.path());
    Shot { dir, store, photo }
}

fn grey_at() -> Vec<paint_core::measure::ReferenceInput> {
    vec![grey_reference(cell(0, 0), 192)]
}

#[test]
fn a_saved_photo_gives_paints_their_colour() {
    let s = shot();
    let before = paint(&s.store, "72.021");
    let request = request(&s.photo, grey_at(), vec![tile(cell(2, 2), "72.021")]);
    s.store.measure(&request).unwrap();
    assert!(!s.dir.path().join("swatches.json").exists());

    let result = s.store.save_photo(&request, None).unwrap();
    assert_eq!(result.saved[0].before, before);
    let after = paint(&s.store, "72.021");
    assert_eq!(result.saved[0].after, after);
    assert!(close(after.lab().unwrap(), lab([30, 90, 160])));
    assert_eq!(
        (after.colour_used, after.photos),
        (Some(ColourUsed::Photo), 1)
    );
    assert_eq!(
        (after.owned, &after.chart_colour),
        (false, &before.chart_colour)
    );
    assert!(!s.dir.path().join("shelf.json").exists());

    let photo = &s.store.swatches().unwrap().photos[0];
    assert_eq!((photo.file.as_str(), photo.id.len()), ("card.png", 64));
    assert_eq!(photo.readings[0].raw, [30.0, 90.0, 160.0]);
}

#[test]
fn saving_a_photo_again_replaces_everything_from_it() {
    let s = shot();
    let save = |codes: [&str; 2]| {
        let tiles = vec![tile(cell(2, 2), codes[0]), tile(cell(3, 2), codes[1])];
        let saved = s.store.swatches().unwrap();
        let revision = saved.photos.first().map(|p| p.revision());
        s.store
            .save_photo(&request(&s.photo, grey_at(), tiles), revision.as_deref())
            .unwrap()
    };
    save(["72.021", "72.008"]);
    assert!(save(["72.021", "72.008"]).removed.is_empty());
    assert_eq!(paint(&s.store, "72.021").photos, 1);

    let result = save(["72.023", "72.008"]);
    let removed: Vec<_> = result.removed.iter().map(|p| p.code.as_str()).collect();
    assert_eq!(removed, ["72.021"]);
    assert_eq!(
        paint(&s.store, "72.021").colour_used,
        Some(ColourUsed::Chart)
    );
    assert!(close(colour(&s.store, "72.023"), lab([30, 90, 160])));
    assert_eq!(s.store.swatches().unwrap().photos.len(), 1);
}

#[test]
fn a_tile_of_the_reference_paint_is_refused() {
    let s = shot();
    let tiles = vec![tile(cell(2, 2), PRIMER), tile(cell(3, 2), "72.008")];
    let request = request(&s.photo, vec![paint_reference(cell(0, 0), PRIMER)], tiles);
    let result = s.store.save_photo(&request, None).unwrap();
    assert_eq!(result.saved.len(), 1);
    assert_eq!(result.not_saved[0].outcome, Outcome::NotMeasured);
    assert!(
        result.not_saved[0]
            .message
            .as_ref()
            .unwrap()
            .to_string()
            .contains("reference")
    );
}

#[test]
fn unsettled_tiles_are_not_saved() {
    let s = shot();
    let mut nameless = tile(cell(3, 2), "72.008");
    nameless.paint = None;
    nameless.label = Some("smudged".into());
    let mut black = tile(cell(3, 2), "");
    black.paint = Some(PaintRef {
        name: Some("Black".into()),
        ..Default::default()
    });
    let unknown = tile(cell(3, 2), "99.999");
    let tiles = vec![nameless, black, unknown];
    let all = request(&s.photo, grey_at(), tiles.clone());
    let measured = s.store.measure(&all).unwrap();
    assert!(
        measured
            .tiles
            .iter()
            .all(|t| t.outcome == Outcome::Unsure && t.colour.is_some())
    );
    assert!(measured.tiles[1].matches.len() > 1);
    assert!(
        measured.tiles[2]
            .message
            .as_ref()
            .unwrap()
            .to_string()
            .contains("shelf_add")
    );
    assert!(s.store.save_photo(&all, None).is_err());
    assert!(!s.dir.path().join("swatches.json").exists());

    let mut some = tiles;
    some.push(tile(cell(2, 2), "72.021"));
    let result = s
        .store
        .save_photo(&request(&s.photo, grey_at(), some), None)
        .unwrap();
    assert_eq!((result.saved.len(), result.not_saved.len()), (1, 3));
}

#[test]
fn two_tiles_of_one_paint_are_averaged() {
    let (_dir, store) = with_photos(&[
        saved(
            1,
            grey_card(),
            &[("72.021", grey(100.0)), ("72.021", grey(120.0))],
        ),
        saved(2, grey_card(), &[("72.021", grey(200.0))]),
    ]);
    let average =
        |a: Lab, b: Lab| Lab::new((a.l + b.l) / 2.0, (a.a + b.a) / 2.0, (a.b + b.b) / 2.0);
    let first = average(lab([100; 3]), lab([120; 3]));
    assert!(close(
        colour(&store, "72.021"),
        average(first, lab([200; 3]))
    ));
    assert_eq!(paint(&store, "72.021").photos, 2);
}

#[test]
fn a_colour_given_by_hand_wins_until_it_is_removed() {
    let (_dir, store) = with_photos(&[saved(1, grey_card(), &[("72.021", grey(100.0))])]);
    set(&store, "72.021", Some("#1F4E9A"));
    let by_hand = paint(&store, "72.021");
    assert_eq!(
        (by_hand.colour_used, by_hand.photos),
        (Some(ColourUsed::Measured), 1)
    );
    assert_eq!(by_hand.measured_colour, Some(Colour::Hex("#1F4E9A".into())));
    set(&store, "72.021", None);
    assert_eq!(paint(&store, "72.021").colour_used, Some(ColourUsed::Photo));
}

#[cfg(unix)]
#[test]
fn a_failed_save_leaves_both_files_intact() {
    use std::os::unix::fs::PermissionsExt;
    let s = shot();
    set(&s.store, "72.001", Some("#FFFFFF"));
    let save = |code, revision: Option<&str>| {
        let request = request(&s.photo, grey_at(), vec![tile(cell(2, 2), code)]);
        s.store.save_photo(&request, revision)
    };
    let first = save("72.021", None).unwrap().revision;
    let files = || ["shelf.json", "swatches.json"].map(|f| fs::read(s.dir.path().join(f)).unwrap());
    let before = files();
    let allow = |mode| fs::set_permissions(s.dir.path(), fs::Permissions::from_mode(mode)).unwrap();
    allow(0o500);
    let result = save("72.023", Some(&first));
    allow(0o700);
    let message = result.unwrap_err().to_string();
    assert!(
        message.contains("swatches.json") && message.contains("intact"),
        "{message}"
    );
    assert_eq!(files(), before);
}

#[test]
fn simultaneous_saves_all_survive() {
    let s = shot();
    let photos: Vec<_> = (0..6u8)
        .map(|n| {
            Card::new()
                .patch(cell(0, 0), [192; 3])
                .patch(cell(2, 2), [n * 20 + 40; 3])
                .save(s.dir.path(), &format!("{n}.png"))
        })
        .collect();
    std::thread::scope(|scope| {
        for photo in &photos {
            scope.spawn(|| {
                let tiles = vec![tile(cell(2, 2), "72.021")];
                s.store
                    .save_photo(&request(photo, grey_at(), tiles), None)
                    .unwrap();
            });
        }
    });
    assert_eq!(paint(&s.store, "72.021").photos, 6);
}

// Several photos

#[test]
fn one_wrong_reading_has_little_effect() {
    let truth = lab([60, 110, 150]);
    let off = |goal: f64, step: [f64; 3]| {
        let at = |n: f64| [60.0 + step[0] * n, 110.0 + step[1] * n, 150.0 + step[2] * n];
        let raw = (0..2000).map(|n| at(f64::from(n) * 0.05)).find(|raw| {
            let rgb = raw.map(|v| v / 255.0);
            let colour: Lab = palette::FromColor::from_color(
                palette::Srgb::new(rgb[0], rgb[1], rgb[2]).into_linear(),
            );
            delta_e(colour, truth) >= goal
        });
        raw.unwrap().map(|v| (v * 10.0).round() / 10.0)
    };
    let readings = [
        off(1.9, [1.0, 0.2, 0.0]),
        off(1.9, [0.0, 0.3, -1.0]),
        off(20.0, [1.0, 0.0, -0.5]),
    ];
    let photos: Vec<_> = readings
        .iter()
        .enumerate()
        .map(|(n, raw)| saved(n as u32, grey_card(), &[("72.021", *raw)]))
        .collect();
    let (_dir, store) = with_photos(&photos);
    let error = delta_e(colour(&store, "72.021"), truth);
    assert!(error <= 3.0, "{error}");
    let odd: Vec<_> = store.readings().unwrap()[0]
        .readings
        .iter()
        .map(|r| r.odd)
        .collect();
    assert_eq!(odd, [false, false, true]);
}

#[test]
fn takes_the_median_in_any_order() {
    let values = [90.0, 130.0, 100.0, 200.0];
    let expected = |values: &[f64]| {
        let mut l: Vec<_> = values.iter().map(|v| lab([*v as u8; 3]).l).collect();
        l.sort_by(f64::total_cmp);
        (l[(l.len() - 1) / 2] + l[l.len() / 2]) / 2.0
    };
    for count in 1..=4 {
        let mut photos: Vec<_> = values[..count]
            .iter()
            .enumerate()
            .map(|(n, v)| saved(n as u32, grey_card(), &[("72.021", grey(*v))]))
            .collect();
        let (_a, one) = with_photos(&photos);
        photos.reverse();
        let (_b, other) = with_photos(&photos);
        assert_eq!(paint(&one, "72.021"), paint(&other, "72.021"));
        assert!((colour(&one, "72.021").l - expected(&values[..count])).abs() < 0.1);
        assert_eq!(paint(&one, "72.021").photos, count);
    }
}

#[test]
fn readings_beyond_the_limit_are_odd() {
    let usual = lab([100; 3]);
    let limit = (101..255u8)
        .find(|v| delta_e(usual, lab([*v; 3])) > 10.0)
        .unwrap();
    for (value, odd) in [(limit - 1, false), (limit, true)] {
        let photos = [100, 100, value].map(f64::from);
        let photos: Vec<_> = photos
            .iter()
            .enumerate()
            .map(|(n, v)| saved(n as u32, grey_card(), &[("72.021", grey(*v))]))
            .collect();
        let (_dir, store) = with_photos(&photos);
        let paint = &store.readings().unwrap()[0];
        assert_eq!(paint.readings[2].odd, odd);
        assert!((paint.spread.unwrap() - delta_e(usual, lab([value; 3]))).abs() < 0.1);
    }
}

// Removing

#[test]
fn removing_a_photo_leaves_no_trace() {
    let first = saved(
        1,
        grey_card(),
        &[("72.021", grey(100.0)), ("72.008", grey(50.0))],
    );
    let second = saved(
        2,
        grey_card(),
        &[("72.021", grey(140.0)), ("72.023", grey(60.0))],
    );
    let (_a, both) = with_photos(&[first.clone(), second]);
    let (_b, only) = with_photos(&[first]);
    let changed = both.remove_readings(&id(2), None).unwrap().changed;
    let codes: Vec<_> = changed.iter().map(|c| c.after.code.as_str()).collect();
    assert_eq!(codes, ["72.021", "72.023"]);
    assert_eq!(both.paints().unwrap(), only.paints().unwrap());
}

#[test]
fn removes_one_reading_and_then_the_empty_photo() {
    let photo = saved(
        1,
        grey_card(),
        &[
            ("72.021", grey(100.0)),
            ("72.021", grey(110.0)),
            ("72.008", grey(50.0)),
        ],
    );
    let (_dir, store) = with_photos(&[photo]);
    store
        .remove_readings("000", Some(&vallejo("72.021")))
        .unwrap();
    assert_eq!(paint(&store, "72.021").colour_used, Some(ColourUsed::Chart));
    assert_eq!(paint(&store, "72.008").photos, 1);
    store
        .remove_readings("card-1.jpg", Some(&vallejo("72.008")))
        .unwrap();
    assert!(store.swatches().unwrap().photos.is_empty());
    let message = store
        .remove_readings("card-1.jpg", None)
        .unwrap_err()
        .to_string();
    assert!(message.contains("card-1.jpg"), "{message}");
}

// References that change

#[test]
fn a_lighter_reference_makes_its_paints_lighter() {
    let (_dir, store) = with_photos(&[
        saved(
            1,
            primer(150.0),
            &[("72.021", grey(80.0)), ("72.008", grey(60.0))],
        ),
        saved(2, grey_card(), &[("72.023", grey(80.0))]),
    ]);
    let before = colour(&store, "72.021");
    let change = PaintChange {
        measured_colour: Some(Some(Colour::Hex("#D8D8D8".into()))),
        ..Default::default()
    };
    let updated = store.update(&vallejo(PRIMER), change).unwrap();
    assert_eq!(updated.also_changed, 2);
    assert!(colour(&store, "72.021").l > before.l + 2.0);
}

#[test]
fn a_reference_measured_with_a_grey_card_is_used() {
    let (_dir, store) = with_photos(&[
        saved(1, primer(150.0), &[("72.021", grey(150.0))]),
        saved(2, grey_card(), &[(PRIMER, grey(120.0))]),
    ]);
    // The tile looks like the primer, so it has the primer's colour.
    assert!(close(colour(&store, "72.021"), lab([120; 3])));
    set(&store, PRIMER, Some("#909090"));
    assert!(close(colour(&store, "72.021"), lab([0x90; 3])));
}

#[test]
fn paints_that_are_each_others_reference_use_the_chart() {
    let other = "74.600";
    let photo = |n, reference: &str, reading: &str| {
        saved(
            n,
            json!([{ "paint": { "vendor": "Vallejo", "code": reference },
            "area": cell(0, 0), "raw": [150, 150, 150] }]),
            &[(reading, grey(150.0))],
        )
    };
    let (_dir, store) = with_photos(&[photo(1, PRIMER, other), photo(2, other, PRIMER)]);
    let chart = |code| paint(&store, code).chart_colour.unwrap().lab();
    assert!(close(colour(&store, other), chart(PRIMER)));
    assert!(close(colour(&store, PRIMER), chart(other)));
}

#[test]
fn readings_without_a_usable_reference_are_left_out() {
    let (dir, store) = with_photos(&[
        saved(1, primer(150.0), &[("72.021", grey(80.0))]),
        saved(2, grey_card(), &[("72.021", grey(100.0))]),
    ]);
    set(&store, PRIMER, Some("#C04040"));
    assert_eq!(paint(&store, "72.021").photos, 1);
    assert!(close(colour(&store, "72.021"), lab([100; 3])));
    let readings = &store.readings().unwrap()[0].readings;
    assert!(
        readings[0]
            .message
            .as_ref()
            .unwrap()
            .to_string()
            .contains("not neutral")
    );
    assert!(readings[0].colour.is_none() && readings[1].colour.is_some());

    // A paint of the user without a colour value.
    let shelf = json!({ "version": 1, "paints": [{ "vendor": "Mine", "code": "1", "owned": true,
        "details": { "name": "Grey", "product_type": "primer" } }] });
    fs::write(dir.path().join("shelf.json"), shelf.to_string()).unwrap();
    let reference = json!([{ "paint": { "vendor": "Mine", "code": "1" }, "area": cell(0, 0), "raw": [150, 150, 150] }]);
    write(
        dir.path(),
        &[saved(1, reference, &[("72.021", grey(80.0))])],
    );
    assert_eq!(paint(&store, "72.021").colour_used, Some(ColourUsed::Chart));
    let readings = &store.readings().unwrap()[0].readings;
    assert!(
        readings[0]
            .message
            .as_ref()
            .unwrap()
            .to_string()
            .contains("no colour")
    );
}

// Rough readings

fn guessed(value: f64) -> Value {
    json!([{ "colour": "#C0C0C0", "estimated": true, "area": cell(0, 0), "raw": grey(value) }])
}

fn rough_and_used(store: &ShelfStore, code: &str) -> Vec<(bool, bool)> {
    let all = store.readings().unwrap();
    let own = all.iter().find(|r| r.paint.code == code).unwrap();
    own.readings.iter().map(|r| (r.rough, r.used)).collect()
}

#[test]
fn an_estimated_reference_makes_a_colour_rough() {
    let (_dir, store) = with_photos(&[
        saved(1, guessed(192.0), &[("72.021", grey(100.0))]),
        saved(2, grey_card(), &[("72.008", grey(100.0))]),
    ]);
    assert!(paint(&store, "72.021").rough);
    assert!(close(colour(&store, "72.021"), lab([100; 3])));
    assert_eq!(rough_and_used(&store, "72.021"), [(true, true)]);
    assert!(!paint(&store, "72.008").rough && !paint(&store, "72.001").rough);
    set(&store, "72.021", Some("#1F4E9A"));
    assert!(!paint(&store, "72.021").rough);
}

#[test]
fn one_estimated_reference_among_others_is_enough() {
    let mut both = grey_card().as_array().unwrap().clone();
    both.extend(guessed(192.0).as_array().unwrap().clone());
    let (_dir, store) = with_photos(&[saved(1, json!(both), &[("72.021", grey(100.0))])]);
    assert!(paint(&store, "72.021").rough);
}

#[test]
fn a_reference_known_only_roughly_passes_it_on() {
    let on_primer = saved(2, primer(150.0), &[("72.021", grey(100.0))]);
    let rough_primer = saved(1, guessed(192.0), &[(PRIMER, grey(150.0))]);
    let (_a, chart) = with_photos(std::slice::from_ref(&on_primer));
    assert!(!paint(&chart, "72.021").rough);
    let (_b, rough) = with_photos(&[rough_primer.clone(), on_primer.clone()]);
    assert!(paint(&rough, "72.021").rough);
    let good_primer = saved(3, grey_card(), &[(PRIMER, grey(150.0))]);
    let (_c, good) = with_photos(&[rough_primer, on_primer, good_primer]);
    assert!(!paint(&good, "72.021").rough && !paint(&good, PRIMER).rough);
}

#[test]
fn rough_readings_count_only_without_better_ones() {
    let (_dir, store) = with_photos(&[
        saved(1, guessed(192.0), &[("72.021", grey(40.0))]),
        saved(2, guessed(192.0), &[("72.021", grey(60.0))]),
        saved(3, grey_card(), &[("72.021", grey(200.0))]),
    ]);
    assert!(close(colour(&store, "72.021"), lab([200; 3])));
    assert_eq!(
        rough_and_used(&store, "72.021"),
        [(true, false), (true, false), (false, true)]
    );
    let readings = store.readings().unwrap().remove(0);
    assert_eq!(readings.spread, Some(0.0));
    assert!(readings.readings.iter().all(|r| !r.odd));
    let own = paint(&store, "72.021");
    assert_eq!((own.photos, own.rough), (1, false));

    store.remove_readings("card-3.jpg", None).unwrap();
    let own = paint(&store, "72.021");
    assert_eq!((own.photos, own.rough), (2, true));
    let (a, b) = (lab([40; 3]), lab([60; 3]));
    assert!((own.lab().unwrap().l - (a.l + b.l) / 2.0).abs() < 0.1);
}

#[test]
fn photos_that_refer_to_each_other_end() {
    let on = |code: &str| json!([{ "paint": { "vendor": "Vallejo", "code": code }, "area": cell(0, 0), "raw": grey(150.0) }]);
    let (_dir, store) = with_photos(&[
        saved(1, on(PRIMER), &[("70.992", grey(150.0))]),
        saved(2, on("70.992"), &[(PRIMER, grey(150.0))]),
    ]);
    assert!(!paint(&store, PRIMER).rough);
    assert!(!paint(&store, "70.992").rough);
}

// Taking a removal back

fn file(store: &ShelfStore, dir: &tempfile::TempDir) -> String {
    store.swatches().unwrap();
    fs::read_to_string(dir.path().join("swatches.json")).unwrap()
}

/// Three photos in the form in which the store writes them.
fn three_photos() -> (tempfile::TempDir, ShelfStore) {
    let two = [("72.021", grey(100.0)), ("72.008", grey(50.0))];
    let mixed = [
        ("72.021", grey(100.0)),
        ("72.008", grey(50.0)),
        ("72.021", grey(110.0)),
        ("72.023", grey(70.0)),
    ];
    let photos = [
        saved(1, grey_card(), &two),
        saved(2, grey_card(), &mixed),
        saved(3, grey_card(), &two),
        saved(4, grey_card(), &two[..1]),
    ];
    let (dir, store) = with_photos(&photos);
    store.remove_readings(&id(4), None).unwrap();
    (dir, store)
}

#[test]
fn a_removal_can_be_taken_back_exactly() {
    let (dir, store) = three_photos();
    let before = file(&store, &dir);
    let paints = store.paints().unwrap();
    let removals: [&[Option<&str>]; 3] = [
        &[Some("72.021")],
        &[None],
        &[Some("72.021"), Some("72.008"), Some("72.023")],
    ];
    for codes in removals {
        let remove = |code: &Option<&str>| {
            let paint = code.map(vallejo);
            store.remove_readings(&id(2), paint.as_ref()).unwrap()
        };
        let removed: Vec<_> = codes.iter().map(remove).collect();
        assert_ne!(file(&store, &dir), before);
        for one in removed.iter().rev() {
            let text = serde_json::to_string(&one.removed).unwrap();
            let sent = serde_json::from_str(&text).unwrap();
            let restored = store.restore_readings(&sent).unwrap();
            assert!(restored.not_restored.is_empty());
            assert_eq!(restored.changed.len(), one.changed.len());
        }
        assert_eq!(file(&store, &dir), before);
        assert_eq!(store.paints().unwrap(), paints);

        let again = store.restore_readings(&removed[0].removed).unwrap();
        assert!(again.changed.is_empty() && again.not_restored.is_empty());
        assert_eq!(file(&store, &dir), before);
    }
}

#[test]
fn a_newer_reading_is_not_replaced_by_a_removed_one() {
    let (dir, store) = three_photos();
    let removed = store.remove_readings(&id(2), None).unwrap().removed;
    let newer = saved(2, grey_card(), &[("72.021", grey(140.0))]);
    write(dir.path(), &[newer]);
    let restored = store.restore_readings(&removed).unwrap();
    let left: Vec<_> = restored
        .not_restored
        .iter()
        .map(|p| p.code.as_str())
        .collect();
    assert_eq!(left, ["72.021"]);
    let photo = &store.swatches().unwrap().photos[0];
    let own: Vec<_> = photo
        .readings
        .iter()
        .map(|r| (r.code.as_str(), r.raw[0]))
        .collect();
    assert_eq!(own.len(), 3);
    assert!(own.contains(&("72.021", 140.0)) && own.contains(&("72.023", 70.0)));

    let as_reference = json!([{ "paint": { "vendor": "Vallejo", "code": "72.008" },
        "area": cell(0, 0), "raw": grey(190.0) }]);
    write(
        dir.path(),
        &[saved(2, as_reference, &[("72.023", grey(70.0))])],
    );
    let restored = store.restore_readings(&removed).unwrap();
    let left: Vec<_> = restored
        .not_restored
        .iter()
        .map(|p| p.code.as_str())
        .collect();
    assert_eq!(left, ["72.008"]);
    store.swatches().unwrap();
}

#[test]
fn a_removal_of_an_unknown_paint_is_not_taken_back() {
    let (dir, store) = three_photos();
    let mut removed = store.remove_readings(&id(2), None).unwrap().removed;
    let before = file(&store, &dir);
    removed.readings[1].code = "99.999".into();
    let message = store.restore_readings(&removed).unwrap_err().to_string();
    assert!(message.contains("99.999") && message.contains("shelf_add"));
    assert_eq!(file(&store, &dir), before);
}

// Saving only what was seen

#[test]
fn a_saved_photo_is_replaced_only_with_its_current_revision() {
    let s = shot();
    let save = |code: &str, revision: Option<&str>| {
        let request = request(&s.photo, grey_at(), vec![tile(cell(2, 2), code)]);
        s.store.save_photo(&request, revision)
    };
    assert!(save("72.021", Some("0123456789ab")).is_err());
    let first = save("72.021", None).unwrap().revision;
    let before = file(&s.store, &s.dir);
    let request = request(&s.photo, grey_at(), vec![tile(cell(2, 2), "72.021")]);
    let seen = s.store.measure(&request).unwrap().revision;
    assert_eq!(seen.as_ref(), Some(&first));
    for revision in [None, Some("0123456789ab")] {
        let message = save("72.023", revision).unwrap_err().to_string();
        assert!(message.contains("card.png") && message.contains("swatch_list"));
        assert_eq!(file(&s.store, &s.dir), before);
    }
    let second = save("72.023", Some(&first)).unwrap().revision;
    assert_ne!(second, first);
    assert!(save("72.021", Some(&first)).is_err());
    s.store.remove_readings("card.png", None).unwrap();
    assert!(save("72.021", Some(&second)).is_err());
    save("72.021", None).unwrap();
}

#[test]
fn a_paint_of_another_maker_is_measured_the_same_way() {
    let s = shot();
    let mut wanted = tile(cell(2, 2), "WP3003");
    wanted.paint.as_mut().unwrap().vendor = Some("The Army Painter".into());
    let request = request(&s.photo, grey_at(), vec![wanted]);
    let result = s.store.save_photo(&request, None).unwrap();
    assert_eq!(result.saved[0].after.name, "Uniform Grey");
    let after = paint(&s.store, "WP3003");
    assert!(close(after.lab().unwrap(), lab([30, 90, 160])));
    assert_eq!(after.colour_used, Some(ColourUsed::Photo));
}

#[test]
fn a_paint_with_an_estimate_is_no_reference_until_it_is_measured() {
    let s = shot();
    let of = |reference| request(&s.photo, vec![reference], vec![tile(cell(2, 2), "72.021")]);
    let silver = of(paint_reference(cell(0, 0), "72.052"));
    let error = s.store.measure(&silver).unwrap_err().to_string();
    let unknown = of(paint_reference(cell(0, 0), GLOSS_VARNISH));
    let same = s.store.measure(&unknown).unwrap_err().to_string();
    let reason = |text: &str| text.split_once(" has ").map(|(_, why)| why.to_owned());
    assert_eq!(reason(&error), reason(&same), "{error} / {same}");
    set(&s.store, "72.052", Some("#A0A0A0"));
    s.store.measure(&silver).unwrap();
}

#[test]
fn a_photo_of_a_metallic_replaces_its_estimate() {
    let s = shot();
    let request = request(&s.photo, grey_at(), vec![tile(cell(3, 2), "72.056")]);
    let result = s.store.save_photo(&request, None).unwrap();
    assert_eq!(
        result.saved[0].before.colour_used,
        Some(ColourUsed::Estimated)
    );
    let gold = paint(&s.store, "72.056");
    assert_eq!(gold.colour_used, Some(ColourUsed::Photo));
    assert!(close(gold.lab().unwrap(), lab([200, 30, 40])));
    assert!(gold.estimated_colour.is_some());
}

// Mixes

fn mixed(parts: &[(&str, u8)], raw: [f64; 3]) -> Value {
    let paints: Vec<_> = parts
        .iter()
        .map(|(code, drops)| json!({ "vendor": "Vallejo", "code": code, "drops": drops }))
        .collect();
    json!({ "paints": paints, "area": cell(3, 2), "raw": raw })
}

fn with_mixes(mut photo: Value, mixes: &[Value]) -> Value {
    photo["mixes"] = json!(mixes);
    photo
}

/// A photo with a paint and two mixes.
fn mixed_photo(n: u32) -> Value {
    let photo = saved(n, grey_card(), &[("72.021", grey(100.0))]);
    let mixes = [
        mixed(&[("72.021", 2), ("72.001", 1)], [61.2, 88.4, 131.9]),
        mixed(&[("72.021", 1), ("72.001", 1), ("72.005", 4)], grey(70.0)),
    ];
    with_mixes(photo, &mixes)
}

#[test]
fn reads_mixes_beside_and_without_readings() {
    let only_mixes = with_mixes(
        saved(2, grey_card(), &[]),
        &[mixed(&[("72.021", 1), ("72.001", 1)], grey(90.0))],
    );
    let file = json!({ "version": 1, "photos": [mixed_photo(1), only_mixes] });
    let swatches = read(&file.to_string()).unwrap();
    let [first, second] = swatches.photos.as_slice() else {
        panic!("{swatches:?}")
    };
    assert_eq!((first.readings.len(), first.mixes.len()), (1, 2));
    assert_eq!((second.readings.len(), second.mixes.len()), (0, 1));
    let mix = &first.mixes[0];
    let parts: Vec<_> = mix.paints.iter().map(|p| (&*p.code, p.drops)).collect();
    assert_eq!(parts, [("72.021", 2), ("72.001", 1)]);
    assert_eq!(mix.raw, [61.2, 88.4, 131.9]);
}

#[test]
fn a_reference_can_be_in_a_mix() {
    let photo = with_mixes(
        saved(1, primer(140.0), &[]),
        &[mixed(&[(PRIMER, 1), ("72.021", 1)], grey(90.0))],
    );
    read(&json!({ "version": 1, "photos": [photo] }).to_string()).unwrap();
}

#[test]
fn names_the_mix_with_a_problem() {
    type Edit = fn(&mut Value);
    let cases: [(&str, Edit); 14] = [
        ("mixes", |p| p["mixes"] = json!("x")),
        ("readings", |p| {
            p["readings"] = json!([]);
            p["mixes"] = json!([]);
        }),
        ("mix 2", |p| p["mixes"][1]["x"] = json!(1)),
        ("mix 2", |p| p["mixes"][1]["paints"][0]["x"] = json!(1)),
        (
            "2 or 3 paints",
            |p| {
                p["mixes"][1]["paints"] =
                    json!([{ "vendor": "Vallejo", "code": "72.021", "drops": 1 }])
            },
        ),
        ("2 or 3 paints", |p| {
            let parts = [("72.021", 1), ("72.001", 1), ("72.005", 1), ("72.008", 1)];
            p["mixes"][1] = mixed(&parts, grey(70.0))
        }),
        ("twice", |p| {
            p["mixes"][1] = mixed(&[("72.021", 1), ("72021", 1)], grey(70.0))
        }),
        ("99.999", |p| {
            p["mixes"][1]["paints"][2]["code"] = json!("99.999")
        }),
        ("drop", |p| p["mixes"][1]["paints"][0]["drops"] = json!(0)),
        ("mix 2", |p| {
            p["mixes"][1]["paints"][0]["drops"] = json!(1.5)
        }),
        ("6 drops", |p| {
            p["mixes"][1]["paints"][0]["drops"] = json!(2)
        }),
        ("mix 2", |p| p["mixes"][1]["area"] = json!([0, 0, 2, 1])),
        ("mix 2", |p| p["mixes"][1]["raw"] = json!([-1, 0, 0])),
        ("mix 2", |p| {
            p["mixes"][1].as_object_mut().unwrap().remove("raw");
        }),
    ];
    for (problem, edit) in cases {
        let mut photo = mixed_photo(1);
        edit(&mut photo);
        let message = read(&json!({ "version": 1, "photos": [photo] }).to_string()).unwrap_err();
        for part in ["swatches.json", "photo 1", problem] {
            assert!(message.contains(part), "{part}: {message}");
        }
    }
}

#[test]
fn mixes_are_written_only_if_there_are_any() {
    let plain = saved(2, grey_card(), &[("72.008", grey(50.0))]);
    let (dir, store) = with_photos(&[mixed_photo(1), plain]);
    let read = store.swatches().unwrap();
    // Any edit writes the file anew.
    let removed = store.remove_readings("card-2.jpg", None).unwrap().removed;
    store.restore_readings(&removed).unwrap();
    assert_eq!(store.swatches().unwrap(), read);
    let text = file(&store, &dir);
    assert_eq!(text.matches("\"mixes\"").count(), 1, "{text}");
    let line = r#"        {"paints":[{"vendor":"Vallejo","code":"72.021","drops":2},{"vendor":"Vallejo","code":"72.001","drops":1}],"area":["#;
    assert!(text.contains(line), "{text}");

    let id = id(2);
    let plain = format!(
        r##"    {{
      "id": "{id}",
      "file": "card-2.jpg",
      "added": "2026-12-29",
      "references": [
        {{"colour":"#C0C0C0","area":[0.02,0.02,0.18,0.18],"raw":[192.0,192.0,192.0]}}
      ],
      "readings": [
        {{"vendor":"Vallejo","code":"72.008","area":[0.42000000000000004,0.42000000000000004,0.5800000000000001,0.5800000000000001],"raw":[50.0,50.0,50.0]}}
      ]
    }}
  ]
}}
"##
    );
    assert!(text.ends_with(&plain), "{text}");

    let without = Value::to_string(&json!(read.photos[1]));
    assert!(!without.contains("mixes") && !json!(removed).to_string().contains("mixes"));
}

#[test]
fn the_revision_changes_with_a_mix() {
    let (_dir, store) = with_photos(&[mixed_photo(1)]);
    let photo = store.swatches().unwrap().photos.remove(0);
    let mut other = photo.clone();
    other.mixes[1].paints[0].drops = 2;
    assert_ne!(photo.revision(), other.revision());
}

#[test]
fn a_photo_with_mixes_can_be_put_back_exactly() {
    let (dir, store) = with_photos(&[mixed_photo(1), mixed_photo(2)]);
    // Any edit writes the file in its own form.
    let removed = store.remove_readings("card-2.jpg", None).unwrap().removed;
    let places: Vec<_> = removed.mixes.iter().map(|m| m.place).collect();
    assert_eq!(places, [0, 1]);
    store.restore_readings(&removed).unwrap();
    let before = file(&store, &dir);

    let whole = store.remove_readings("card-1.jpg", None).unwrap();
    store.restore_readings(&whole.removed).unwrap();
    assert_eq!(file(&store, &dir), before);

    // Without its only paint the photo stays for its mixes.
    let paint = store
        .remove_readings("card-1.jpg", Some(&vallejo("72.021")))
        .unwrap();
    assert!(paint.removed.mixes.is_empty());
    assert_eq!(store.swatches().unwrap().photos[0].mixes.len(), 2);
    store.restore_readings(&paint.removed).unwrap();
    assert_eq!(file(&store, &dir), before);

    // The photo was saved again by now, with the first mix in other words and without the second.
    let again = with_mixes(
        saved(1, grey_card(), &[("72.008", grey(50.0))]),
        &[mixed(&[("72.001", 2), ("72.021", 4)], grey(33.0))],
    );
    write(dir.path(), &[again]);
    let restored = store.restore_readings(&whole.removed).unwrap();
    assert_eq!(restored.mixes_not_restored.len(), 1);
    let mixes = store.swatches().unwrap().photos.remove(0).mixes;
    let raw: Vec<_> = mixes.iter().map(|m| m.raw[0]).collect();
    assert_eq!(raw, [33.0, 70.0]);
}
