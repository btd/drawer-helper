//! Times of SC-001. Only a release build is measured, because only that is used.

mod common;
#[path = "../../core/tests/models/mod.rs"]
mod shapes;

use std::{
    fs,
    time::{Duration, Instant},
};

use common::{
    core::{
        Card, cell,
        knight::{ARMOUR, CLOAK, on},
        store_in,
    },
    *,
};
use gpui_kit::{TestAppContext, test::TestWindowExt as _};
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
    for n in 0..11 {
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

    // The other previews are still being read.
    let mut slowest = Duration::ZERO;
    for n in 0..8 {
        let begin = Instant::now();
        screen.update(cx, |window, cx| {
            window.hover(format!("picture-side {n}"), cx)
        });
        screen.refresh(cx);
        slowest = slowest.max(begin.elapsed());
    }
    println!("slowest preview under the pointer {slowest:?}");
    assert!(slowest < Duration::from_millis(100));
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

/// SC-002 and SC-003, from pressing to the picture on screen.
#[cfg_attr(debug_assertions, ignore = "measures a release build")]
#[gpui_kit::test]
fn a_model_is_shown_and_turned_soon(cx: &mut TestAppContext) {
    let Some(folder) = std::env::var_os("PAINT_HELPER_MODEL") else {
        return println!("not measured without PAINT_HELPER_MODEL");
    };
    let knight = knight();
    let screen = start(cx, &data(&knight));
    screen.settle(cx);
    screen.click(cx, "new-project");
    screen.input(cx, "Vader");
    screen.click(cx, "from-model");
    let shown = |screen: &Screen, cx: &TestAppContext| {
        screen.desk.read_with(cx, |desk, _| desk.model_width())
    };
    let begin = Instant::now();
    let path = folder.into();
    screen
        .desk
        .update(cx, |desk, cx| desk.read_model(path, None, cx));
    screen.wait_until(cx, "the model", |s, cx| shown(s, cx).is_some_and(|w| w > 0));
    let first = begin.elapsed();
    screen.settle(cx);
    let sharp = shown(&screen, cx).unwrap();
    let mut slowest = [Duration::ZERO; 2];
    for _ in 0..8 {
        let begin = Instant::now();
        screen.click(cx, "turn-right");
        screen.wait_until(cx, "a turn", |s, cx| shown(s, cx).unwrap() < sharp);
        slowest[0] = slowest[0].max(begin.elapsed());
        let begin = Instant::now();
        screen.wait_until(cx, "a sharp view", |s, cx| shown(s, cx).unwrap() >= sharp);
        slowest[1] = slowest[1].max(begin.elapsed());
    }
    println!(
        "shown after {first:?}, turned after {:?}, sharp after {:?}",
        slowest[0], slowest[1]
    );
    assert!(first < Duration::from_secs(3));
    assert!(slowest[0] < Duration::from_millis(100) && slowest[1] < Duration::from_millis(300));
}

/// SC-004 of the highlights, from pressing to the pictures on screen.
#[cfg_attr(debug_assertions, ignore = "measures a release build")]
#[gpui_kit::test]
fn highlights_are_seen_at_once(cx: &mut TestAppContext) {
    let own = shapes::folder_with(&shapes::box_with_belt());
    let given = std::env::var_os("PAINT_HELPER_MODEL");
    let folder = given.map_or_else(|| own.path().to_owned(), Into::into);
    let knight = knight();
    let screen = start(cx, &data(&knight));
    screen.settle(cx);
    screen.click(cx, "new-project");
    screen.input(cx, "Vader");
    screen.click(cx, "from-model");
    screen.choose_files(cx, "choose-folder", &[folder]);
    for _ in 0..2 {
        screen.click(cx, "turn-left");
    }
    screen.settle(cx);
    screen.click(cx, "take-picture");
    screen.settle(cx);
    screen.click(cx, "model-done");
    screen.wait_for(cx, "New area");
    screen.settle(cx);
    // Most of the picture.
    screen.reach_and_press(cx, "tool-draw");
    for (x, y) in [(0.2, 0.2), (0.8, 0.2), (0.8, 0.8), (0.2, 0.8), (0.2, 0.2)] {
        screen.click_in(cx, "canvas", x, y);
    }
    screen.settle(cx);
    screen.reach_and_press(cx, "colour-from-paint");
    screen.input(cx, "72.021");
    let begin = Instant::now();
    screen.press(cx, "enter");
    screen.settle(cx);
    let small = begin.elapsed();
    if screen.shows(cx, "Show the others") || screen.shows(cx, "Show highlights") {
        screen.reach_and_press(cx, "show-highlights");
    }
    let mut slowest = Duration::ZERO;
    for card in ["layers", "dry-brush", "edges", "layers", "layers"] {
        screen.reach(cx, card);
        let begin = Instant::now();
        screen.press(cx, "space");
        screen.settle(cx);
        slowest = slowest.max(begin.elapsed());
    }
    println!("small pictures after {small:?}, a highlight after {slowest:?}");
    assert!(small < Duration::from_secs(1) && slowest < Duration::from_millis(500));
}

/// SC-002 of the effects, on a picture of 12 megapixels and after 500 strokes.
#[cfg_attr(debug_assertions, ignore = "measures a release build")]
#[gpui_kit::test]
fn effects_are_seen_at_once(cx: &mut TestAppContext) {
    let knight = knight();
    let photo = image::RgbImage::from_fn(4000, 4000, |x, y| {
        let wave = ((x * 7 + y * 3) % 97) as u8;
        image::Rgb([40 + wave, 60 + (x / 40) as u8, 80 + (y / 40) as u8])
    });
    let file = knight.file("large.jpg");
    photo.save(&file).unwrap();
    let areas = json!([on("large", "cloak", CLOAK), on("large", "armour", ARMOUR)]);
    let request = knight.request(json!([{ "label": "large", "file": file }]), areas);
    let stored = knight.save_as("Knight", &request).unwrap();
    let screen = open(cx, &knight, &stored);
    screen.settle(cx);

    screen.reach(cx, "add-effect");
    let begin = Instant::now();
    screen.press(cx, "enter");
    screen.settle(cx);
    let small = begin.elapsed();
    screen.reach_and_press(cx, "add-mud");
    screen.settle(cx);
    let mut stroke = |screen: &Screen, y: f64| {
        let begin = Instant::now();
        screen.brush(cx, [0.1, y], [0.9, y]);
        begin.elapsed()
    };
    let first = stroke(&screen, 0.3);
    let next = stroke(&screen, 0.5);
    screen.desk.update(cx, |desk, _| {
        let own = desk.state.brushing_mut().unwrap();
        for n in 0..500 {
            let y = 0.05 + 0.0018 * f64::from(n);
            own.stroke(&[[0.1, y], [0.5, 1.0 - y], [0.9, y]], 0.03);
        }
    });
    screen.brush(cx, [0.1, 0.6], [0.9, 0.6]);
    let begin = Instant::now();
    screen.brush(cx, [0.1, 0.7], [0.9, 0.7]);
    let last = begin.elapsed();
    println!(
        "small pictures after {small:?}, strokes after {first:?}, {next:?}, 500 later {last:?}"
    );
    assert!(small < Duration::from_secs(1));
    assert!(first.max(next).max(last) < Duration::from_millis(500));
}

#[cfg_attr(debug_assertions, ignore = "measures a release build")]
#[gpui_kit::test]
fn files_and_copied_pictures_are_taken_at_once(cx: &mut TestAppContext) {
    let knight = knight();
    let detailed = image::RgbImage::from_fn(3840, 2160, |x, y| {
        let wave = ((x * 7 + y * 3) % 97) as u8;
        image::Rgb([40 + wave, 60 + (x / 40) as u8, 80 + (y / 40) as u8])
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    let format = image::ImageFormat::Png;
    detailed.write_to(&mut bytes, format).unwrap();
    let screen = start(cx, &data(&knight));
    screen.settle(cx);

    let begin = Instant::now();
    screen.drag_over(cx, &["render.png".into()]);
    let message = begin.elapsed();
    screen.sees(cx, &["Drop to start a new project"]);
    screen.drag_away(cx);

    let copied = gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, bytes.into_inner());
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_image(&copied));
    let key = if cfg!(target_os = "macos") {
        "cmd-v"
    } else {
        "ctrl-v"
    };
    let begin = Instant::now();
    screen.press(cx, key);
    let answer = begin.elapsed();
    screen.settle(cx);
    let accepted = begin.elapsed();
    screen.sees(cx, &["Pasted picture"]);
    println!("message after {message:?}, answer after {answer:?}, accepted after {accepted:?}");
    assert!(message < Duration::from_millis(100) && answer < Duration::from_millis(100));
    assert!(accepted < Duration::from_secs(1));
}

/// Each of them has its own picture, so most frames have to draw some.
#[cfg_attr(debug_assertions, ignore = "measures a release build")]
#[gpui_kit::test]
fn scrolling_through_metallics_and_effects_is_smooth(cx: &mut TestAppContext) {
    let knight = knight();
    let all = store_in(&data(&knight)).paints().unwrap();
    let has_look = all.iter().filter(|p| !p.look.is_flat());
    let chosen: Vec<_> = has_look.take(200).map(|p| p.code.as_str()).collect();
    assert_eq!(chosen.len(), 200);
    own(&knight, &chosen);
    let screen = shelf(cx, &data(&knight));
    screen.settle(cx);
    let mut slowest = Duration::ZERO;
    for _ in chosen {
        let begin = Instant::now();
        screen.press(cx, "tab");
        slowest = slowest.max(begin.elapsed());
    }
    println!("slowest step in a list of 200 {slowest:?}");
    assert!(slowest < Duration::from_millis(100));
}
