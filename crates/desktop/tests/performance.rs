//! Times of SC-001. Only a release build is measured, because only that is used.

mod common;

use std::{
    fs,
    time::{Duration, Instant},
};

use common::{
    core::{
        Card, cell,
        knight::{CLOAK, on},
        store_in,
    },
    *,
};
use gpui_kit::TestAppContext;
use serde_json::json;

#[cfg_attr(debug_assertions, ignore = "measures a release build")]
#[gpui_kit::test]
fn recipes_and_pictures_come_soon(cx: &mut TestAppContext) {
    let knight = knight();
    // 12 megapixels with detail, as from a camera.
    let photo = image::RgbImage::from_fn(4000, 3000, |x, y| {
        let wave = ((x * 7 + y * 3) % 97) as u8;
        image::Rgb([40 + wave, 60 + (x / 40) as u8, 80 + (y / 40) as u8])
    });
    let mut inputs = Vec::new();
    for n in 0..3 {
        let mut own = photo.clone();
        own.put_pixel(n, 0, image::Rgb([255; 3]));
        let file = knight.file(&format!("{n}.jpg"));
        own.save(&file).unwrap();
        inputs.push(json!({ "label": format!("side {n}"), "file": file }));
    }
    let areas = json!([on("side 0", "cloak", CLOAK)]);
    let request = knight.request(json!(inputs), areas);
    let stored = knight.save_as("Knight", &request).unwrap();
    let own = knight.projects().join(stored.folder()).join("project.json");
    let own = fs::read_to_string(own).unwrap();
    for n in 1..50 {
        let folder = knight.projects().join(format!("copy-{n}"));
        fs::create_dir(&folder).unwrap();
        let other = own.replace("\"Knight\"", &format!("\"Knight {n}\""));
        fs::write(folder.join("project.json"), other).unwrap();
    }
    let text = json!({ "version": 1, "project": stored.folder() });
    fs::write(data(&knight).join("desktop.json"), text.to_string()).unwrap();

    let begin = Instant::now();
    let screen = start(cx, &data(&knight));
    screen.wait_for(cx, "Shadow");
    let recipes = begin.elapsed();
    screen.wait_for(cx, "side 0, with cloak outlined");
    let picture = begin.elapsed();
    println!("recipes after {recipes:?}, picture after {picture:?}");
    assert!(recipes < Duration::from_secs(3) && picture < Duration::from_secs(5));
}

/// SC-004, with a shelf that is larger than usual.
#[cfg_attr(debug_assertions, ignore = "measures a release build")]
#[gpui_kit::test]
fn a_search_answers_while_typing(cx: &mut TestAppContext) {
    let knight = knight();
    let catalogue = paint_core::catalogue::built_in().iter();
    let codes: Vec<&str> = catalogue.take(300).map(|p| p.code.as_str()).collect();
    own(&knight, &codes);
    let screen = shelf(cx, &data(&knight));
    let mut slowest = Duration::ZERO;
    for letter in ["b", "l", "a", "c", "k", " ", "7"] {
        let begin = Instant::now();
        screen.input(cx, letter);
        slowest = slowest.max(begin.elapsed());
    }
    println!("slowest letter {slowest:?}");
    assert!(slowest < Duration::from_millis(100));
}

/// A photo from a phone with a whole card of swatches.
#[cfg_attr(debug_assertions, ignore = "measures a release build")]
#[gpui_kit::test]
fn a_photo_is_measured_soon(cx: &mut TestAppContext) {
    let knight = knight();
    let mut card = Card::new();
    card.size = (4000, 3000);
    card = card.patch(cell(0, 0), [128; 3]);
    let photo = card.save(&data(&knight), "card.jpg");
    let screen = shelf(cx, &data(&knight));
    screen.click(cx, "refine");
    let begin = Instant::now();
    screen.choose_photo(cx, &photo);
    let opened = begin.elapsed();
    screen.click(cx, "neutral-grey");
    let begin = Instant::now();
    screen.click_photo(cx, cell(0, 0));
    let corrected = begin.elapsed();
    let mut slowest = Duration::ZERO;
    let paints = store_in(&data(&knight)).paints().unwrap();
    let mut paints = paints.iter().filter(|p| p.vendor == "Vallejo" && p.mixable);
    for at in 1..19 {
        let paint = paints.next().unwrap();
        let begin = Instant::now();
        screen.click_photo(cx, cell(at % 5, at / 5));
        slowest = slowest.max(begin.elapsed());
        screen.input(cx, &format!("{} {}", paint.vendor, paint.code));
        screen.press(cx, "enter");
        screen.settle(cx);
    }
    println!("opened {opened:?}, corrected {corrected:?}, slowest place {slowest:?}");
    assert!(opened < Duration::from_secs(2) && corrected < Duration::from_secs(1));
    assert!(slowest < Duration::from_millis(500));
}
