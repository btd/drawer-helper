mod common;

use std::{fs, path::Path};

use common::{
    core::{Card, cell, grey_reference, paint, request, store_in, tile, vallejo},
    *,
};
use gpui_kit::TestAppContext;
use paint_core::{colour::Colour, shelf::PaintChange};

/// The chart colours of some Vallejo paints.
const PAINTS: [&str; 6] = ["72.021", "72.010", "72.029", "72.006", "72.040", "72.045"];

fn painter() -> core::knight::Knight {
    let knight = knight();
    own(&knight, &PAINTS);
    knight
}

/// A card in yellow light: grey, white, and below them the paints of the shelf.
fn card(dir: &Path) -> std::path::PathBuf {
    card_with(dir, "card.png", [225; 3])
}

/// The corner makes its content another one.
fn card_with(dir: &Path, name: &str, corner: [u8; 3]) -> std::path::PathBuf {
    let store = store_in(dir);
    let mut card = Card::new()
        .patch(cell(0, 0), [128; 3])
        .patch(cell(1, 0), [240; 3])
        .patch(cell(2, 0), [255; 3])
        .patch(cell(3, 0), [3; 3])
        .patch(cell(4, 4), corner)
        .light(|_, _| [0.9, 0.8, 0.6]);
    for (index, code) in PAINTS.iter().enumerate() {
        let index = index as u32;
        let Some(Colour::Hex(hex)) = paint(&store, code).chart_colour else {
            panic!("{code} has no hex colour")
        };
        let part = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).unwrap();
        let colour = [part(1), part(3), part(5)];
        card = card.patch(cell(index % 5, 1 + index / 5), colour);
    }
    card.save(dir, name)
}

fn patch(code: &str) -> [f64; 4] {
    let index = PAINTS.iter().position(|c| *c == code).unwrap() as u32;
    cell(index % 5, 1 + index / 5)
}

fn begin(cx: &mut TestAppContext, dir: &Path) -> Screen {
    let screen = shelf(cx, dir);
    screen.click(cx, "refine");
    screen
}

#[gpui_kit::test]
fn from_a_photo_to_saved_colours(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    let photo = card(&data);
    let before = fs::read(&photo).unwrap();
    let screen = begin(cx, &data);
    screen.sees(cx, &["Choose a photo", "Refine colours"]);
    screen.choose_photo(cx, &photo);
    screen.sees(
        cx,
        &[
            "1. Correct the light",
            "White paper",
            "Something that looks grey",
        ],
    );
    screen.click(cx, "neutral-grey");
    screen.click_photo(cx, cell(0, 0));
    screen.sees(
        cx,
        &[
            "✓ Light corrected with Something that looks grey",
            "2. Click a paint",
        ],
    );
    screen.click_photo(cx, patch("72.021"));
    screen.sees(cx, &["Which paint is this?"]);
    screen.input(cx, "021");
    let known = paint(&store_in(&data), "72.021");
    screen.sees(cx, &[&known.name, "72.021", "OK"]);
    screen.click(cx, "take");
    screen.settle(cx);
    screen.sees(cx, &["Chart", "Yours", "Rough colour", "Save 1 colour"]);
    assert!(screen.mentions(cx, "Compared with the chart: "));
    screen.measure(cx, patch("72.010"), "010");
    screen.sees(cx, &["Click the next paint", "Save 2 colours"]);
    // The last one comes first.
    let labels = screen.labels(cx);
    let at = |code: &str| labels.iter().position(|l| l == code).unwrap();
    assert!(at("72.010") < at("72.021"), "{labels:#?}");

    assert!(!data.join("swatches.json").exists(), "saved before Save");
    screen.click(cx, "save-photo");
    screen.wait_for(cx, "2 colours are saved.");
    screen.sees(cx, &["Shelf"]);
    let saved = paint(&store_in(&data), "72.021");
    assert_eq!(saved.photos, 1);
    assert!(saved.rough);
    assert_eq!(saved.chart_colour, known.chart_colour);
    assert_eq!(saved.owned, known.owned);
    assert_eq!(fs::read(&photo).unwrap(), before);
}

#[gpui_kit::test]
fn measures_what_the_agent_measures(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    let photo = card(&data);
    let screen = begin(cx, &data);
    screen.choose_photo(cx, &photo);
    screen.click(cx, "neutral-grey");
    screen.click_photo(cx, cell(0, 0));
    for code in PAINTS {
        screen.measure(cx, patch(code), code);
    }
    screen.desk.read_with(cx, |desk, _| {
        let refine = desk.state.refine.as_ref().unwrap();
        let own = refine.photo.as_ref().unwrap();
        let mut reference = grey_reference(own.places.neutral[0].area.0, 128);
        reference.estimated = Some(true);
        let tiles = own.places.paints.iter();
        let tiles = tiles.map(|p| tile(p.area.0, &p.paint.code)).collect();
        let agent = store_in(&data).measure(&request(&photo, vec![reference], tiles));
        let agent = agent.unwrap();
        for (place, theirs) in own.places.paints.iter().zip(agent.tiles) {
            assert_eq!(own.tile(&place.area).unwrap().colour, theirs.colour);
        }
    });
}

#[gpui_kit::test]
fn the_photo_is_shown_corrected(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    let screen = begin(cx, &data);
    screen.choose_photo(cx, &card(&data));
    // In the order of the window: blue, green, red.
    let pixel = |screen: &Screen, cx: &mut TestAppContext| {
        screen.desk.read_with(cx, |desk, _| {
            let image = desk.shown_photo().unwrap();
            let width = image.size(0).width.0 as usize;
            let at = (50 * width + 50) * 4;
            image.as_bytes(0).unwrap()[at..at + 3].to_vec()
        })
    };
    let before = pixel(&screen, cx);
    assert!(before[0] < before[2] - 10, "not yellow: {before:?}");
    screen.click(cx, "neutral-grey");
    screen.click_photo(cx, cell(0, 0));
    let after = pixel(&screen, cx);
    assert!(after.iter().all(|v| v.abs_diff(128) <= 1), "{after:?}");
    // Without a neutral area it is as it was.
    screen.click_photo(cx, cell(0, 0));
    screen.sees(cx, &["This neutral place"]);
    screen.click(cx, "remove-place");
    screen.settle(cx);
    assert_eq!(pixel(&screen, cx), before);
    screen.sees(cx, &["1. Correct the light"]);
}

#[gpui_kit::test]
fn each_kind_of_neutral_area_is_proposed_the_next_time(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    let photo = card(&data);
    let change = PaintChange {
        measured_colour: Some(Some(Colour::Hex("#808080".into()))),
        ..Default::default()
    };
    store_in(&data).update(&vallejo("72.050"), change).unwrap();
    for (index, (kind, area)) in [
        ("neutral-white", cell(1, 0)),
        ("neutral-grey", cell(0, 0)),
        ("neutral-paint", cell(0, 0)),
    ]
    .into_iter()
    .enumerate()
    {
        let screen = begin(cx, &data);
        // Another photo each time.
        let file = data.join(format!("{index}.png"));
        let mut picture = image::open(&photo).unwrap().into_rgb8();
        picture.put_pixel(0, 0, image::Rgb([index as u8; 3]));
        picture.save(&file).unwrap();
        screen.choose_photo(cx, &file);
        screen.click(cx, kind);
        if kind == "neutral-paint" {
            screen.click_photo(cx, area);
            screen.sees(cx, &["Say first which paint it is."]);
            screen.click(cx, "naming");
            screen.input(cx, "72.050");
        }
        screen.click_photo(cx, area);
        screen.measure(cx, patch("72.021"), "021");
        let is_rough = kind != "neutral-paint";
        assert_eq!(screen.shows(cx, "Rough colour"), is_rough, "{kind}");
        screen.click(cx, "save-photo");
        screen.wait_for(cx, "1 colour is saved.");

        screen.click(cx, "refine");
        screen.choose_photo(cx, &photo);
        assert!(screen.is_current(cx, kind), "{kind} is not proposed");
        if kind == "neutral-paint" {
            screen.sees(cx, &["72.050"]);
        }
    }
    // Rough ones do not count beside a better one.
    let after = paint(&store_in(&data), "72.021");
    assert!(!after.rough);
    assert_eq!(after.photos, 1);
}

#[gpui_kit::test]
fn a_further_neutral_area_changes_the_colours_at_once(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    // Twice as bright on the right.
    let photo = Card::new()
        .patch(cell(0, 0), [128; 3])
        .patch(cell(4, 4), [128; 3])
        .patch(cell(3, 3), [90, 60, 40])
        .light(|x, _| [0.5 + 0.5 * x; 3])
        .save(&data, "uneven.png");
    let screen = begin(cx, &data);
    screen.choose_photo(cx, &photo);
    screen.click(cx, "neutral-grey");
    screen.click_photo(cx, cell(0, 0));
    assert!(screen.mentions(cx, "With one neutral place, uneven light is not noticed."));
    screen.measure(cx, cell(3, 3), "72.045");
    let colour = |screen: &Screen, cx: &mut TestAppContext| {
        screen.desk.read_with(cx, |desk, _| {
            let refine = desk.state.refine.as_ref().unwrap();
            let photo = refine.photo.as_ref().unwrap();
            let own = photo.tile(&photo.places.paints[0].area).unwrap();
            own.colour.unwrap()
        })
    };
    let before = colour(&screen, cx);
    screen.click(cx, "add-neutral");
    screen.sees(cx, &["Another neutral place"]);
    screen.click_photo(cx, cell(4, 4));
    let after = colour(&screen, cx);
    assert!(after.l < before.l - 3.0, "{before:?} {after:?}");
    assert!(screen.mentions(cx, "The light is uneven in this photo."));
    screen.sees(cx, &["Save 1 colour"]);
}

#[gpui_kit::test]
fn everything_works_with_the_keyboard(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    let screen = begin(cx, &data);
    screen.choose_photo(cx, &card(&data));
    screen.click(cx, "neutral-grey");
    let cross = |screen: &Screen, cx: &mut TestAppContext| {
        screen.desk.read_with(cx, |desk, _| {
            let refine = desk.state.refine.as_ref().unwrap();
            refine.photo.as_ref().unwrap().cross
        })
    };
    let is_at = |own: [f64; 2], x: f64, y: f64| {
        assert!(
            (own[0] - x).abs() < 1e-9 && (own[1] - y).abs() < 1e-9,
            "{own:?}"
        );
    };
    // From the choice back to the photo, by keyboard only.
    for _ in 0..20 {
        if screen.find(cx, "photo").try_focused() == Ok(Some(true)) {
            break;
        }
        screen.press(cx, "shift-tab");
    }
    assert_eq!(screen.find(cx, "photo").try_focused(), Ok(Some(true)));
    for key in [
        "home", "home", "home", "home", "pageup", "pageup", "pageup", "pageup",
    ] {
        screen.press(cx, key);
    }
    is_at(cross(&screen, cx), 0.1, 0.1);
    for key in ["left", "up", "right", "down", "right", "down"] {
        screen.press(cx, key);
    }
    is_at(cross(&screen, cx), 0.11, 0.11);
    screen.press(cx, "enter");
    screen.settle(cx);
    screen.sees(cx, &["2. Click a paint"]);
    for key in ["pagedown", "pagedown", "enter"] {
        screen.press(cx, key);
    }
    screen.settle(cx);
    screen.input(cx, "021");
    screen.press(cx, "enter");
    screen.settle(cx);
    screen.sees(cx, &["Save 1 colour"]);
    // The photo has the focus again, ready for the next place.
    assert_eq!(screen.find(cx, "photo").try_focused(), Ok(Some(true)));
    screen.press(cx, "end");
    screen.press(cx, "end");
    screen.press(cx, "enter");
    screen.settle(cx);
    screen.sees(cx, &["Which paint is this?"]);
    screen.press(cx, "escape");
    screen.settle(cx);
    screen.sees(cx, &["Click the next paint", "Save 1 colour"]);
}

#[gpui_kit::test]
fn a_paint_is_named_by_code_digits_or_name(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    let screen = begin(cx, &data);
    screen.choose_photo(cx, &card(&data));
    screen.click(cx, "neutral-grey");
    screen.click_photo(cx, cell(0, 0));
    screen.click_photo(cx, patch("72.021"));
    let own = paint(&store_in(&data), "72.021");
    for typed in ["72.021", "021", &own.name.to_lowercase()] {
        screen.click(cx, "naming");
        screen.replace(cx, typed);
        screen.sees(cx, &[&own.name, "72.021", "OK"]);
    }
    screen.replace(cx, "99999");
    screen.sees(cx, &["No paint matches “99999”. Check the code or name."]);
    screen.sees_not(cx, &["OK"]);
    screen.press(cx, "enter");
    screen.sees(cx, &["Which paint is this?"]);
    // Two owned paints end like this.
    screen.replace(cx, "vallejo");
    screen.sees(cx, &["Several paints match. Choose one:"]);
    screen.press(cx, "enter");
    screen.sees(cx, &["Which paint is this?"]);
    let labels = screen.labels(cx);
    let first = own_candidate(&labels);
    screen.click(cx, &format!("take-Vallejo-{first}"));
    screen.settle(cx);
    screen.sees(cx, &[&first, "Save 1 colour"]);
}

/// The code of the first candidate below the question.
fn own_candidate(labels: &[String]) -> String {
    let start = labels
        .iter()
        .position(|l| l.starts_with("Several"))
        .unwrap();
    let is_code = |l: &&String| l.len() == 6 && l.as_bytes()[2] == b'.';
    labels[start..].iter().find(is_code).unwrap().clone()
}

#[gpui_kit::test]
fn from_the_page_of_a_paint_no_code_is_asked(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    let name = paint(&store_in(&data), "72.021").label();
    let screen = shelf(cx, &data);
    screen.click(cx, "paint-Vallejo-72.021");
    screen.click(cx, "refine-paint");
    screen.sees(cx, &[&name]);
    screen.choose_photo(cx, &card(&data));
    screen.click(cx, "neutral-grey");
    screen.click_photo(cx, cell(0, 0));
    screen.sees(cx, &[&format!("2. Click {name}")]);
    // The wrong place first.
    screen.click_photo(cx, patch("72.010"));
    screen.sees(cx, &["Save 1 colour"]);
    screen.click_photo(cx, patch("72.021"));
    screen.sees(cx, &["Save 1 colour"]);
    screen.sees_not(cx, &["Which paint is this?"]);
    screen.click(cx, "save-photo");
    screen.wait_for(cx, "1 colour is saved.");
    // Back on the page of the paint.
    screen.sees(cx, &["Your measurements", "card.png"]);
    let after = paint(&store_in(&data), "72.021");
    let (own, chart) = (after.lab().unwrap(), after.chart_colour.unwrap().lab());
    assert!(paint_core::colour::delta_e(own, chart) < 2.0);
}

#[gpui_kit::test]
fn a_place_is_changed_and_removed(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    let screen = begin(cx, &data);
    screen.choose_photo(cx, &card(&data));
    screen.click(cx, "neutral-grey");
    screen.click_photo(cx, cell(0, 0));
    screen.measure(cx, patch("72.021"), "010");
    screen.sees(cx, &["72.010"]);
    // In the photo.
    screen.click_photo(cx, patch("72.021"));
    screen.replace(cx, "021");
    screen.press(cx, "enter");
    screen.settle(cx);
    screen.sees(cx, &["72.021", "Save 1 colour"]);
    screen.sees_not(cx, &["72.010"]);
    // In the list.
    screen.click(cx, "change-0");
    screen.sees(cx, &["Which paint is this?"]);
    screen.click(cx, "remove-place");
    screen.settle(cx);
    screen.sees(cx, &["2. Click a paint"]);
    screen.sees_not(cx, &["Save 1", "72.021"]);
}

#[gpui_kit::test]
fn a_neutral_paint_and_a_measured_paint_do_not_mix(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    let screen = begin(cx, &data);
    screen.choose_photo(cx, &card(&data));
    screen.click(cx, "neutral-paint");
    screen.input(cx, "72.050");
    screen.click_photo(cx, cell(0, 0));
    assert!(screen.mentions(cx, "is only known from its chart."));
    screen.click_photo(cx, patch("72.021"));
    screen.input(cx, "72.050");
    screen.press(cx, "enter");
    assert!(screen.mentions(cx, "This paint is the neutral area of the photo"));
    screen.replace(cx, "021");
    screen.press(cx, "enter");
    screen.settle(cx);
    screen.click(cx, "add-neutral");
    screen.click(cx, "neutral-paint");
    screen.replace(cx, "021");
    screen.click_photo(cx, cell(1, 0));
    assert!(screen.mentions(cx, "is measured in this photo already."));
}

#[gpui_kit::test]
fn a_place_that_cannot_be_neutral_is_refused(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    let screen = begin(cx, &data);
    screen.choose_photo(cx, &card(&data));
    screen.click(cx, "neutral-white");
    screen.click_photo(cx, cell(3, 0));
    screen.sees(
        cx,
        &[
            "White paper is too dark in the photo. Take the photo with more light.",
            "1. Correct the light",
        ],
    );
    screen.click(cx, "neutral-paint");
    screen.replace(cx, "010");
    screen.click_photo(cx, cell(0, 0));
    assert!(screen.mentions(cx, "is not grey, white or black."));
    screen.click(cx, "neutral-grey");
    screen.click_photo(cx, cell(0, 0));
    screen.sees(cx, &["2. Click a paint"]);
    screen.sees_not(cx, &["is not grey"]);
}

#[gpui_kit::test]
fn places_that_cannot_be_measured_are_not_saved(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    let photo = Card::new()
        .patch(cell(0, 0), [128; 3])
        .patch(cell(1, 0), [255; 3])
        .patch(cell(2, 0), [3; 3])
        .patch(cell(3, 0), [90, 40, 40])
        .patch([0.7, 0.02, 0.78, 0.18], [40, 40, 90])
        .save(&data, "bright.png");
    let screen = begin(cx, &data);
    screen.choose_photo(cx, &photo);
    screen.click(cx, "neutral-grey");
    screen.click_photo(cx, cell(0, 0));
    for (area, text) in [
        (cell(1, 0), "This place is too bright."),
        (cell(2, 0), "This place is too dark."),
    ] {
        screen.click_photo(cx, area);
        assert!(screen.mentions(cx, text), "{text}");
        screen.sees_not(cx, &["OK", "Which paint"]);
        screen.click(cx, "cancel");
        screen.settle(cx);
        screen.sees_not(cx, &["Save"]);
    }
    screen.click_photo(cx, cell(3, 0));
    screen.sees(
        cx,
        &["This place is uneven. Click the middle of the colour."],
    );
}

#[gpui_kit::test]
fn a_metallic_says_that_one_colour_is_not_enough(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    let screen = begin(cx, &data);
    screen.choose_photo(cx, &card(&data));
    screen.click(cx, "neutral-grey");
    screen.click_photo(cx, cell(0, 0));
    let paints = store_in(&data).paints().unwrap();
    let metallic = paints.iter().find(|p| p.product_type.name() == "metallic");
    let metallic = metallic.unwrap();
    screen.measure(cx, patch("72.021"), &format!("Vallejo {}", metallic.code));
    assert!(screen.mentions(cx, "One colour does not describe this kind of paint."));
    screen.sees(cx, &["Save 1 colour"]);
}

#[gpui_kit::test]
fn colours_that_all_moved_the_same_way_are_pointed_out(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    let photo = card(&data);
    let screen = begin(cx, &data);
    screen.choose_photo(cx, &photo);
    screen.click(cx, "neutral-grey");
    // White, but called grey: everything gets darker.
    screen.click_photo(cx, cell(1, 0));
    for code in &PAINTS[..4] {
        screen.measure(cx, patch(code), code);
    }
    screen.sees_not(cx, &["than their chart"]);
    screen.measure(cx, patch(PAINTS[4]), PAINTS[4]);
    assert!(screen.mentions(cx, "5 of 5 colours are darker than their chart."));
}

#[gpui_kit::test]
fn a_file_that_cannot_be_read_is_explained(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    let heic = data.join("photo.heic");
    fs::write(&heic, b"\0\0\0\x18ftypheic\0\0\0\0mif1heic").unwrap();
    let screen = begin(cx, &data);
    screen.choose_photo(cx, &heic);
    assert!(screen.mentions(
        cx,
        "Use JPEG, PNG or WebP. Export a HEIC photo as JPEG first."
    ));
    // Nothing chosen: nothing changes.
    screen.click(cx, "choose-photo");
    cx.simulate_path_prompt_response(|_| None);
    screen.refresh(cx);
    screen.choose_photo(cx, &card(&data));
    screen.sees(cx, &["1. Correct the light"]);
}

#[gpui_kit::test]
fn the_language_changes_nothing_in_the_saved_files(cx: &mut TestAppContext) {
    let files = ["en", "ru"].map(|language| {
        let knight = painter();
        let data = data(&knight);
        let photo = card(&data);
        let screen = start_in(cx, &data, language, (1440.0, 900.0));
        screen.refresh(cx);
        screen.press(cx, FIND);
        screen.settle(cx);
        let other = card_with(&data, "other.png", [90; 3]);
        for (photo, choice, place) in [
            (&photo, "neutral-grey", cell(0, 0)),
            (&other, "neutral-white", cell(1, 0)),
        ] {
            screen.click(cx, "refine");
            screen.choose_photo(cx, photo);
            screen.click(cx, choice);
            screen.click_photo(cx, place);
            screen.measure(cx, patch("72.021"), "021");
            screen.click(cx, "save-photo");
            screen.settle(cx);
        }
        ["swatches.json", "shelf.json"].map(|f| fs::read_to_string(data.join(f)).unwrap())
    });
    assert!(files[0][0].contains("looks grey") && files[0][0].contains("white paper"));
    assert_eq!(files[0], files[1]);
}
