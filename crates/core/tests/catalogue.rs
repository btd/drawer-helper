use std::collections::HashSet;

use paint_core::{
    catalogue::{Lookup, PaintRef, ProductType, ResolvedPaint, built_in, by_last_digits, look_up},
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
