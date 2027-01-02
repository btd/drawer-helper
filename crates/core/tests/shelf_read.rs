use std::fs;

use paint_core::{
    catalogue::{ColourUsed, ProductType, ResolvedPaint, built_in},
    colour::screen_hex,
    look::Look,
    shelf::ShelfStore,
};
use serde_json::{Value, json};

fn store(content: &str) -> (tempfile::TempDir, ShelfStore) {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("shelf.json"), content).unwrap();
    let store = ShelfStore::new(dir.path(), built_in());
    (dir, store)
}

fn error(paints: Value) -> String {
    let (_dir, store) = store(&json!({ "version": 1, "paints": paints }).to_string());
    store.read().unwrap_err().to_string()
}

#[test]
fn a_missing_file_is_an_empty_shelf() {
    let dir = tempfile::tempdir().unwrap();
    let store = ShelfStore::new(dir.path().join("new"), built_in());
    assert!(store.read().unwrap().entries.is_empty());
}

#[test]
fn combines_catalogue_corrections_and_measured_colour() {
    let (_dir, store) = store(
        &json!({ "version": 1, "paints": [
            { "vendor": "vallejo", "code": "72.021", "owned": true, "measured_colour": "#1F4E9A" },
            { "vendor": "Vallejo", "code": "72.051", "owned": true, "details": { "product_type": "satin" } },
            { "vendor": "Vallejo", "code": "74.699", "owned": true,
              "details": { "name": "Grey Primer", "product_type": "primer" } }
        ] })
        .to_string(),
    );
    let paints = store.paints().unwrap();
    let paint = |code| paints.iter().find(|p| p.code == code).unwrap();

    let blue = paint("72.021");
    assert!(blue.owned && blue.mixable);
    assert_eq!(blue.colour_used, Some(ColourUsed::Measured));
    assert_eq!(
        serde_json::to_value(blue.colour()).unwrap(),
        json!("#1F4E9A")
    );
    assert_ne!(blue.chart_colour, blue.measured_colour);

    assert_eq!(paint("72.051").product_type.name(), "satin");
    assert_eq!(paint("72.051").name, "Black");
    assert_eq!(paint("74.699").name, "Grey Primer");
    assert!(!paint("74.699").mixable && paint("74.699").colour().is_none());
    assert!(!paint("72.001").owned);
}

#[test]
fn names_the_file_and_the_problem() {
    for (content, problem) in [
        ("{", "EOF"),
        ("[]", "object"),
        (r#"{"paints": []}"#, "version"),
        (r#"{"version": 2, "paints": []}"#, "version is 2"),
        (r#"{"version": 1, "paints": [], "extra": 1}"#, "extra"),
        (r#"{"version": 1}"#, "paints"),
    ] {
        let (_dir, store) = store(content);
        let message = store.read().unwrap_err().to_string();
        assert!(
            message.contains("shelf.json") && message.contains(problem),
            "{message}"
        );
    }
}

#[test]
fn names_the_entry_and_the_problem() {
    let good = json!({ "vendor": "Vallejo", "code": "72.021", "owned": true });
    for (bad, problem) in [
        (json!({ "vendor": "Vallejo", "code": "72.001" }), "owned"),
        (
            json!({ "vendor": "Vallejo", "code": "72.001", "owned": true, "colour": "#fff" }),
            "colour",
        ),
        (
            json!({ "vendor": "Vallejo", "code": "72.001", "owned": true, "measured_colour": "teal" }),
            "teal",
        ),
        (
            json!({ "vendor": "vallejo", "code": "72.021", "owned": false }),
            "twice",
        ),
        (
            json!({ "vendor": "Vallejo", "code": "99.999", "owned": true }),
            "product_type",
        ),
    ] {
        let message = error(json!([good, bad]));
        assert!(
            message.contains("paint 2") && message.contains(problem),
            "{message}"
        );
    }
}

#[test]
fn a_shelf_from_before_has_the_usual_kinds() {
    let old = json!({ "version": 1, "paints": [
        { "vendor": "Vallejo", "code": "72.021", "owned": true, "measured_colour": "#1F4E9A" }
    ] });
    let (_dir, store) = store(&old.to_string());
    let shelf = store.read().unwrap();
    assert_eq!(
        shelf.kinds_off,
        [ProductType::Speedpaint, ProductType::Airbrush]
    );
    assert!(!shelf.entries[0].unavailable && shelf.entries[0].measured_colour.is_some());
}

#[test]
fn reads_kinds_and_marks() {
    let file = |kinds: Value| {
        json!({ "version": 1, "kinds_off": kinds, "paints": [
            { "vendor": "Vallejo", "code": "72.043", "owned": false, "unavailable": true }
        ] })
        .to_string()
    };
    let (_dir, all_on) = store(&file(json!([])));
    assert!(all_on.paints().unwrap().iter().all(|p| p.in_use));
    let (_dir, some) = store(&file(json!(["ink"])));
    let paints = some.paints().unwrap();
    let is_ink = |p: &ResolvedPaint| p.product_type == ProductType::Ink;
    assert!(paints.iter().all(|p| p.in_use != is_ink(p)));
    let marked: Vec<_> = paints.iter().filter(|p| p.unavailable).collect();
    assert_eq!(marked.len(), 1);
    assert_eq!(marked[0].code, "72.043");

    let (_dir, wrong) = store(&file(json!(["contrast"])));
    let error = wrong.read().unwrap_err().to_string();
    for part in ["kinds_off", "contrast"] {
        assert!(error.contains(part), "{error}");
    }
}

/// From the best known colour to the one that is only printed.
#[test]
fn a_measured_colour_comes_before_an_estimate_and_that_before_the_chart() {
    let (_dir, store) = store(
        &json!({ "version": 1, "paints": [
            { "vendor": "Vallejo", "code": "72.052", "owned": true },
            { "vendor": "Vallejo", "code": "72.056", "owned": true, "measured_colour": "#B08040" },
            { "vendor": "Vallejo", "code": "72.059", "owned": true,
              "details": { "chart_colour": "#905030" } },
            { "vendor": "Vallejo", "code": "72.060", "owned": true,
              "details": { "product_type": "matte" } }
        ] })
        .to_string(),
    );
    let paints = store.paints().unwrap();
    let paint = |code| paints.iter().find(|p| p.code == code).unwrap();
    let shown = |code| screen_hex(paint(code).lab().unwrap());

    assert_eq!(paint("72.052").colour_used, Some(ColourUsed::Estimated));
    assert_eq!(shown("72.052"), "#A7ACB0");
    let gold = paint("72.056");
    assert_eq!(gold.colour_used, Some(ColourUsed::Measured));
    assert_eq!(shown("72.056"), "#B08040");
    assert_eq!(gold.catalogue_colour(), gold.estimated_colour.as_ref());

    // A chart colour from the user is about this pot.
    let copper = paint("72.059");
    assert_eq!(copper.colour_used, Some(ColourUsed::Chart));
    assert!(copper.estimated_colour.is_none() && copper.estimated_from.is_none());
    assert_eq!(shown("72.059"), "#905030");

    assert_eq!(paint("72.052").look, Look::Metal);
    assert_eq!(paint("72.060").look, Look::Flat);
    assert_eq!(paint("72.021").colour_used, Some(ColourUsed::Chart));
    let told = serde_json::to_value(paint("72.021")).unwrap();
    assert!(told.get("look").is_none() && told.get("estimated_colour").is_none());
    let told = serde_json::to_value(paint("72.052")).unwrap();
    assert_eq!(
        (&told["look"], &told["colour_used"]),
        (&json!("metal"), &json!("estimated"))
    );
}
