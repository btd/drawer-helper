mod common;

use common::{cell, paints_with, tile};
use paint_core::{
    advice::{Target, TargetResult, Wanted, answer},
    catalogue::ResolvedPaint,
    colour::{Colour, Lab, screen_hex},
    measure::Measurement,
    mixer::KubelkaMunk,
    render::{check_picture, colour_sheet_svg, comparison_svg, outlines_svg, overview_svg, to_png},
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

// Pictures of a measured photo

fn measured() -> Measurement {
    let dir = tempfile::tempdir().unwrap();
    let mut card = common::Card::new()
        .patch(cell(1, 1), [190; 3])
        .patch(cell(2, 1), [30, 90, 160])
        .patch(cell(3, 1), [200, 30, 40])
        .patch(cell(2, 2), [1, 1, 1])
        .patch(cell(3, 2), [90, 140, 60]);
    card.size = (2500, 2500);
    let path = card.save(dir.path(), "card.png");
    let mut unsure = tile(cell(3, 1), "72.008");
    unsure.paint = None;
    let tiles = vec![
        tile(cell(2, 1), "72.021"),
        unsure,
        tile(cell(2, 2), "72.051"),
        // A varnish without a chart colour.
        tile(cell(3, 2), "70.510"),
    ];
    let references = vec![common::grey_reference(cell(1, 1), 190)];
    common::store_in(dir.path())
        .measure(&common::request(&path, references, tiles))
        .unwrap()
}

#[test]
fn the_check_picture_outlines_every_tile() {
    let m = measured();
    let text = labels(&outlines_svg(&m));
    for expected in ["72.021", "?", "72.051", "70.510", "reference"] {
        assert!(text.contains(expected), "{expected} missing in {text}");
    }
    let svg = outlines_svg(&m);
    for class in ["measured", "unsure", "not-measured", "reference"] {
        assert!(svg.contains(&format!("class=\"{class}\"")), "{class}");
    }

    let jpeg = check_picture(&m).unwrap();
    let picture = image::load_from_memory_with_format(&jpeg, image::ImageFormat::Jpeg)
        .unwrap()
        .to_rgb8();
    // Cropped to cells 1 to 3 across and 1 to 2 down, and made smaller.
    assert_eq!(picture.width(), 1200);
    assert!(picture.height() < 1000, "{}", picture.height());
    // The middle of the first tile still shows the photo.
    let blue = (0..picture.width()).any(|x| {
        let p = picture.get_pixel(x, picture.height() / 4).0;
        p[2] > 140 && p[0] < 60
    });
    assert!(blue);
}

#[test]
fn the_colour_sheet_compares_measured_and_chart_colour() {
    let m = measured();
    let svg = colour_sheet_svg(&m).unwrap();
    let text = labels(&svg);
    for expected in [
        "72.021 Magic Blue",
        "measured",
        "chart",
        "unsure",
        "70.510",
        "no chart colour",
    ] {
        assert!(text.contains(expected), "{expected} missing in {text}");
    }
    assert!(!text.contains("72.051"));
    let blue = &m.tiles[0];
    assert!(svg.contains(&screen_hex(blue.colour.unwrap())));
    assert!(
        svg.contains(&screen_hex(
            blue.paint
                .as_ref()
                .unwrap()
                .chart_colour
                .as_ref()
                .unwrap()
                .lab()
        ))
    );
    // Two spheres for the blue, one each for the unsure tile and the varnish.
    assert_eq!(svg.matches("url(#shade)").count(), 4);
    to_png(&svg).unwrap();
}
