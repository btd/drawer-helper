mod common;

use std::time::{Duration, Instant};

use common::{lab, paints_with, test_colours};
use paint_core::{
    advice::{Target, Wanted, answer},
    catalogue::built_in,
    mixer::KubelkaMunk,
    render::{comparison_svg, overview_svg, to_png},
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
