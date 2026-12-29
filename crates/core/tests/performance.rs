mod common;

use std::time::{Duration, Instant};

use common::{
    Card, cell, grey_reference, lab, outline, paints_with, picture, request, store_in,
    test_colours, tile, tones,
};
use paint_core::{
    advice::{Target, Wanted, answer},
    catalogue::{ResolvedPaint, built_in},
    colour::Lab,
    mixer::KubelkaMunk,
    plan::plan,
    render::{
        area_picture, check_picture, colour_sheet_svg, comparison_svg, overview_svg, plan_svg,
        to_png,
    },
};
use serde_json::json;

fn a_hundred_mixable_paints() -> Vec<ResolvedPaint> {
    let codes: Vec<_> = built_in()
        .iter()
        .filter(|p| p.product_type.is_mixable() && p.chart_colour.is_some() && !p.discontinued)
        .map(|p| p.code.as_str())
        .take(100)
        .collect();
    assert_eq!(codes.len(), 100);
    paints_with(&codes)
}

fn time_for(count: usize) -> Duration {
    let paints = a_hundred_mixable_paints();
    let colours = test_colours().into_iter().rev().take(count);
    let targets = colours
        .enumerate()
        .map(|(n, rgb)| Target::new(format!("colour {n}"), Wanted::Colour(lab(rgb))));

    let start = Instant::now();
    let report = answer(&KubelkaMunk, &paints, targets.collect());
    if count > 1 {
        to_png(&overview_svg(&report.results).unwrap()).unwrap();
    }
    for result in &report.results {
        to_png(&comparison_svg(result).unwrap()).unwrap();
    }
    let time = start.elapsed();
    println!("{count} targets: {time:?}");
    time
}

#[test]
#[ignore = "needs a release build"]
fn answers_in_time_with_100_mixable_paints() {
    assert!(time_for(1) <= Duration::from_secs(2));
    assert!(time_for(5) <= Duration::from_secs(5));
}

#[test]
#[ignore = "needs a release build"]
fn measures_a_large_photo_in_time() {
    let dir = tempfile::tempdir().unwrap();
    let cells: Vec<_> = (0..20).map(|n| cell(n % 5, n / 5 + 1)).collect();
    let colours = test_colours().into_iter().skip(30);
    let mut card = cells
        .iter()
        .zip(colours)
        .fold(Card::new(), |card, (area, rgb)| card.patch(*area, rgb))
        .patch(cell(0, 0), [190; 3]);
    card.size = (4000, 3000);
    let photo = card.save(dir.path(), "card.jpg");
    let codes = ["72.001", "72.005", "72.008", "72.021", "72.023"];
    let tiles = cells.iter().zip(codes.iter().cycle());
    let tiles: Vec<_> = tiles.map(|(area, code)| tile(*area, code)).collect();
    let request = request(&photo, vec![grey_reference(cell(0, 0), 190)], tiles);

    let start = Instant::now();
    let measurement = store_in(dir.path()).measure(&request).unwrap();
    check_picture(&measurement).unwrap();
    to_png(&colour_sheet_svg(&measurement).unwrap()).unwrap();
    let time = start.elapsed();
    println!("20 tiles in 12 megapixels: {time:?}");
    assert_eq!(measurement.tiles.len(), 20);
    assert!(time <= Duration::from_secs(5));
}

#[test]
#[ignore = "needs a release build"]
fn plans_a_miniature_in_time_with_100_mixable_paints() {
    let dir = tempfile::tempdir().unwrap();
    let vivid = |hue: f64| {
        let (a, b) = (90.0 * hue.cos(), 90.0 * hue.sin());
        let tone = |l: f64| (Lab::new(l, a, b), 1.0 / 3.0);
        tones(vec![tone(30.0), tone(50.0), tone(70.0)], 1.0)
    };
    let places: Vec<[f64; 4]> = (0..6)
        .map(|n| {
            let (x, y) = (f64::from(n % 2) / 2.0, f64::from(n / 2) / 3.0);
            [x, y, x + 0.5, y + 1.0 / 3.0]
        })
        .collect();
    let parts: Vec<_> = places
        .iter()
        .zip(0..)
        .map(|(place, n)| (*place, vivid(f64::from(n) * std::f64::consts::FRAC_PI_3)))
        .collect();
    let file = picture(dir.path(), "knight.png", (1500, 2000), &parts);
    let areas: Vec<_> = places
        .iter()
        .enumerate()
        .map(|(n, place)| json!({ "name": format!("area {n}"), "outlines": [outline(*place)] }))
        .collect();
    let request = serde_json::from_value(json!({ "picture": file, "areas": areas })).unwrap();
    let paints = a_hundred_mixable_paints();

    let start = Instant::now();
    let plan = plan(&KubelkaMunk, &paints, &request).unwrap();
    area_picture(&plan).unwrap();
    to_png(&plan_svg(&plan)).unwrap();
    let time = start.elapsed();
    println!("6 areas in 3 megapixels: {time:?}");
    assert!(plan.areas.iter().all(|a| a.steps.len() == 3));
    assert_eq!(plan.areas.len(), 6);
    assert!(time <= Duration::from_secs(10));
}
