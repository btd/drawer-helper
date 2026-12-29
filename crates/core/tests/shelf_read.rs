use std::fs;

use paint_core::{
    catalogue::{ColourUsed, built_in},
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
            { "vendor": "Vallejo", "code": "74.601", "owned": true,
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
    assert_eq!(paint("74.601").name, "Grey Primer");
    assert!(!paint("74.601").mixable && paint("74.601").colour().is_none());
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
