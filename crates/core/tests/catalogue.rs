use std::collections::HashSet;

use paint_core::{
    catalogue::{
        CataloguePaint, ColourUsed, Lookup, PaintRef, ProductType, ResolvedPaint, built_in,
        by_last_digits, in_use_only, look_up, search,
    },
    colour::screen_hex,
    look::Look,
    shelf::Shelf,
};

fn paints() -> Vec<ResolvedPaint> {
    Shelf::default().resolve(built_in())
}

fn by_code(code: &str) -> PaintRef {
    PaintRef {
        code: Some(code.into()),
        ..Default::default()
    }
}

fn by_name(name: &str) -> PaintRef {
    PaintRef {
        vendor: Some("vallejo".into()),
        name: Some(name.into()),
        ..Default::default()
    }
}

#[test]
fn every_paint_has_its_own_code() {
    let codes: HashSet<_> = built_in().iter().map(|p| (&p.vendor, &p.code)).collect();
    assert_eq!(codes.len(), built_in().len());
}

#[test]
fn covers_every_product_type_the_sources_have() {
    let found: HashSet<_> = built_in().iter().map(|p| p.product_type).collect();
    for kind in ProductType::ALL {
        assert_eq!(
            found.contains(&kind),
            kind != ProductType::Satin,
            "{kind:?}"
        );
    }
}

#[test]
fn current_game_color_paints_have_a_colour() {
    let game: Vec<_> = built_in()
        .iter()
        .filter(|p| p.range == "Game Color" && !p.discontinued)
        .collect();
    assert_eq!(game.len(), 80);
    assert!(game.iter().all(|p| p.chart_colour.is_some()));
}

#[test]
fn names_have_no_broken_letters() {
    for p in built_in() {
        assert!(!p.name.contains(['\u{fb01}', '\u{fb02}']), "{}", p.name);
    }
}

#[test]
fn finds_one_paint_by_code_or_name() {
    let paints = paints();
    for wanted in [by_code("72.021"), by_code("72021"), by_name("verdigris")] {
        assert!(
            matches!(look_up(&paints, &wanted), Lookup::One(_)),
            "{wanted}"
        );
    }
}

#[test]
fn lists_every_match_for_an_ambiguous_name() {
    let paints = paints();
    let Lookup::Several(found) = look_up(&paints, &by_name("Black")) else {
        panic!("expected several matches");
    };
    assert!(found.len() > 2 && found.iter().all(|p| p.name == "Black"));
}

#[test]
fn suggests_similar_paints_for_an_unknown_one() {
    let paints = paints();
    let Lookup::None(closest) = look_up(&paints, &by_name("Majic Blue")) else {
        panic!("expected no match");
    };
    assert!(closest.iter().any(|p| p.code == "72.021"));
    let wrong_name = PaintRef {
        code: Some("72.021".into()),
        ..by_name("Dead White")
    };
    assert!(matches!(look_up(&paints, &wrong_name), Lookup::None(_)));
}

#[test]
fn lists_large_primer_bottles_like_the_small_ones() {
    let paint = |code: &str| built_in().iter().find(|p| p.code == code);
    for (small, name) in [("70.600", "White"), ("70.601", "Grey"), ("70.602", "Black")] {
        let small = paint(small).unwrap();
        for prefix in ["73", "74"] {
            let code = small.code.replace("70", prefix);
            let large = paint(&code).unwrap_or_else(|| panic!("{code} missing"));
            assert_eq!(large.name, name);
            assert_eq!(large.product_type, ProductType::Primer);
            assert_eq!(large.chart_colour, small.chart_colour);
            assert!(!large.discontinued);
        }
    }
}

#[test]
fn finds_a_paint_by_its_last_digits() {
    let found = |owned: &[&str], typed: &str| -> (usize, String) {
        let mut paints = paints();
        for paint in &mut paints {
            paint.owned = owned.contains(&paint.code.as_str());
        }
        match by_last_digits(&paints, typed) {
            Lookup::One(paint) => (1, paint.code.clone()),
            Lookup::Several(found) => (found.len(), String::new()),
            Lookup::None(_) => (0, String::new()),
        }
    };
    let one = |code: &str| (1, code.to_owned());
    let own = ["72.021", "72.121", "72.008", "73.201"];
    assert_eq!(found(&own, "008"), one("72.008"));
    assert_eq!(found(&own, " 08 "), one("72.008"));
    assert_eq!(found(&own, "021"), one("72.021"));
    assert_eq!(found(&own, "21").0, 2);
    assert_eq!(found(&own, "72 021"), one("72.021"));
    assert_eq!(found(&own, "72.023"), one("72.023"));
    assert_eq!(found(&[], "2.121"), one("72.121"));
    assert!(found(&[], "021").0 > 1);
    for unknown in ["1", "", "x", "99999", "Black"] {
        assert_eq!(found(&own, unknown).0, 0, "{unknown}");
    }
}

#[test]
fn ranges_for_the_airbrush_have_one_type() {
    let airbrush = [
        "Game Air",
        "Model Air",
        "Mecha Color",
        "Mecha Color Fluorescent",
        "Mecha Color Metallic",
        "Premium Airbrush Color",
        "True Metallic Metal Airbrush",
    ];
    let paints = built_in().iter();
    let is_airbrush = |p: &&CataloguePaint| p.product_type == ProductType::Airbrush;
    assert_eq!(paints.clone().filter(is_airbrush).count(), 451);
    for paint in paints {
        let expected = airbrush.contains(&paint.range.as_str());
        assert_eq!(is_airbrush(&paint), expected, "{paint:?}");
    }
    let speed = built_in()
        .iter()
        .filter(|p| p.range.starts_with("Xpress Color"));
    assert!(speed.clone().count() == 60);
    assert!(
        speed
            .clone()
            .all(|p| p.product_type == ProductType::Speedpaint)
    );
}

#[test]
fn a_name_finds_owned_paints_and_used_types_first() {
    let mut paints = paints();
    let named = |paints: &[ResolvedPaint]| match look_up(paints, &by_name("Wolf Grey")) {
        Lookup::One(paint) => vec![paint.code.clone()],
        Lookup::Several(found) => found.iter().map(|p| p.code.clone()).collect(),
        Lookup::None(_) => vec![],
    };
    // The one for the airbrush is left out.
    assert_eq!(named(&paints), ["28.020", "72.047"]);
    for paint in &mut paints {
        paint.owned = paint.code == "72.047";
    }
    assert_eq!(named(&paints), ["72.047"]);

    let airbrush = paints.iter().find(|p| !p.in_use).unwrap().code.clone();
    assert!(matches!(
        look_up(&paints, &by_code(&airbrush)),
        Lookup::One(_)
    ));
}

#[test]
fn a_code_of_the_shop_is_the_same_as_the_printed_one() {
    let mut paints = paints();
    paints[0].vendor = "The Army Painter".into();
    paints[0].code = "WP3001".into();
    for code in ["WP3001", "wp3001p", "WP 3001P"] {
        assert!(
            matches!(look_up(&paints, &by_code(code)), Lookup::One(_)),
            "{code}"
        );
        assert!(paints[0].is_same("the army painter", code));
        assert_eq!(search(&paints, code).len(), 1, "{code}");
    }
    for typed in ["3001", "3001P", "wp3001p"] {
        assert!(
            matches!(by_last_digits(&paints, typed), Lookup::One(_)),
            "{typed}"
        );
    }
}

#[test]
fn types_that_are_not_used_are_counted_apart() {
    let paints = paints();
    let all = search(&paints, "wolf grey");
    let (used, left_out) = in_use_only(all.clone());
    assert!(left_out > 0 && used.iter().all(|p| p.in_use));
    assert_eq!(used.len() + left_out, all.len());
}

#[test]
fn every_warpaints_fanatic_paint_is_found() {
    const MAKER: &str = "the army painter";
    let paints = paints();
    let of_maker: Vec<_> = paints
        .iter()
        .filter(|p| p.vendor == "The Army Painter")
        .collect();
    assert_eq!(of_maker.len(), 216);
    assert_eq!(paints.len() - of_maker.len(), 1414);
    let count = |kind| of_maker.iter().filter(|p| p.product_type == kind).count();
    let counts = [
        (ProductType::Matte, 162),
        (ProductType::Metallic, 18),
        (ProductType::Wash, 17),
        (ProductType::Effect, 13),
        (ProductType::Varnish, 2),
        (ProductType::Primer, 1),
        (ProductType::Other, 3),
    ];
    for (kind, expected) in counts {
        assert_eq!(count(kind), expected, "{kind:?}");
    }
    assert!(of_maker.iter().all(|p| p.in_use));
    let is = |lookup: Lookup, paint: &ResolvedPaint| match lookup {
        Lookup::One(found) => found == paint,
        _ => false,
    };
    for paint in of_maker {
        let digits = &paint.code[2..];
        let name = PaintRef {
            vendor: Some(MAKER.into()),
            name: Some(paint.name.clone()),
            ..Default::default()
        };
        assert!(is(look_up(&paints, &name), paint), "{}", paint.name);
        for code in [paint.code.clone(), format!("{}P", paint.code)] {
            assert!(is(look_up(&paints, &by_code(&code)), paint), "{code}");
            assert_eq!(search(&paints, &code), [paint], "{code}");
        }
        for typed in [digits.to_owned(), format!("{digits}p")] {
            assert!(is(by_last_digits(&paints, &typed), paint), "{typed}");
        }
    }
}

#[test]
fn a_name_of_both_makers_asks_which_one() {
    let paints = paints();
    let name = PaintRef {
        vendor: None,
        ..by_name("Ice Yellow")
    };
    let Lookup::Several(found) = look_up(&paints, &name) else {
        panic!("there are two");
    };
    let makers: Vec<_> = found.iter().map(|p| p.vendor.as_str()).collect();
    assert!(makers.contains(&"The Army Painter") && makers.contains(&"Vallejo"));
}

// Metallics and effects

/// Of Game Color, and those of Liquid Gold.
const ESTIMATED: [&str; 17] = [
    "70.790", "70.791", "70.792", "70.793", "70.794", "70.795", "70.796", "70.797", "72.052",
    "72.053", "72.054", "72.055", "72.056", "72.057", "72.058", "72.059", "72.060",
];

#[test]
fn metallics_with_a_washed_out_chart_have_an_estimate() {
    let paints = paints();
    let estimated = paints.iter().filter(|p| p.estimated_colour.is_some());
    let mut codes: Vec<_> = estimated.clone().map(|p| p.code.as_str()).collect();
    codes.sort();
    assert_eq!(codes, ESTIMATED);
    for paint in estimated {
        assert_eq!(paint.colour_used, Some(ColourUsed::Estimated));
        assert_eq!(paint.colour(), paint.estimated_colour.as_ref());
        assert!(paint.lab().unwrap().l < 80.0, "{}", paint.code);
        let chart = paint.chart_colour.as_ref().expect("the chart stays");
        assert_ne!(Some(chart), paint.estimated_colour.as_ref());
        // Tinny Tin has no paint like it.
        assert_eq!(paint.estimated_from.is_none(), paint.code == "72.060");
    }
    let gold = paints.iter().find(|p| p.code == "72.056").unwrap();
    assert_eq!(screen_hex(gold.lab().unwrap()), "#C4905E");
    let from = gold.estimated_from.as_deref();
    assert_eq!(from, Some("Vallejo 72.756 Glorious Gold"));
}

#[test]
fn metallics_look_like_metal_whatever_their_type() {
    let paints = paints();
    let metal = |p: &&ResolvedPaint| p.look == Look::Metal;
    let metallics = paints
        .iter()
        .filter(|p| p.product_type == ProductType::Metallic);
    assert!(metallics.clone().all(|p| p.look == Look::Metal));
    let others = paints.iter().filter(metal).count() - metallics.count();
    assert_eq!(others, 76);
    for name in ["Gold Yellow", "IJA Chrome Yellow", "Cold Grey"] {
        let mut named = paints.iter().filter(|p| p.name == name);
        assert!(named.clone().count() > 0, "{name}");
        assert!(named.all(|p| p.look == Look::Flat), "{name}");
    }
    let typed = |code| paints.iter().find(|p| p.code == code).unwrap().product_type;
    assert_eq!(typed("77.657"), ProductType::Varnish);
    assert_eq!(typed("77.660"), ProductType::Primer);
}

#[test]
fn each_effect_looks_like_what_it_is() {
    let paints = paints();
    let effects = paints
        .iter()
        .filter(|p| p.product_type == ProductType::Effect);
    let codes = |look| {
        let own = effects.clone().filter(move |p| p.look == look);
        own.map(|p| p.code.as_str()).collect::<Vec<_>>()
    };
    let counts = Look::ALL.map(|look| (look, codes(look).len()));
    for (look, count) in counts {
        let expected = match look {
            Look::Metal => 0,
            Look::Wet => 10,
            Look::Glow => 5,
            Look::Rough => 9,
            Look::Flat => 1,
        };
        assert_eq!(count, expected, "{look:?}");
    }
    assert!(codes(Look::Wet).contains(&"72.601"));
    assert!(codes(Look::Rough).contains(&"72.609"));
    assert_eq!(codes(Look::Flat), ["WP3164"]);
    let others = paints.iter().filter(|p| {
        p.product_type != ProductType::Effect && ![Look::Flat, Look::Metal].contains(&p.look)
    });
    assert_eq!(others.count(), 0);
}
