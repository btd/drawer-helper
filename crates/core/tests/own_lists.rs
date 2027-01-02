//! Lists of paints that the user puts into the data folder.

use std::fs;

use paint_core::{
    catalogue::{ColourUsed, PaintRef, ProductType, ResolvedPaint, built_in},
    look::Look,
    shelf::{AddOutcome, NewPaint, ShelfStore},
    watch::Watch,
};
use serde_json::{Value, json};
use tempfile::TempDir;

fn folder() -> (TempDir, ShelfStore) {
    let dir = tempfile::tempdir().unwrap();
    let store = ShelfStore::new(dir.path(), built_in());
    (dir, store)
}

fn put(dir: &TempDir, name: &str, paints: &Value) {
    let folder = dir.path().join("catalogue");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join(name), paints.to_string()).unwrap();
}

fn paint(vendor: &str, code: &str, name: &str) -> Value {
    json!({ "vendor": vendor, "code": code, "name": name, "range": "Layer",
            "product_type": "matte", "chart_colour": "#123456" })
}

fn find(paints: &[ResolvedPaint], code: &str) -> ResolvedPaint {
    let found: Vec<_> = paints.iter().filter(|p| p.code == code).collect();
    assert_eq!(found.len(), 1, "{code}");
    found[0].clone()
}

#[test]
fn own_lists_add_paints_and_correct_known_ones() {
    let (dir, store) = folder();
    let before = store.paints().unwrap();
    assert_eq!(before.len(), built_in().len());

    put(
        &dir,
        "a.json",
        &json!([
            paint("Maker", "1", "First"),
            paint("vallejo", "72 021", "Mine")
        ]),
    );
    put(
        &dir,
        "b.json",
        &json!([paint("Maker", "1", "Second"), paint("Maker", "2", "Other")]),
    );
    put(&dir, "notes.txt", &json!("not a list"));
    let after = store.paints().unwrap();
    assert_eq!(after.len(), before.len() + 2);
    assert_eq!(find(&after, "1").name, "Second");
    assert_eq!(find(&after, "72 021").name, "Mine");
    assert!(after.iter().all(|p| p.code != "72.021"));

    let new = NewPaint {
        paint: PaintRef {
            name: Some("Other".into()),
            ..Default::default()
        },
        ..Default::default()
    };
    let added = store.add(vec![new]).unwrap();
    assert!(matches!(&added[..], [AddOutcome::Added { paint }] if paint.code == "2"));
    let owned = find(&store.paints().unwrap(), "2");
    assert!(owned.owned && owned.product_type == ProductType::Matte);
}

#[test]
fn a_wrong_list_is_named_and_nothing_is_lost() {
    for (wrong, problem) in [
        (json!([{ "vendor": "Maker" }]), "missing field"),
        (
            json!([paint("Maker", " ", "First")]),
            "paint 1: vendor and code",
        ),
        (
            json!([{ "vendor": "Maker", "code": "1", "name": "First", "range": "Layer",
                     "product_type": "metallic", "estimated_from": "my pot" }]),
            "Maker 1: estimated_from needs estimated_colour",
        ),
    ] {
        let (dir, store) = folder();
        put(&dir, "maker.json", &wrong);
        let error = store.paints().unwrap_err().to_string();
        assert!(error.contains("maker.json is not valid"), "{error}");
        assert!(error.contains(problem), "{error}");
        put(&dir, "maker.json", &json!([]));
        assert_eq!(store.paints().unwrap().len(), built_in().len());
    }
}

#[test]
fn a_changed_list_is_noticed() {
    let (dir, _) = folder();
    let mut watch = Watch::new(dir.path());
    put(&dir, "maker.json", &json!([]));
    assert!(watch.look().shelf);
    assert!(!watch.look().any());
    put(&dir, "maker.json", &json!([paint("Maker", "1", "First")]));
    assert!(watch.look().shelf);
}

#[test]
fn an_own_list_can_give_an_estimate_and_a_look() {
    let (dir, store) = folder();
    let mut gold = paint("Maker", "1", "Gold");
    gold["product_type"] = json!("metallic");
    gold["estimated_colour"] = json!("#C4905E");
    gold["estimated_from"] = json!("my pot");
    let mut slime = paint("Maker", "2", "Slime");
    slime["look"] = json!("wet");
    put(
        &dir,
        "maker.json",
        &json!([gold, slime, paint("Maker", "3", "Red")]),
    );
    let paints = store.paints().unwrap();
    let gold = find(&paints, "1");
    assert_eq!(gold.colour_used, Some(ColourUsed::Estimated));
    assert_eq!(gold.estimated_from.as_deref(), Some("my pot"));
    assert_eq!(gold.look, Look::Metal);
    assert_eq!(find(&paints, "2").look, Look::Wet);
    assert_eq!(find(&paints, "3").look, Look::Flat);
}
