mod common;

use std::time::{Duration, Instant};

use common::{Card, cell, grey_reference, lab, paints_with, request, store_in, test_colours, tile};
use paint_core::{
    advice::{Target, Wanted, answer},
    catalogue::built_in,
    mixer::KubelkaMunk,
    render::{check_picture, colour_sheet_svg, comparison_svg, overview_svg, to_png},
};

fn time_for(count: usize) -> Duration {
    let codes: Vec<_> = built_in()
        .iter()
        .filter(|p| p.product_type.is_mixable() && p.chart_colour.is_some() && !p.discontinued)
        .map(|p| p.code.as_str())
        .take(100)
        .collect();
    assert_eq!(codes.len(), 100);
    let paints = paints_with(&codes);
    let colours = test_colours().into_iter().rev().take(count);
    let targets = colours.enumerate().map(|(n, rgb)| Target {
        name: format!("colour {n}"),
        wanted: Wanted::Colour(lab(rgb)),
    });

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
