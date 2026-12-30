mod common;

use common::{cell, paints_with, tile};
use image::RgbImage;
use paint_core::{
    advice::{Target, TargetResult, Wanted, answer},
    catalogue::ResolvedPaint,
    colour::{Colour, Lab, delta_e, screen_hex},
    measure::Measurement,
    mixer::KubelkaMunk,
    photo::Picture,
    plan::{PaintPlan, Tones, plan},
    point::{Point, PointPicture},
    render::{
        area_outlines_svg, area_picture, check_picture, colour_sheet_svg, comparison_svg,
        grey_copy, outlines_svg, overview, overview_side, overview_svg, painted, plan_svg,
        point_picture, points_svg, to_png,
    },
};

fn ask(paints: &[ResolvedPaint], targets: &[(&str, Lab)]) -> Vec<TargetResult> {
    let targets = targets
        .iter()
        .map(|(name, lab)| Target::new(*name, Wanted::Colour(*lab)));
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
    let target = Target::new("varnish", Wanted::Paint(varnish));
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

// Pictures of a plan

/// A picture with a cloak, a flat plate with a metallic on it, and a small belt.
fn planned(size: (u32, u32)) -> PaintPlan {
    let dir = tempfile::tempdir().unwrap();
    let tone = |l: f64| (Lab::new(l, 5.0, -20.0), 1.0 / 3.0);
    let shaded = || common::tones(vec![tone(30.0), tone(45.0), tone(60.0)], 0.5);
    let (cloak, plate) = ([0.1, 0.1, 0.5, 0.9], [0.5, 0.1, 0.8, 0.9]);
    let (belt, gem) = ([0.1, 0.45, 0.2, 0.55], [0.81, 0.1, 0.811, 0.101]);
    let parts = [
        (cloak, shaded()),
        (plate, common::even(Lab::new(70.0, 0.0, 0.0))),
        (belt, common::even(Lab::new(35.0, 15.0, 20.0))),
    ];
    let picture = common::picture(dir.path(), "knight.png", size, &parts);
    let request = serde_json::json!({ "picture": picture, "areas": [
        { "name": "cloak <blue> & more", "outlines": [common::outline(cloak)] },
        { "name": "plate", "outlines": [common::outline(plate)], "surface": "flat",
          "colours": { "base": "#A0522D" } },
        { "name": "belt", "outlines": [common::outline(belt)], "surface": "textured" },
        { "name": "sword", "share": 0.1, "paint": { "vendor": "Vallejo", "code": "72.054" } },
        { "name": "gem", "outlines": [common::outline(gem)] },
    ]});
    let request = serde_json::from_value(request).unwrap();
    plan(&KubelkaMunk, &paints_with(&common::SHELF), &request).unwrap()
}

/// Attributes of all elements that start with this text.
fn numbers(svg: &str, element: &str, attributes: [&str; 3]) -> Vec<[f64; 3]> {
    svg.lines()
        .filter(|l| l.starts_with(element) && !l.contains("url(#"))
        .map(|line| {
            attributes.map(|name| {
                let start = line.find(&format!(" {name}=\"")).unwrap() + name.len() + 3;
                line[start..].split('"').next().unwrap().parse().unwrap()
            })
        })
        .collect()
}

#[test]
fn the_area_picture_outlines_and_names_every_area() {
    let plan = planned((600, 900));
    let svg = area_outlines_svg(&plan.pictures[0]);
    let text = labels(&svg);
    for name in ["cloak &lt;blue&gt; &amp; more", "plate", "belt"] {
        assert!(text.contains(name), "{name} missing in {text}");
    }
    assert!(!text.contains("sword") && !text.contains("gem"), "{text}");
    assert_eq!(svg.matches("class=\"area\"").count(), 3);
}

#[test]
fn a_cut_to_a_hole_is_not_drawn() {
    let mut plan = planned((600, 900));
    let shown = &mut plan.pictures[0];
    shown.outlined.truncate(1);
    let corners = |all: &[[f64; 2]]| all.iter().map(|c| c.to_vec()).collect();
    let outside = [[0.1, 0.1], [0.9, 0.1], [0.9, 0.9], [0.1, 0.9]];
    let hole = [[0.3, 0.3], [0.3, 0.6], [0.6, 0.6], [0.6, 0.3], [0.3, 0.3]];
    let joined = [&outside[..1], &hole[..], &outside[..]].concat();
    shown.outlined[0].outlines = vec![corners(&joined)];
    let svg = area_outlines_svg(shown);
    let line = svg.lines().find(|l| l.contains(r#"class="area""#)).unwrap();
    assert_eq!(
        (line.matches('M').count(), line.matches('Z').count()),
        (2, 2)
    );
    assert_eq!(line.matches('L').count(), 6, "{line}");
}

#[test]
fn the_area_picture_has_a_greyscale_copy_of_equal_lightness() {
    for (picture, beside) in [
        ((600, 900), true),
        ((3000, 1500), false),
        ((120, 180), true),
    ] {
        let plan = planned(picture);
        let jpeg = area_picture(&plan.pictures[0]).unwrap();
        let image = image::load_from_memory(&jpeg).unwrap().into_rgb8();
        let (width, height) = image.dimensions();
        assert!((300..=1200).contains(&width), "{width}");
        // A place on the plate away from outlines and names, in both copies.
        let (copy_x, copy_y) = if beside {
            (width / 2, 0)
        } else {
            (0, height / 2)
        };
        let (own_width, own_height) = (width - copy_x, height - copy_y);
        let at = |x: f64, y: f64| {
            let (x, y) = (f64::from(own_width) * x, f64::from(own_height) * y);
            (x as u32, y as u32)
        };
        let (x, y) = at(0.8, 0.8);
        let pixel = |x, y| common::lab(image.get_pixel(x, y).0);
        let (colour, grey) = (pixel(x, y), pixel(x + copy_x, y + copy_y));
        assert!((colour.l - 70.0).abs() < 3.0, "{colour:?}");
        assert!((grey.l - colour.l).abs() < 2.0, "{grey:?} {colour:?}");
        let (x, y) = at(0.35, 0.8);
        let grey = pixel(x + copy_x, y + copy_y);
        assert!(grey.a.abs() < 2.0 && grey.b.abs() < 2.0, "{grey:?}");
    }
}

#[test]
fn the_bar_has_true_proportions_in_colour_and_grey() {
    let plan = planned((600, 900));
    let svg = plan_svg(&plan);
    let bars = numbers(&svg, "<rect class=\"bar\"", ["x", "width", "height"]);
    assert_eq!(bars.len(), 2 * plan.areas.len());
    let all: f64 = plan.areas.iter().map(|a| a.share).sum();
    let full: f64 = bars[..4].iter().map(|b| b[1]).sum();
    for (area, bar) in plan.areas.iter().zip(&bars) {
        assert!((bar[1] / full - area.share / all).abs() < 0.001);
    }
    let base = plan.areas[0].base_colour().unwrap();
    assert!(svg.contains(&screen_hex(base)));
    assert!(svg.contains(&screen_hex(Lab::new(base.l, 0.0, 0.0))));
}

#[test]
fn the_plan_shows_steps_in_painting_order_with_the_picture_colour() {
    let plan = planned((600, 900));
    let svg = plan_svg(&plan);
    let steps: Vec<_> = plan.areas.iter().flat_map(|a| &a.steps).collect();
    let circles: Vec<_> = svg
        .lines()
        .filter(|l| l.starts_with("<circle") && l.contains("fill=\"#"))
        .collect();
    let at = |colour: Lab| {
        let fill = format!("fill=\"{}\"", screen_hex(colour));
        circles.iter().position(|c| c.contains(&fill)).unwrap()
    };
    let cloak = &plan.areas[0].steps;
    let places: Vec<_> = cloak
        .iter()
        .map(|s| at(s.planned_colour.unwrap()))
        .collect();
    assert!(places.is_sorted(), "{places:?}");
    for step in &steps {
        if let Some(original) = step.original_colour {
            at(original);
            at(Lab::new(original.l, 0.0, 0.0));
        }
    }
    let text = labels(&svg);
    let order = ["Shadow", "Base", "Highlight"].map(|t| text.find(t).unwrap());
    assert!(order.is_sorted());
    for expected in [
        "Highlight (optional)",
        "worked out",
        "given",
        "in the picture",
        "flat",
        "textured",
        "small",
        "&lt;blue&gt;",
        "drop",
    ] {
        assert!(text.contains(expected), "{expected} missing in {text}");
    }
    let (width, _) = size(&to_png(&svg).unwrap());
    assert!(width <= 1700, "{width}");
}

#[test]
fn spheres_grow_with_the_share_between_two_limits() {
    let plan = planned((600, 900));
    let svg = plan_svg(&plan);
    let circles = numbers(&svg, "<circle", ["cx", "cy", "r"]);
    let largest = circles.iter().map(|c| c[2]).fold(0.0, f64::max);
    let radius = |name: &str| {
        let line = svg
            .lines()
            .position(|l| l.contains(name) && l.contains("%"))
            .unwrap();
        let after = svg.lines().skip(line).collect::<Vec<_>>().join("\n");
        numbers(&after, "<circle", ["cx", "cy", "r"])[0][2]
    };
    assert_eq!(radius("cloak"), largest);
    assert!(radius("belt") < radius("plate") && radius("belt") >= 30.0);
}

#[test]
fn a_metallic_without_a_usable_colour_is_drawn_without_one() {
    let plan = planned((600, 900));
    let svg = plan_svg(&plan);
    assert!(plan.areas[3].base_colour().is_none());
    let is_empty_bar = |l: &&str| l.contains("\"bar\"") && l.contains("fill=\"none\"");
    assert_eq!(svg.lines().filter(is_empty_bar).count(), 2);
    assert_eq!(svg.matches("class=\"unknown\"").count(), 2);
    assert!(!svg.contains("#DADADA"), "the chart colour of a metallic");
    assert!(labels(&svg).contains("colour not known"));
}

#[test]
fn ten_areas_have_outlines_in_different_colours() {
    let dir = tempfile::tempdir().unwrap();
    let grey = common::even(Lab::new(50.0, 0.0, 0.0));
    let file = common::picture(
        dir.path(),
        "a.png",
        (200, 100),
        &[([0.0, 0.0, 1.0, 1.0], grey)],
    );
    let place = |n: i32| [f64::from(n) / 10.0, 0.0, f64::from(n + 1) / 10.0, 1.0];
    let areas: Vec<_> = (0..10)
        .map(|n| serde_json::json!({ "name": format!("a{n}"), "outlines": [common::outline(place(n))] }))
        .collect();
    let request =
        serde_json::from_value(serde_json::json!({ "picture": file, "areas": areas })).unwrap();
    let plan = plan(&KubelkaMunk, &common::paints_with(&common::SHELF), &request).unwrap();
    let svg = area_outlines_svg(&plan.pictures[0]);
    let colours: std::collections::HashSet<_> = svg
        .lines()
        .filter(|line| line.contains(r#"class="area""#))
        .map(|line| line.split("stroke=\"").nth(1).unwrap().split('"').next())
        .collect();
    assert_eq!(colours.len(), 10);
}

#[test]
fn done_steps_are_marked_in_both_halves() {
    let mut plan = planned((600, 900));
    assert!(!plan_svg(&plan).contains("(done)"));
    plan.areas[0].steps[0].done = true;
    let svg = plan_svg(&plan);
    assert_eq!(svg.matches("class=\"done\"").count(), 2);
    assert!(labels(&svg).contains("Shadow (done)"));
    to_png(&svg).unwrap();
}

#[test]
fn a_paint_that_is_not_owned_is_named_in_the_plan() {
    let mut plan = planned((600, 900));
    let recipe = plan.areas[0].steps[0].result.recommended.as_mut().unwrap();
    recipe.ingredients[0].paint.owned = false;
    assert_eq!(labels(&plan_svg(&plan)).matches("(not owned)").count(), 1);
}

#[test]
fn one_area_alone_has_both_pictures() {
    let plan = planned((600, 900)).only("belt");
    assert_eq!((plan.areas.len(), plan.pictures.len()), (1, 1));
    let outlines = area_outlines_svg(&plan.pictures[0]);
    assert_eq!(outlines.matches("class=\"area\"").count(), 1);
    area_picture(&plan.pictures[0]).unwrap();
    let svg = plan_svg(&plan);
    assert!(labels(&svg).contains("belt") && !labels(&svg).contains("plate"));
    // A paint without outlines has no picture of its own.
    assert!(planned((600, 900)).only("sword").pictures.is_empty());
}

#[test]
fn a_viewed_picture_is_reduced_but_never_enlarged() {
    let dir = tempfile::tempdir().unwrap();
    for (given, shown) in [((3200, 1000), (1600, 500)), ((300, 400), (300, 400))] {
        let file = dir.path().join("a.png");
        image::RgbImage::new(given.0, given.1).save(&file).unwrap();
        let picture = paint_core::photo::Picture::open(&file).unwrap();
        let jpeg = paint_core::render::view_picture(&picture).unwrap();
        let image = image::load_from_memory(&jpeg).unwrap();
        assert_eq!((image.width(), image.height()), shown);
    }
}

#[test]
fn the_point_picture_marks_and_names_every_place() {
    let dir = tempfile::tempdir().unwrap();
    let blue = Lab::new(45.0, -2.0, -30.0);
    let parts = [([0.0, 0.0, 1.0, 1.0], common::even(blue))];
    let file = common::picture(dir.path(), "cape.png", (300, 600), &parts);
    let picture = Picture::open(&file).unwrap();
    let point = |name: &str, at| Point {
        name: name.into(),
        at,
        colour: picture.colour_at(at).unwrap(),
    };
    let points = vec![
        point("cape <base>", [0.5, 0.5]),
        point("cape shadow", [0.5, 0.51]),
        point("edge", [1.0, 0.0]),
    ];
    let shown = PointPicture {
        label: "found".into(),
        picture: picture.clone(),
        points,
    };
    let svg = points_svg(&shown);
    let text = labels(&svg);
    for name in ["cape &lt;base&gt;", "cape shadow", "edge"] {
        assert!(text.contains(name), "{name} missing in {text}");
    }
    assert!(svg.contains(&screen_hex(shown.points[0].colour)));

    let image = image::load_from_memory(&point_picture(&shown).unwrap()).unwrap();
    let (width, height) = (image.width(), image.height());
    assert_eq!((width, height), (600, 1200));
    // Names do not cover each other or leave the picture.
    let boxes = numbers(&svg, "<rect class=\"name\"", ["x", "y", "width"]);
    assert_eq!(boxes.len(), 3);
    for (n, [x, y, wide]) in boxes.iter().enumerate() {
        assert!(*x >= 0.0 && x + wide <= 600.0 && *y >= 0.0 && *y <= 1175.0);
        for [other_x, other_y, other_wide] in &boxes[n + 1..] {
            let apart = x + wide <= *other_x || other_x + other_wide <= *x;
            assert!(apart || (y - other_y).abs() >= 25.0);
        }
    }
}

#[test]
fn a_grey_copy_keeps_the_lightness_of_the_picture() {
    let colours = [[180, 40, 30], [20, 90, 200], [250, 240, 90], [0, 0, 0]];
    let picture = image::RgbImage::from_fn(4, 1, |x, _| image::Rgb(colours[x as usize]));
    let copy = grey_copy(&picture, &[]);
    assert_eq!(copy.dimensions(), picture.dimensions());
    for (own, grey) in picture.pixels().zip(copy.pixels()) {
        let (own, grey) = (common::lab(own.0), common::lab(grey.0));
        assert!((own.l - grey.l).abs() < 0.5, "{own:?} {grey:?}");
        assert!(grey.a.abs() < 0.1 && grey.b.abs() < 0.1, "{grey:?}");
    }
}

#[test]
fn a_grey_copy_shows_the_lightness_of_the_planned_colours() {
    let picture = image::RgbImage::from_pixel(100, 100, image::Rgb([180, 40, 30]));
    let part = |x0: f64, x1: f64| {
        let corners = [[x0, 0.0], [x1, 0.0], [x1, 1.0], [x0, 1.0]];
        vec![corners.map(|c| c.to_vec()).to_vec()]
    };
    let (left, middle) = (part(0.0, 0.5), part(0.4, 0.7));
    let areas = [
        (Lab::new(80.0, 40.0, -20.0), left.as_slice()),
        (Lab::new(20.0, 0.0, 30.0), middle.as_slice()),
    ];
    let copy = grey_copy(&picture, &areas);
    let at = |x: u32| common::lab(copy.get_pixel(x, 50).0);
    let own = common::lab([180, 40, 30]).l;
    // Where they overlap, the later one lies on top. Without an area, it is the picture.
    for (x, l) in [(20, 80.0), (45, 20.0), (60, 20.0), (90, own)] {
        assert!((at(x).l - l).abs() < 0.5, "{x}: {:?}", at(x));
        assert!(at(x).a.abs() < 0.1 && at(x).b.abs() < 0.1);
    }
}

fn everything() -> Vec<Vec<Vec<f64>>> {
    vec![
        [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]
            .map(|c| c.to_vec())
            .to_vec(),
    ]
}

#[test]
fn a_painted_area_has_the_planned_colours_with_its_light_and_shadow() {
    let ramp = image::RgbImage::from_fn(200, 10, |x, _| image::Rgb([(30 + x) as u8; 3]));
    let tones = Tones {
        shadow: Some(hex("#200808")),
        base: hex("#A02020"),
        highlight: Some(hex("#F09070")),
    };
    let area = everything();
    let copy = painted(&ramp, &[(tones, &area)]);
    let at = |x: u32| common::lab(copy.get_pixel(x, 5).0);
    let near = |x: u32, wanted: Lab| {
        let off = delta_e(at(x), wanted);
        assert!(off < 1.5, "{x}: {off}");
    };
    near(0, tones.shadow.unwrap());
    near(100, tones.base);
    near(199, tones.highlight.unwrap());
    for x in 1..200 {
        assert!(at(x).l + 0.6 >= at(x - 1).l, "lighter to the right: {x}");
    }
}

#[test]
fn one_colour_keeps_the_shape_and_a_flat_area_stays_flat() {
    let area = everything();
    let blue = Tones::plain(hex("#2040A0"));
    let ramp = image::RgbImage::from_fn(200, 10, |x, _| image::Rgb([(30 + x) as u8; 3]));
    let copy = painted(&ramp, &[(blue, &area)]);
    let at = |x: u32| common::lab(copy.get_pixel(x, 5).0);
    assert!(at(0).l + 10.0 < at(100).l && at(100).l + 5.0 < at(199).l);

    let flat = image::RgbImage::from_fn(20, 20, |x, y| image::Rgb([128 + ((x + y) % 2) as u8; 3]));
    let copy = painted(&flat, &[(blue, &area)]);
    for pixel in copy.pixels() {
        assert!(delta_e(common::lab(pixel.0), blue.base) < 1.0, "{pixel:?}");
    }

    let black = painted(&ramp, &[(Tones::plain(hex("#101010")), &area)]);
    assert!(
        common::lab(black.get_pixel(199, 5).0).l < 15.0,
        "black stays black"
    );

    let white = painted(&ramp, &[(Tones::plain(hex("#FFFFFF")), &area)]);
    let at = |x: u32| common::lab(white.get_pixel(x, 5).0).l;
    assert!(at(100) + 5.0 < at(195), "white shows its shape");
    assert!(at(195) > 98.0);
}

#[test]
fn only_the_areas_are_painted_and_the_later_one_lies_on_top() {
    let picture = image::RgbImage::from_pixel(100, 10, image::Rgb([128; 3]));
    let part = |x0: f64, x1: f64| {
        let corners = [[x0, 0.0], [x1, 0.0], [x1, 1.0], [x0, 1.0]];
        vec![corners.map(|c| c.to_vec()).to_vec()]
    };
    let (left, middle) = (part(0.0, 0.5), part(0.4, 0.7));
    let (red, green) = (Tones::plain(hex("#A02020")), Tones::plain(hex("#208020")));
    let copy = painted(&picture, &[(red, &left), (green, &middle)]);
    let near = |x: u32, wanted: Lab| {
        assert!(
            delta_e(common::lab(copy.get_pixel(x, 5).0), wanted) < 1.0,
            "{x}"
        );
    };
    near(10, red.base);
    near(45, green.base);
    near(65, green.base);
    assert_eq!(copy.get_pixel(90, 5).0, [128; 3]);
    assert_eq!(painted(&picture, &[(red, &[])]), picture);
    // What has no paint yet is grey, like primer.
    let render = image::RgbImage::from_pixel(100, 10, image::Rgb([180, 40, 30]));
    let copy = painted(&render, &[(green, &middle)]);
    assert_eq!(
        copy.get_pixel(90, 5),
        grey_copy(&render, &[]).get_pixel(90, 5)
    );
}

#[test]
fn the_overview_shows_every_picture_and_the_colours_of_every_area() {
    let picture = |side: u32, grey: u8| RgbImage::from_pixel(side, side, image::Rgb([grey; 3]));
    let tones = Tones {
        shadow: Some(hex("#101010")),
        base: hex("#C02020"),
        highlight: None,
    };
    let areas = [("eye".to_owned(), Some(tones)), ("gem".to_owned(), None)];
    let side = overview_side(2);
    let pictures = [
        ("front".to_owned(), picture(side, 40)),
        ("back".to_owned(), picture(side / 2, 220)),
    ];
    let shown = overview(&pictures, &areas).unwrap();
    let shown = image::load_from_memory(&shown).unwrap().to_rgb8();
    assert_eq!(shown.width(), 1600);
    assert!(shown.height() > side + 90);
    let is_near = |x: u32, y: u32, own: [u8; 3]| {
        let there = shown.get_pixel(x, y).0;
        assert!(
            there.iter().zip(own).all(|(a, b)| a.abs_diff(b) <= 6),
            "{there:?} at {x}, {y}"
        );
    };
    is_near(side / 2, side / 2, [40; 3]);
    is_near(side + side / 2, side / 2, [220; 3]);
    // The first band is below: a third is shadow, the rest is base.
    let band = side + 80;
    is_near(60, band, [16; 3]);
    is_near(300, band, [192, 32, 32]);

    let without = overview(&[], &areas).unwrap();
    assert!(image::load_from_memory(&without).unwrap().height() < 200);
}
