use paint_core::{
    advice::{Advice, ListedPaint, Report, Target, Wanted, answer},
    catalogue::{ProductType, ResolvedPaint},
    colour::Colour,
    mixer::KubelkaMunk,
};

fn paint(code: &str, lab: [f64; 3], owned: bool) -> ResolvedPaint {
    ResolvedPaint {
        vendor: "Test".into(),
        code: code.into(),
        name: format!("Paint {code}"),
        range: Some("Paints".into()),
        product_type: ProductType::Matte,
        owned,
        mixable: true,
        chart_colour: Some(Colour::Lab(lab)),
        estimated_colour: None,
        estimated_from: None,
        look: Default::default(),
        measured_colour: None,
        colour_used: None,
        photos: 0,
        rough: false,
        discontinued: false,
        in_use: true,
        unavailable: false,
        learned: None,
    }
}

fn metallic(code: &str, owned: bool, discontinued: bool) -> ResolvedPaint {
    ResolvedPaint {
        product_type: ProductType::Metallic,
        mixable: false,
        discontinued,
        ..paint(code, [70.0, 0.0, 0.0], owned)
    }
}

/// Asks for greys of the given lightness. The only owned paint is black.
fn ask(shop: &[(&str, f64)], targets: &[f64]) -> Report {
    let mut paints = vec![paint("black", [0.0, 0.0, 0.0], true)];
    paints.extend(
        shop.iter()
            .map(|(code, l)| paint(code, [*l, 0.0, 0.0], false)),
    );
    let targets = targets.iter().map(|l| {
        Target::new(
            format!("t{l}"),
            Wanted::Colour(Colour::Lab([*l, 0.0, 0.0]).lab()),
        )
    });
    answer(&KubelkaMunk, &paints, targets.collect())
}

fn listed(list: &[ListedPaint]) -> Vec<(String, Vec<String>)> {
    list.iter()
        .map(|l| (l.paint.code.clone(), l.targets.clone()))
        .collect()
}

fn names(targets: &[&str]) -> Vec<String> {
    targets.iter().map(|t| (*t).to_owned()).collect()
}

#[test]
fn one_paint_covers_two_similar_targets() {
    let report = ask(&[("a", 60.0), ("b", 61.0), ("c", 62.0)], &[60.0, 62.0]);
    assert_eq!(
        listed(&report.shopping_list.needed),
        [("b".into(), names(&["t60", "t62"]))]
    );
    assert!(report.shopping_list.optional.is_empty());
    for result in &report.results {
        assert_eq!(result.suggested.as_ref().unwrap().paint.code, "b");
    }
    let closest: Vec<_> = report
        .results
        .iter()
        .map(|r| &r.closest.as_ref().unwrap().paint.code)
        .collect();
    assert_eq!(closest, ["a", "c"]);
}

#[test]
fn a_paint_too_far_from_the_closest_does_not_stand_in() {
    let report = ask(&[("a", 60.0), ("b", 62.0), ("c", 64.0)], &[60.0, 64.0]);
    let codes: Vec<_> = report
        .shopping_list
        .needed
        .iter()
        .map(|l| &l.paint.code)
        .collect();
    assert_eq!(codes, ["a", "c"]);
    assert!(report.results.iter().all(|r| r.closest.is_none()));
}

#[test]
fn equally_few_paints_prefer_the_lowest_error_then_the_first_code() {
    let report = ask(&[("a", 60.0), ("b", 60.6), ("c", 60.5)], &[60.0, 61.0]);
    let [only] = report.shopping_list.needed.as_slice() else {
        panic!()
    };
    let error = |code: &str| {
        let l = [("a", 60.0), ("b", 60.6), ("c", 60.5)]
            .iter()
            .find(|p| p.0 == code)
            .unwrap()
            .1;
        [60.0, 61.0]
            .map(|t| {
                let lab = |l| Colour::Lab([l, 0.0, 0.0]).lab();
                paint_core::colour::delta_e(lab(t), lab(l))
            })
            .iter()
            .sum::<f64>()
    };
    for other in ["a", "b", "c"] {
        assert!(error(&only.paint.code) <= error(other));
    }
    let same = ask(&[("y", 60.0), ("x", 60.0)], &[60.0]);
    assert_eq!(same.shopping_list.needed.len(), 1);
}

#[test]
fn unmixable_targets_are_needed_unless_owned_or_discontinued() {
    let paints = [
        metallic("gold", false, false),
        metallic("steel", true, false),
        metallic("old", false, true),
    ];
    let targets = paints
        .iter()
        .map(|p| Target::new(p.code.clone(), Wanted::Paint(Box::new(p.clone()))));
    let report = answer(&KubelkaMunk, &paints, targets.collect());
    assert_eq!(
        listed(&report.shopping_list.needed),
        [("gold".into(), names(&["gold"]))]
    );
    let advice: Vec<_> = report.results.iter().map(|r| r.advice).collect();
    assert_eq!(
        advice,
        [Advice::Buy, Advice::UseOwned, Advice::Discontinued]
    );
}

#[test]
fn a_needed_paint_replaces_an_optional_one() {
    let red = |l| [l, 60.0, 40.0];
    let mut paints = vec![
        paint("own", red(44.0), true),
        paint("near", red(40.0), false),
        paint("both", red(39.0), false),
    ];
    let target = |name: &str, l: f64| Target::new(name, Wanted::Colour(Colour::Lab(red(l)).lab()));
    let optional_only = answer(&KubelkaMunk, &paints, vec![target("usable", 40.0)]);
    assert_eq!(optional_only.results[0].advice, Advice::UsableMix);
    assert_eq!(
        listed(&optional_only.shopping_list.optional),
        [("near".into(), names(&["usable"]))]
    );
    assert!(optional_only.shopping_list.needed.is_empty());

    paints.push(paint("far", [80.0, 0.0, 80.0], false));
    let report = answer(
        &KubelkaMunk,
        &paints,
        vec![target("usable", 40.0), target("out", 37.0)],
    );
    assert_eq!(report.results[1].advice, Advice::Buy);
    assert_eq!(
        listed(&report.shopping_list.needed),
        [("both".into(), names(&["usable", "out"]))]
    );
    assert!(report.shopping_list.optional.is_empty());
    assert_eq!(
        report.results[0].closest.as_ref().unwrap().paint.code,
        "near"
    );
}

#[test]
fn nothing_to_buy_gives_an_empty_list() {
    let report = ask(&[("a", 60.0)], &[0.0]);
    assert!(report.shopping_list.needed.is_empty() && report.shopping_list.optional.is_empty());
}

#[test]
fn many_targets_are_answered_quickly() {
    let shop: Vec<(String, f64)> = (0..300)
        .map(|n| (format!("p{n:03}"), 30.0 + f64::from(n) * 0.2))
        .collect();
    let shop: Vec<(&str, f64)> = shop.iter().map(|(c, l)| (c.as_str(), *l)).collect();
    let targets: Vec<f64> = (0..30).map(|n| 31.0 + f64::from(n) * 1.9).collect();
    let start = std::time::Instant::now();
    let report = ask(&shop, &targets);
    assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
    let total: usize = report
        .shopping_list
        .needed
        .iter()
        .map(|l| l.targets.len())
        .sum();
    assert_eq!(total, targets.len());
}

#[test]
fn paints_for_optional_targets_are_optional_until_another_target_needs_them() {
    let paints = [
        paint("black", [0.0, 0.0, 0.0], true),
        paint("a", [60.0, 0.0, 0.0], false),
        paint("b", [90.0, 0.0, 0.0], false),
    ];
    let target = |name: &str, l: f64, optional: bool| Target {
        optional,
        ..Target::new(name, Wanted::Colour(Colour::Lab([l, 0.0, 0.0]).lab()))
    };
    let list = |targets| answer(&KubelkaMunk, &paints, targets).shopping_list;

    let alone = list(vec![target("shadow", 60.0, true)]);
    assert!(alone.needed.is_empty());
    assert_eq!(listed(&alone.optional), [("a".into(), names(&["shadow"]))]);

    let both = list(vec![
        target("shadow", 60.0, true),
        target("base", 60.5, false),
        target("highlight", 90.0, true),
    ]);
    assert_eq!(
        listed(&both.needed),
        [("a".into(), names(&["shadow", "base"]))]
    );
    assert_eq!(
        listed(&both.optional),
        [("b".into(), names(&["highlight"]))]
    );
}

#[test]
fn a_paint_is_compared_with_the_colour_it_is_bought_for() {
    let paints = [
        paint("own", [50.0, 20.0, 0.0], true),
        paint("vivid", [50.0, 60.0, 0.0], false),
    ];
    let lab = |a: f64| Colour::Lab([50.0, a, 0.0]).lab();
    let target = Target {
        buy_for: Some(lab(60.0)),
        ..Target::new("glow", Wanted::Colour(lab(20.0)))
    };
    let report = answer(&KubelkaMunk, &paints, vec![target]);
    assert_eq!(report.results[0].advice, Advice::Mix);
    assert!(report.shopping_list.needed.is_empty());
    assert_eq!(
        listed(&report.shopping_list.optional),
        [("vivid".into(), names(&["glow"]))]
    );
}
