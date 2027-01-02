mod common;

use std::{
    fs,
    path::{Path, PathBuf},
};

use common::{
    core::{
        Card, cell, grey_reference, ingredients, mix_tile, paint, request, store_in, tile, vallejo,
        write_mixes,
    },
    *,
};
use gpui_kit::TestAppContext;
use paint_core::{
    advice::predict,
    colour::{Colour, Lab},
    learning::Fit,
    mixer::KubelkaMunk,
    shelf::PaintChange,
    swatches::Swatches,
};

const RED: [u8; 3] = [150, 40, 40];
const BLUE: [u8; 3] = [40, 60, 150];

fn painter() -> core::knight::Knight {
    let knight = knight();
    own(&knight, &["72.010", "72.021", "72.029"]);
    knight
}

fn card(dir: &Path, name: &str, red: [u8; 3]) -> PathBuf {
    let card = Card::new()
        .patch(cell(0, 0), [192; 3])
        .patch(cell(1, 1), red)
        .patch(cell(2, 1), BLUE)
        .patch(cell(3, 1), [60, 120, 60])
        .patch(cell(4, 1), [50, 80, 98]);
    card.save(dir, name)
}

/// The agent measures the red and the blue patch.
fn by_agent(data: &Path, photo: &Path) {
    let tiles = vec![tile(cell(1, 1), "72.010"), tile(cell(2, 1), "72.021")];
    let request = request(photo, vec![grey_reference(cell(0, 0), 192)], tiles);
    let store = store_in(data);
    let id = paint_core::photo::Picture::open(photo).unwrap().id;
    let saved = store.swatches().unwrap().photos;
    let revision = saved.iter().find(|p| p.id == id).map(|p| p.revision());
    store.save_photo(&request, revision.as_deref()).unwrap();
}

fn saved(data: &Path) -> Swatches {
    store_in(data).swatches().unwrap()
}

fn begin(cx: &mut TestAppContext, data: &Path, photo: &Path) -> Screen {
    let screen = shelf(cx, data);
    screen.click(cx, "refine");
    screen.choose_photo(cx, photo);
    screen
}

#[gpui_kit::test]
fn a_saved_photo_is_recognised_and_keeps_the_rest(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    let photo = card(&data, "card.png", RED);
    by_agent(&data, &photo);
    let before = saved(&data).photos.remove(0);
    let other = data.join("renamed.png");
    fs::copy(&photo, &other).unwrap();
    let screen = begin(cx, &data, &other);
    screen.sees(
        cx,
        &[
            "You measured this photo before. This is what you saved.",
            "✓ Light corrected with A given colour",
            "72.010",
            "72.021",
        ],
    );
    // Nothing to save yet, and nothing to ask when leaving.
    screen.sees_not(cx, &["Save"]);
    screen.press(cx, "escape");
    screen.sees(cx, &["Shelf"]);
    assert_eq!(saved(&data).photos[0], before);

    screen.click(cx, "refine");
    screen.choose_photo(cx, &photo);
    screen.measure(cx, cell(3, 1), "72.029");
    screen.click(cx, "save-photo");
    screen.wait_for(cx, "3 colours are saved.");
    let after = saved(&data).photos.remove(0);
    assert_eq!(after.references, before.references);
    assert_eq!(after.readings[..2], before.readings);
    assert_eq!(after.readings.len(), 3);
}

#[gpui_kit::test]
fn a_change_by_the_agent_is_not_overwritten(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    let photo = card(&data, "card.png", RED);
    let screen = begin(cx, &data, &photo);
    screen.click(cx, "neutral-grey");
    screen.click_photo(cx, cell(0, 0));
    screen.measure(cx, cell(3, 1), "72.029");
    by_agent(&data, &photo);
    let theirs = saved(&data);
    screen.click(cx, "save-photo");
    screen.wait_for(
        cx,
        "What is saved from this photo was changed in the meantime. Nothing was saved.",
    );
    assert_eq!(saved(&data), theirs);
    screen.click(cx, "load-saved");
    screen.wait_for(cx, "Save 3 colours");
    screen.sees(cx, &["72.029", "72.010", "72.021"]);
    screen.click(cx, "save-photo");
    screen.wait_for(cx, "3 colours are saved.");
    assert_eq!(saved(&data).photos[0].readings.len(), 3);
}

#[gpui_kit::test]
fn everything_saved_from_a_photo_can_be_removed_and_comes_back(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    let photo = card(&data, "card.png", RED);
    by_agent(&data, &photo);
    let before = saved(&data);
    let screen = begin(cx, &data, &photo);
    for last in ["change-1", "change-0"] {
        screen.click(cx, last);
        screen.click(cx, "remove-place");
        screen.settle(cx);
    }
    screen.sees(cx, &["Remove what was saved"]);
    screen.click(cx, "save-photo");
    screen.wait_for(cx, "card.png: 2 measurements are removed.");
    assert!(saved(&data).photos.is_empty());
    screen.click(cx, "undo");
    screen.wait_for(cx, "The measurements are back.");
    assert_eq!(saved(&data), before);
}

#[gpui_kit::test]
fn leaving_asks_once_about_unsaved_measurements(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    let photo = card(&data, "card.png", RED);
    let question = "Your changes are not saved. Save them?";
    let screen = begin(cx, &data, &photo);
    screen.click(cx, "neutral-grey");
    screen.click_photo(cx, cell(0, 0));
    screen.measure(cx, cell(1, 1), "72.010");
    screen.press(cx, "escape");
    screen.sees(cx, &[question]);
    screen.press(cx, "escape");
    screen.sees(cx, &["Save 1 colour"]);
    screen.click(cx, "back");
    screen.click(cx, "stay");
    screen.sees(cx, &["Save 1 colour"]);
    assert!(saved(&data).photos.is_empty());

    screen.press(cx, FIND);
    screen.sees(cx, &[question]);
    screen.click(cx, "discard");
    screen.sees(cx, &["Shelf"]);
    assert_eq!(screen.find(cx, "find").try_focused(), Ok(Some(true)));
    assert!(saved(&data).photos.is_empty());

    screen.click(cx, "refine");
    screen.choose_photo(cx, &photo);
    screen.click(cx, "neutral-grey");
    screen.click_photo(cx, cell(0, 0));
    screen.measure(cx, cell(1, 1), "72.010");
    screen.click(cx, "back");
    screen.click(cx, "save-changes");
    screen.wait_for(cx, "1 colour is saved.");
    assert_eq!(saved(&data).photos.len(), 1);
}

#[gpui_kit::test]
fn closing_the_window_asks_too(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    let photo = card(&data, "card.png", RED);
    let screen = begin(cx, &data, &photo);
    screen.click(cx, "neutral-grey");
    screen.click_photo(cx, cell(0, 0));
    screen.measure(cx, cell(1, 1), "72.010");
    assert!(!screen.close(cx));
    screen.refresh(cx);
    screen.sees(cx, &["Your changes are not saved. Save them?"]);
    screen.press(cx, "escape");
    screen.click(cx, "change-0");
    screen.click(cx, "remove-place");
    screen.settle(cx);
    assert!(screen.close(cx));
}

#[gpui_kit::test]
fn a_failed_save_keeps_the_measurements(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    let screen = begin(cx, &data, &card(&data, "card.png", RED));
    screen.click(cx, "neutral-grey");
    screen.click_photo(cx, cell(0, 0));
    screen.measure(cx, cell(1, 1), "72.010");
    fs::write(data.join("swatches.json"), "{ not json").unwrap();
    screen.click(cx, "save-photo");
    screen.wait_until(cx, "the cause", |s, cx| {
        s.mentions(cx, "is damaged and was left as it is.")
    });
    fs::remove_file(data.join("swatches.json")).unwrap();
    screen.settle(cx);
    screen.click(cx, "save-photo");
    screen.wait_for(cx, "1 colour is saved.");
}

#[gpui_kit::test]
fn the_page_of_a_paint_lists_its_photos(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    for (name, red) in [
        ("one.png", RED),
        ("two.png", [152, 42, 42]),
        ("odd.png", [40, 150, 40]),
    ] {
        by_agent(&data, &card(&data, name, red));
    }
    let before = saved(&data);
    let screen = shelf(cx, &data);
    screen.click(cx, "paint-Vallejo-72.010");
    screen.wait_for(cx, "Your measurements");
    screen.sees(
        cx,
        &[
            "one.png",
            "two.png",
            "odd.png",
            "The colour comes from 3 photos.",
        ],
    );
    let labels = screen.labels(cx);
    let odd = labels.iter().position(|l| l == "Far from the others");
    let file = labels.iter().position(|l| l == "odd.png").unwrap();
    assert!(odd.unwrap() > file, "{labels:#?}");
    let count = labels.iter().filter(|l| *l == "Far from the others");
    assert_eq!(count.count(), 1);

    screen.click(cx, "remove-reading-2");
    screen.wait_for(cx, "odd.png: 1 measurement is removed.");
    screen.wait_for(cx, "The colour comes from 2 photos.");
    screen.sees_not(cx, &["Far from the others"]);
    screen.click(cx, "undo");
    screen.wait_for(cx, "The colour comes from 3 photos.");
    assert_eq!(saved(&data), before);
}

#[gpui_kit::test]
fn a_colour_given_by_hand_wins(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    by_agent(&data, &card(&data, "card.png", RED));
    let change = PaintChange {
        measured_colour: Some(Some(Colour::Hex("#903030".into()))),
        ..Default::default()
    };
    store_in(&data).update(&vallejo("72.010"), change).unwrap();
    let screen = shelf(cx, &data);
    screen.click(cx, "paint-Vallejo-72.010");
    screen.wait_for(
        cx,
        "The colour given by hand is used, not the ones from photos.",
    );
    screen.sees(cx, &["card.png", "This colour was given by hand."]);
    assert_eq!(paint(&store_in(&data), "72.010").photos, 1);
}

#[gpui_kit::test]
fn a_newer_measurement_is_not_replaced_by_undo(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    let photo = card(&data, "card.png", RED);
    by_agent(&data, &photo);
    let screen = shelf(cx, &data);
    screen.click(cx, "paint-Vallejo-72.010");
    screen.wait_for(cx, "Your measurements");
    screen.click(cx, "remove-reading-0");
    screen.wait_for(cx, "card.png: 1 measurement is removed.");
    let store = store_in(&data);
    let revision = saved(&data).photos[0].revision();
    let area = [0.24, 0.24, 0.3, 0.3];
    let tiles = vec![tile(area, "72.010"), tile(cell(2, 1), "72.021")];
    let request = request(&photo, vec![grey_reference(cell(0, 0), 192)], tiles);
    store.save_photo(&request, Some(&revision)).unwrap();
    let newer = saved(&data);
    screen.click(cx, "undo");
    screen.wait_until(cx, "the answer", |s, cx| {
        s.mentions(cx, "The photo has a newer measurement of ")
    });
    assert_eq!(saved(&data), newer);
}

// Mixes

/// The agent measures the red patch, and a greyish blue one as a mix.
fn mixed_by_agent(data: &Path, photo: &Path, parts: &[(&str, u8)]) {
    let tiles = vec![tile(cell(1, 1), "72.010"), mix_tile(cell(4, 1), parts)];
    let request = request(photo, vec![grey_reference(cell(0, 0), 192)], tiles);
    store_in(data).save_photo(&request, None).unwrap();
}

#[gpui_kit::test]
fn a_saved_mix_stays_when_the_photo_is_saved_again(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    let photo = card(&data, "card.png", RED);
    mixed_by_agent(&data, &photo, &[("72.021", 2), ("72.010", 1)]);
    let before = saved(&data);
    let screen = begin(cx, &data, &photo);
    screen.sees(
        cx,
        &[
            "2 drops Magic Blue + 1 drop Bloody Red",
            "Expected",
            "Yours",
        ],
    );
    screen.sees_not(cx, &["Save"]);
    screen.measure(cx, cell(3, 1), "72.029");
    screen.click(cx, "save-photo");
    screen.wait_for(
        cx,
        "3 colours are saved. Later recipes with Magic Blue and Bloody Red use it.",
    );
    let after = saved(&data).photos.remove(0);
    assert_eq!(after.mixes, before.photos[0].mixes);
    assert_eq!(after.readings.len(), 2);
    screen.click(cx, "undo");
    screen.wait_for(cx, "The last change is taken back.");
    assert_eq!(saved(&data), before);
}

#[gpui_kit::test]
fn a_mix_is_removed_from_a_photo_or_becomes_a_paint(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    let photo = card(&data, "card.png", RED);
    mixed_by_agent(&data, &photo, &[("72.021", 2), ("72.010", 1)]);
    let screen = begin(cx, &data, &photo);
    screen.click(cx, "change-1");
    screen.click(cx, "remove-place");
    screen.settle(cx);
    screen.sees_not(cx, &["Expected", "Magic Blue +"]);
    screen.sees(cx, &["Save 1 colour"]);
    // Someone else changed the mix in the meantime.
    let revision = saved(&data).photos[0].revision();
    let tiles = vec![mix_tile(cell(4, 1), &[("72.021", 3), ("72.010", 1)])];
    let other = request(&photo, vec![grey_reference(cell(0, 0), 192)], tiles);
    store_in(&data).save_photo(&other, Some(&revision)).unwrap();
    screen.click(cx, "save-photo");
    screen.wait_for(
        cx,
        "What is saved from this photo was changed in the meantime. Nothing was saved.",
    );
    screen.click(cx, "load-saved");
    screen.wait_for(cx, "3 drops Magic Blue + 1 drop Bloody Red");
    screen.settle(cx);

    screen.click(cx, "change-0");
    screen.click(cx, "is-paint");
    screen.click(cx, "naming");
    screen.replace(cx, "72.021");
    screen.press(cx, "enter");
    screen.settle(cx);
    screen.click(cx, "save-photo");
    screen.wait_for(cx, "1 colour is saved.");
    let after = saved(&data).photos.remove(0);
    assert!(after.mixes.is_empty());
    assert_eq!(after.readings[0].code, "72.021");
}

/// Opens the page of a paint that is in mixes with these colours.
fn page_with_mixes(
    cx: &mut TestAppContext,
    code: &str,
    mixes: &[(Vec<(&str, u8)>, Lab)],
) -> (core::knight::Knight, Screen) {
    let knight = painter();
    let data = data(&knight);
    write_mixes(&data, mixes);
    let screen = shelf(cx, &data);
    screen.click(cx, &format!("paint-Vallejo-{code}"));
    screen.wait_for(cx, "In mixes");
    (knight, screen)
}

/// Blue and red with the colour that these other drops are expected to give.
fn like(drops: [u8; 2], other: [u8; 2]) -> (Vec<(&'static str, u8)>, Lab) {
    let mix = |[blue, red]: [u8; 2]| vec![("72.021", blue), ("72.010", red)];
    let parts = ingredients(&store_in(&data(&painter())), &mix(other));
    (mix(drops), predict(&KubelkaMunk, &parts).unwrap())
}

#[gpui_kit::test]
fn the_page_of_a_paint_says_what_mixes_taught(cx: &mut TestAppContext) {
    let (knight, screen) = page_with_mixes(cx, "72.021", &[like([1, 1], [4, 1])]);
    let data = data(&knight);
    // Any edit writes the file in its own form.
    let store = store_in(&data);
    let all = store.remove_readings("mixes.jpg", None).unwrap();
    store.restore_readings(&all.removed).unwrap();
    let before = fs::read(data.join("swatches.json")).unwrap();
    screen.settle(cx);
    screen.sees(
        cx,
        &[
            "In mixes",
            "Stronger in mixes than expected.",
            "1 drop Magic Blue + 1 drop Bloody Red",
            "Expected",
            "Yours",
            "mixes.jpg",
        ],
    );
    assert!(screen.mentions(cx, " than expected."));
    screen.sees_not(cx, &["Your measurements", "ΔE", "delta", "counts as"]);

    screen.reach_and_press(cx, "remove-mix-0");
    screen.wait_for(cx, "mixes.jpg: 1 measurement is removed.");
    screen.sees_not(cx, &["In mixes"]);
    screen.click(cx, "undo");
    screen.wait_for(cx, "In mixes");
    assert_eq!(fs::read(data.join("swatches.json")).unwrap(), before);

    screen.reach_and_press(cx, "close-side");
    screen.click(cx, "paint-Vallejo-72.010");
    screen.wait_for(cx, "Weaker in mixes than expected.");
    screen.reach_and_press(cx, "close-side");
    screen.click(cx, "paint-Vallejo-72.029");
    screen.settle(cx);
    screen.sees_not(cx, &["In mixes"]);
}

#[gpui_kit::test]
fn a_mix_that_does_not_fit_is_named(cx: &mut TestAppContext) {
    let green = (
        vec![("72.021", 1), ("72.010", 2)],
        Lab::new(60.0, -50.0, 40.0),
    );
    let (knight, screen) = page_with_mixes(
        cx,
        "72.021",
        &[like([1, 1], [4, 1]), green, like([3, 1], [1, 2])],
    );
    let fits = store_in(&data(&knight)).mixes().unwrap();
    let fits: Vec<_> = fits.iter().map(|m| m.fit.unwrap()).collect();
    assert!(
        fits.contains(&Fit::Apart) && fits.contains(&Fit::Alone),
        "{fits:?}"
    );
    for (at, told) in [
        (2, "Does not fit your other mixes. Check the drops."),
        (1, "Counts only for this recipe."),
    ] {
        screen.reach(cx, &format!("remove-mix-{at}"));
        screen.sees(cx, &[told]);
    }
}

#[gpui_kit::test]
fn wrong_drops_are_corrected_from_the_page_of_a_paint(cx: &mut TestAppContext) {
    let knight = painter();
    let data = data(&knight);
    let photo = card(&data, "card.png", RED);
    mixed_by_agent(&data, &photo, &[("72.021", 2), ("72.010", 1)]);
    let screen = shelf(cx, &data);
    screen.click(cx, "paint-Vallejo-72.021");
    screen.wait_for(cx, "In mixes");
    screen.reach_and_press(cx, "correct-mix-0");
    screen.sees(
        cx,
        &["Choose card.png again. Then press the mix in it to correct its drops."],
    );
    screen.choose_photo(cx, &photo);
    screen.click(cx, "change-1");
    screen.click(cx, "plus-Vallejo-72.010");
    screen.click(cx, "take-mix");
    screen.settle(cx);
    screen.click(cx, "save-photo");
    screen.wait_for(cx, "In mixes");
    screen.sees(cx, &["2 drops Magic Blue + 2 drops Bloody Red"]);
    let mixes = saved(&data).photos.remove(0).mixes;
    let drops: Vec<_> = mixes[0].paints.iter().map(|p| p.drops).collect();
    assert_eq!(drops, [2, 2]);
}
