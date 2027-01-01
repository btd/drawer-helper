mod common;

use std::fs;

use common::*;
use image::{
    ImageEncoder, codecs::jpeg::JpegEncoder, codecs::png::PngEncoder, metadata::Orientation,
};
use paint_core::{
    colour::delta_e,
    measure::{Measurement, Outcome, TileWarning},
    photo::{Area, Picture},
};

const COLOURS: [Rgb; 12] = [
    [200, 30, 40],
    [30, 90, 160],
    [20, 25, 30],
    [240, 235, 220],
    [90, 140, 60],
    [230, 190, 30],
    [110, 60, 130],
    [60, 45, 35],
    [170, 120, 80],
    [0, 130, 130],
    [128, 128, 128],
    [12, 12, 14],
];
const CODES: [&str; 12] = [
    "72.001", "72.005", "72.008", "72.021", "72.023", "72.051", "72.096", "72.098", "72.101",
    "72.118", "72.119", "72.024",
];
/// Cells that are not in a corner, so references can go there.
const CELLS: [(u32, u32); 12] = [
    (1, 0),
    (2, 0),
    (3, 0),
    (0, 1),
    (1, 1),
    (2, 1),
    (3, 1),
    (4, 1),
    (0, 2),
    (2, 3),
    (3, 4),
    (4, 3),
];

fn coloured_card() -> Card {
    CELLS
        .iter()
        .zip(COLOURS)
        .fold(Card::new(), |card, ((c, r), rgb)| {
            card.patch(cell(*c, *r), rgb)
        })
}

fn tiles() -> Vec<paint_core::measure::TileInput> {
    CELLS
        .iter()
        .zip(CODES)
        .map(|((c, r), code)| tile(cell(*c, *r), code))
        .collect()
}

fn worst(measurement: &Measurement) -> f64 {
    let errors = measurement.tiles.iter().zip(COLOURS);
    errors
        .map(|(t, rgb)| delta_e(t.colour.unwrap(), lab(rgb)))
        .fold(0.0, f64::max)
}

/// Measures one patch at the middle of a card with a grey reference.
fn one(card: &Card, change: impl FnOnce(&mut image::RgbImage)) -> Result<Measurement, String> {
    let dir = tempfile::tempdir().unwrap();
    let mut picture = card.draw();
    change(&mut picture);
    let path = dir.path().join("card.png");
    picture.save(&path).unwrap();
    let references = vec![grey_reference(cell(0, 0), 190)];
    store_in(dir.path())
        .measure(&request(
            &path,
            references,
            vec![tile(cell(2, 2), "72.021")],
        ))
        .map_err(|e| e.to_string())
}

fn single(rgb: Rgb) -> Card {
    Card::new()
        .patch(cell(0, 0), [190; 3])
        .patch(cell(2, 2), rgb)
}

#[test]
fn one_reference_corrects_brightness_and_colour_cast() {
    let dir = tempfile::tempdir().unwrap();
    let card = coloured_card()
        .patch(cell(0, 0), [190; 3])
        .light(|_, _| [0.85, 0.7, 0.5]);
    let path = card.save(dir.path(), "card.png");
    let references = vec![grey_reference(cell(0, 0), 190)];
    let result = store_in(dir.path())
        .measure(&request(&path, references, tiles()))
        .unwrap();
    assert!(worst(&result) < 1.0, "{}", worst(&result));
}

#[test]
fn four_references_correct_light_that_changes_over_the_card() {
    let dir = tempfile::tempdir().unwrap();
    let corners = [(0, 0), (4, 0), (0, 4), (4, 4)];
    let card = corners
        .iter()
        .fold(coloured_card(), |card, (c, r)| {
            card.patch(cell(*c, *r), [190; 3])
        })
        .light(|x, y| {
            [
                0.95 - 0.3 * x - 0.2 * y,
                0.9 - 0.3 * x - 0.2 * y,
                0.8 - 0.2 * x - 0.2 * y,
            ]
        });
    let path = card.save(dir.path(), "card.png");
    let references = corners
        .iter()
        .map(|(c, r)| grey_reference(cell(*c, *r), 190))
        .collect();
    let result = store_in(dir.path())
        .measure(&request(&path, references, tiles()))
        .unwrap();
    assert!(worst(&result) < 1.0, "{}", worst(&result));
    assert!(
        result
            .warnings
            .iter()
            .any(|w| w.to_string().contains("uneven"))
    );
}

#[test]
fn neighbouring_references_are_not_stretched_over_the_card() {
    let dir = tempfile::tempdir().unwrap();
    // The light falls only at the two references, and is even everywhere else.
    let card = coloured_card()
        .patch(cell(0, 4), [190; 3])
        .patch(cell(1, 4), [190; 3])
        .light(|x, y| {
            if x < 0.2 && y > 0.8 {
                [0.76; 3]
            } else {
                [0.8; 3]
            }
        });
    let path = card.save(dir.path(), "card.png");
    let references = vec![
        grey_reference(cell(0, 4), 190),
        grey_reference(cell(1, 4), 190),
    ];
    let result = store_in(dir.path())
        .measure(&request(&path, references, tiles()))
        .unwrap();
    assert!(worst(&result) < 2.5, "{}", worst(&result));
}

#[test]
fn darker_and_brighter_photos_come_closer() {
    let measure = |light: f64| {
        let card = single([30, 90, 160]).light(move |_, _| [light; 3]);
        let result = one(&card, |_| ()).unwrap();
        let raw = card.draw().get_pixel(250, 250).0;
        (result.tiles[0].colour.unwrap(), lab(raw))
    };
    let (dark, bright) = (measure(0.4), measure(0.9));
    assert!(delta_e(dark.0, bright.0) < 1.0);
    assert!(delta_e(dark.1, bright.1) > 10.0);
}

#[test]
fn dust_on_a_tile_does_not_change_its_colour() {
    let clean = one(&single([30, 90, 160]), |_| ()).unwrap();
    let dusty = one(&single([30, 90, 160]), |picture| {
        for (x, y, pixel) in picture.enumerate_pixels_mut() {
            if (x + 7 * y) % 20 == 0 {
                *pixel = image::Rgb([240; 3]);
            }
        }
    })
    .unwrap();
    let colour = |m: &Measurement| m.tiles[0].colour.unwrap();
    assert!(delta_e(colour(&clean), colour(&dusty)) < 1.0);
}

#[test]
fn a_stored_rotation_is_applied() {
    let dir = tempfile::tempdir().unwrap();
    let card = single([30, 90, 160]).patch(cell(4, 0), [200, 30, 40]);
    // The file holds the card turned left, and says it must be turned right.
    let turned = image::imageops::rotate270(&card.draw());
    let path = dir.path().join("turned.jpg");
    let mut encoder = JpegEncoder::new_with_quality(fs::File::create(&path).unwrap(), 100);
    let orientation = Orientation::Rotate90.to_exif();
    let mut exif = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
    exif.extend([orientation, 0, 0, 0, 0, 0, 0, 0]);
    encoder.set_exif_metadata(exif).unwrap();
    encoder
        .write_image(
            &turned,
            turned.width(),
            turned.height(),
            image::ExtendedColorType::Rgb8,
        )
        .unwrap();
    let size = Picture::size_of(&path).unwrap();
    assert_eq!(size, (turned.height(), turned.width()));
    let result = store_in(dir.path())
        .measure(&request(
            &path,
            vec![grey_reference(cell(0, 0), 190)],
            vec![tile(cell(4, 0), "72.021")],
        ))
        .unwrap();
    assert!(delta_e(result.tiles[0].colour.unwrap(), lab([200, 30, 40])) < 2.0);
}

#[test]
fn overexposed_tiles_and_references_are_refused() {
    let shine = |cell: [f64; 4], share: u32| {
        move |picture: &mut image::RgbImage| {
            for (x, y, pixel) in picture.enumerate_pixels_mut() {
                let place = (f64::from(x) / 500.0, f64::from(y) / 500.0);
                if place.0 > cell[0]
                    && place.0 < cell[2]
                    && place.1 > cell[1]
                    && place.1 < cell[3]
                    && (x + 10 * y) % 100 < share
                {
                    *pixel = image::Rgb([250, 100, 100]);
                }
            }
        }
    };
    let card = single([30, 90, 160]);
    assert_eq!(
        one(&card, shine(cell(2, 2), 4)).unwrap().tiles[0].outcome,
        Outcome::Measured
    );
    assert!(
        one(&card, shine(cell(2, 2), 7))
            .unwrap_err()
            .contains("overexposed")
    );
    assert!(one(&card, shine(cell(0, 0), 4)).is_ok());
    let message = one(&card, shine(cell(0, 0), 7)).unwrap_err();
    assert!(
        message.contains("reference 1") && message.contains("overexposed"),
        "{message}"
    );
}

#[test]
fn too_dark_tiles_and_references_are_refused() {
    assert!(one(&single([3, 4, 3]), |_| ()).is_ok());
    assert!(
        one(&single([3, 3, 3]), |_| ())
            .unwrap_err()
            .contains("too dark")
    );
    let reference = |value: u8| {
        let card = single([10, 10, 10]);
        one(&card, |p| {
            for y in 0..100 {
                for x in 0..100 {
                    p.put_pixel(x, y, image::Rgb([value, 90, 90]));
                }
            }
        })
    };
    assert!(reference(30).is_ok());
    let message = reference(29).unwrap_err();
    assert!(
        message.contains("reference 1") && message.contains("too dark"),
        "{message}"
    );
}

#[test]
fn a_coloured_reference_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = single([30, 90, 160]).save(dir.path(), "card.png");
    let with = |b: f64| {
        let mut reference = grey_reference(cell(0, 0), 190);
        reference.colour = Some(paint_core::colour::Colour::Lab([75.0, 0.0, b]));
        store_in(dir.path()).measure(&request(
            &path,
            vec![reference],
            vec![tile(cell(2, 2), "72.021")],
        ))
    };
    assert!(with(9.9).is_ok());
    assert!(with(10.1).unwrap_err().to_string().contains("not neutral"));
}

#[test]
fn uneven_tiles_are_marked() {
    let half = |other: u8| {
        one(&single([100; 3]), |p| {
            for y in 200..300 {
                for x in 250..300 {
                    p.put_pixel(x, y, image::Rgb([other; 3]));
                }
            }
        })
        .unwrap()
        .tiles[0]
            .warnings
            .clone()
    };
    let limit = (101..130)
        .find(|v| delta_e(lab([100; 3]), lab([*v; 3])) > 2.5)
        .unwrap();
    assert!(!half(limit - 1).contains(&TileWarning::Uneven));
    assert!(half(limit).contains(&TileWarning::Uneven));
}

#[test]
fn uneven_light_gives_a_warning() {
    let dir = tempfile::tempdir().unwrap();
    let warned = |second: f64| {
        let card = single([30, 90, 160])
            .patch(cell(4, 4), [190; 3])
            .light(move |x, _| if x > 0.8 { [second; 3] } else { [0.8; 3] });
        let path = card.save(dir.path(), "card.png");
        let references = vec![
            grey_reference(cell(0, 0), 190),
            grey_reference(cell(4, 4), 190),
        ];
        let request = request(&path, references, vec![tile(cell(2, 2), "72.021")]);
        let warnings = store_in(dir.path()).measure(&request).unwrap().warnings;
        warnings.iter().any(|w| w.to_string().contains("uneven"))
    };
    assert!(!warned(0.8 / 1.13));
    assert!(warned(0.8 / 1.17));
}

#[test]
fn areas_are_checked() {
    let dir = tempfile::tempdir().unwrap();
    let path = single([30, 90, 160]).save(dir.path(), "card.png");
    let with = |area| {
        store_in(dir.path())
            .measure(&request(
                &path,
                vec![grey_reference(cell(0, 0), 190)],
                vec![tile(area, "72.021")],
            ))
            .map_err(|e| e.to_string())
    };
    // The inner part of 14 pixels covers 8 of them, and that of 11 pixels only 7.
    assert!(with([0.5, 0.5, 0.5 + 14.0 / 500.0, 0.5 + 14.0 / 500.0]).is_ok());
    for area in [
        [0.5, 0.5, 0.5 + 11.0 / 500.0, 0.6],
        [0.5, 0.5, 0.4, 0.6],
        [0.5, 0.5, 0.6, 0.5],
        [-0.1, 0.5, 0.6, 0.6],
        [0.5, 0.5, 1.1, 0.6],
        [0.5, f64::NAN, 0.6, 0.6],
    ] {
        let message = with(area).unwrap_err();
        assert!(
            message.contains("tile 1") && message.contains("area"),
            "{message}"
        );
    }
    assert!(Area([0.0, 0.0, 1.0, 1.0]).check().is_ok());
}

#[test]
fn explains_files_it_cannot_open() {
    let dir = tempfile::tempdir().unwrap();
    let open = |name: &str, content: Option<&[u8]>| {
        let path = dir.path().join(name);
        if let Some(content) = content {
            fs::write(&path, content).unwrap();
        }
        let request = request(
            &path,
            vec![grey_reference(cell(0, 0), 190)],
            vec![tile(cell(2, 2), "72.021")],
        );
        let message = store_in(dir.path())
            .measure(&request)
            .unwrap_err()
            .to_string();
        assert!(message.contains(name), "{message}");
        message
    };
    open("missing.jpg", None);
    let heic = open("card.heic", Some(b"\0\0\0\x18ftypheic\0\0\0\0mif1heic"));
    for part in ["JPEG", "PNG", "WebP", "HEIC"] {
        assert!(heic.contains(part), "{heic}");
    }
    open("card.gif", Some(b"GIF89a\x01\0\x01\0\0\0\0;"));
    let good = single([30, 90, 160]).save(dir.path(), "good.png");
    let bytes = fs::read(good).unwrap();
    open("damaged.png", Some(&bytes[..bytes.len() / 2]));
}

#[test]
fn another_colour_profile_gives_a_warning() {
    let dir = tempfile::tempdir().unwrap();
    let picture = single([30, 90, 160]).draw();
    let warned = |profile: &[u8]| {
        let path = dir.path().join("card.png");
        let mut encoder = PngEncoder::new(fs::File::create(&path).unwrap());
        encoder.set_icc_profile(profile.to_vec()).unwrap();
        encoder
            .write_image(&picture, 500, 500, image::ExtendedColorType::Rgb8)
            .unwrap();
        let request = request(
            &path,
            vec![grey_reference(cell(0, 0), 190)],
            vec![tile(cell(2, 2), "72.021")],
        );
        let warnings = store_in(dir.path()).measure(&request).unwrap().warnings;
        warnings.iter().any(|w| w.to_string().contains("profile"))
    };
    assert!(warned(b"desc Display P3"));
    assert!(!warned(b"desc sRGB IEC61966-2.1"));
    assert!(!warned(b"mluc\0s\0R\0G\0B"));
}

#[test]
fn the_area_around_a_point_is_a_square_inside_the_photo() {
    let dir = tempfile::tempdir().unwrap();
    let mut card = Card::new();
    card.size = (1000, 500);
    let picture = Picture::open(&card.save(dir.path(), "wide.png")).unwrap();
    let close = |point, wanted: [f64; 4]| {
        let Area(own) = picture.area_around(point);
        let equal = own.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 1e-9);
        assert!(equal, "{own:?}, not {wanted:?}");
    };
    close([0.5, 0.5], [0.49, 0.48, 0.51, 0.52]);
    close([0.0, 0.0], [0.0, 0.0, 0.02, 0.04]);
    close([1.0, 0.99], [0.98, 0.96, 1.0, 1.0]);

    for size in [(60, 40), (20, 300), (16, 16)] {
        card.size = size;
        let photo = card.save(dir.path(), "small.png");
        let picture = Picture::open(&photo).unwrap();
        let store = store_in(dir.path());
        for point in [[0.5, 0.5], [0.0, 1.0]] {
            let Area(area) = picture.area_around(point);
            assert!(Area(area).check().is_ok(), "{area:?}");
            let reference = vec![grey_reference(area, 192)];
            let request = request(&photo, reference, vec![tile(area, "72.021")]);
            store.measure(&request).unwrap();
        }
    }
}

#[test]
fn the_corrected_photo_shows_the_measured_colours() {
    let dir = tempfile::tempdir().unwrap();
    let store = store_in(dir.path());
    let card = coloured_card()
        .patch(cell(0, 0), [192; 3])
        .patch(cell(4, 0), [192; 3])
        .patch(cell(0, 4), [192; 3])
        .light(|x, y| [0.9 - 0.3 * x, 0.8 - 0.2 * y, 0.6]);
    let photo = card.save(dir.path(), "card.png");
    let all = [(0, 0), (4, 0), (0, 4)];
    for count in [1, 3] {
        let references = all[..count].iter();
        let references = references.map(|(c, r)| grey_reference(cell(*c, *r), 192));
        let measured = store
            .measure(&request(&photo, references.collect(), tiles()))
            .unwrap();
        for longest in [500, 250] {
            let shown = measured.corrected(measured.picture.reduced(longest));
            for tile in &measured.tiles {
                let Area([left, top, right, bottom]) = tile.area;
                let at = |a: f64, b: f64| ((a + b) / 2.0 * f64::from(longest)) as u32;
                let pixel = shown.get_pixel(at(left, right), at(top, bottom)).0;
                let distance = delta_e(lab(pixel), tile.colour.unwrap());
                assert!(distance < 1.5, "{}: {distance}", tile.name());
            }
        }
    }
}

#[test]
fn the_colour_at_a_point_is_the_uncorrected_one_around_it() {
    let dir = tempfile::tempdir().unwrap();
    let file = Card::new()
        .patch(cell(1, 1), [120, 60, 40])
        .save(dir.path(), "card.png");
    let picture = Picture::open(&file).unwrap();
    let there = picture.colour_at([0.3, 0.3]).unwrap();
    assert!(delta_e(there, lab([120, 60, 40])) < 0.01);
    let corner = picture.colour_at([1.0, 1.0]).unwrap();
    assert!(delta_e(corner, lab([225; 3])) < 0.01);
    assert!(picture.colour_at([1.2, 0.5]).is_err());
    assert!(picture.colour_at([f64::NAN, 0.5]).is_err());
}
