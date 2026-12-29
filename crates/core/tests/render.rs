mod common;

use common::paints_with;
use paint_core::{
    advice::{Target, TargetResult, Wanted, answer},
    catalogue::ResolvedPaint,
    colour::{Colour, Lab, screen_hex},
    mixer::KubelkaMunk,
    render::{comparison_svg, overview_svg, to_png},
};

fn ask(paints: &[ResolvedPaint], targets: &[(&str, Lab)]) -> Vec<TargetResult> {
    let targets = targets.iter().map(|(name, lab)| Target {
        name: (*name).into(),
        wanted: Wanted::Colour(*lab),
    });
    answer(&KubelkaMunk, paints, targets.collect()).results
}

fn hex(text: &str) -> Lab {
    Colour::Hex(text.into()).lab()
}

fn size(png: &[u8]) -> (u32, u32) {
    assert_eq!(&png[1..4], b"PNG");
    let number = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
    (number(16), number(20))
}

/// Joins the text of all labels, so wrapped lines do not matter.
fn labels(svg: &str) -> String {
    let texts = svg.lines().filter(|l| l.starts_with("<text"));
    let inner = |l: &str| l[l.find('>').unwrap() + 1..l.rfind("</text>").unwrap()].to_owned();
    texts.map(inner).collect::<Vec<_>>().join(" ")
}

#[test]
fn shows_target_recipes_and_paint_to_buy_in_colour_and_grey() {
    let paints = paints_with(&["72.001", "72.051"]);
    let result = ask(&paints, &[("cloak", hex("#C4202B"))]).remove(0);
    let suggested = result.suggested.as_ref().unwrap();
    let svg = comparison_svg(&result).unwrap();
    let text = labels(&svg);

    let recipes: Vec<_> = result
        .recommended
        .iter()
        .chain(&result.alternatives)
        .collect();
    for expected in [
        "Target",
        "cloak",
        "Best available mix",
        "To buy",
        "not owned",
    ] {
        assert!(text.contains(expected), "{expected} missing in {text}");
    }
    assert!(text.contains(&suggested.paint.label()));
    for ingredient in recipes.iter().flat_map(|r| &r.ingredients) {
        assert!(text.contains(&ingredient.paint.name));
    }
    let mut colours = vec![hex("#C4202B"), suggested.paint.lab().unwrap()];
    colours.extend(recipes.iter().map(|r| r.predicted));
    for colour in &colours {
        assert!(svg.contains(&screen_hex(*colour)));
        assert!(svg.contains(&screen_hex(Lab::new(colour.l, 0.0, 0.0))));
    }
    let count = |text: &str| svg.matches(text).count();
    assert_eq!(count("url(#shade)"), 2 * colours.len());
    assert_eq!(count("url(#light)"), 2 * colours.len());

    let (width, height) = size(&to_png(&svg).unwrap());
    assert_eq!(width as usize, 40 + 260 * colours.len());
    assert!(height > 400);
}

#[test]
fn marks_colours_a_screen_cannot_show() {
    let paints = paints_with(&["72.001"]);
    let result = ask(&paints, &[("glow", Lab::new(60.0, -90.0, 0.0))]).remove(0);
    assert!(labels(&comparison_svg(&result).unwrap()).contains("approximate on screen"));
}

#[test]
fn long_and_special_names_stay_readable() {
    let paints = paints_with(&["72.001"]);
    let name = format!("<b> & \"Mörk\" {}", "x".repeat(80));
    let result = ask(&paints, &[(&name, hex("#808080"))]).remove(0);
    let svg = comparison_svg(&result).unwrap();
    assert!(svg.contains("&lt;b&gt; &amp; &quot;Mörk&quot;"));
    to_png(&svg).unwrap();
}

#[test]
fn text_is_drawn_with_the_built_in_font() {
    let svg = |text| {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="90" height="30" font-family="Noto Sans"><text y="20">{text}</text></svg>"#
        )
    };
    assert_ne!(to_png(&svg("Mörk 3")).unwrap(), to_png(&svg("")).unwrap());
}

#[test]
fn the_overview_has_a_row_for_every_named_target() {
    let paints = paints_with(&["72.001", "72.051"]);
    let results = ask(
        &paints,
        &[("cloak", hex("#808080")), ("trim", hex("#C4202B"))],
    );
    let svg = overview_svg(&results).unwrap();
    let text = labels(&svg);
    assert!(text.contains("cloak") && text.contains("trim") && !text.contains("Alternative"));
    assert_eq!(size(&to_png(&svg).unwrap()).0, 40 + 2 * 3 * 260);
}

#[test]
fn a_target_without_a_colour_has_no_image() {
    let paints = paints_with(&[]);
    let varnish = paints.iter().find(|p| p.code == "70.510").unwrap().clone();
    assert!(varnish.colour().is_none());
    let target = Target {
        name: "varnish".into(),
        wanted: Wanted::Paint(varnish),
    };
    let results = answer(&KubelkaMunk, &paints, vec![target]).results;
    assert!(comparison_svg(&results[0]).is_none());
    assert!(overview_svg(&results).is_none());
}
