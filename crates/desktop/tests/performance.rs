//! Times of SC-001. Only a release build is measured, because only that is used.

mod common;

use std::{
    fs,
    time::{Duration, Instant},
};

use common::{
    core::knight::{CLOAK, on},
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
