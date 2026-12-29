mod common;

use common::paints_with;
use paint_core::{
    catalogue::{PaintRef, ProductType, built_in, search, search_with},
    shelf::{Details, NewPaint, ShelfStore},
};

fn codes(query: &str) -> Vec<String> {
    let paints = paints_with(&[]);
    search(&paints, query)
        .into_iter()
        .map(|p| p.code.clone())
        .collect()
}

#[test]
fn finds_by_code_name_and_vendor_without_case() {
    assert_eq!(codes("72.021"), ["72.021"]);
    assert_eq!(codes("vallejo 72021"), ["72.021"]);
    assert!(codes("MAGIC blue").contains(&"72.021".into()));
    assert_eq!(codes("vallejo").len(), built_in().len());
    assert!(codes("game color black").contains(&"72.051".into()));
}

#[test]
fn exact_names_and_current_paints_come_first() {
    let paints = paints_with(&[]);
    let found = search(&paints, "black");
    let exact = found.iter().take_while(|p| p.name == "Black").count();
    assert!(exact > 2 && found.len() > exact);
    assert!(found[..exact].is_sorted_by_key(|p| p.discontinued));
}

#[test]
fn no_match_or_no_words_is_empty() {
    assert!(codes("no such paint").is_empty());
    assert!(codes("  - ").is_empty());
}

#[test]
fn finds_paints_added_by_hand() {
    let dir = tempfile::tempdir().unwrap();
    let store = ShelfStore::new(dir.path(), built_in());
    let paint = PaintRef {
        vendor: Some("Other Vendor".into()),
        code: Some("X-1".into()),
        name: Some("Odd Primer".into()),
    };
    let details = Details {
        product_type: Some(ProductType::Primer),
        ..Default::default()
    };
    store.add(vec![NewPaint { paint, details }]).unwrap();
    let paints = store.paints().unwrap();
    assert_eq!(search(&paints, "odd").len(), 1);
}

#[test]
fn finds_by_type() {
    let paints = paints_with(&[]);
    let washes = search(&paints, "wash black");
    assert!(washes.iter().any(|p| p.product_type == ProductType::Wash));
    let all = search(&paints, "WASH");
    let count = |of: &[_]| {
        let is_wash =
            |p: &&&paint_core::catalogue::ResolvedPaint| p.product_type == ProductType::Wash;
        of.iter().filter(is_wash).count()
    };
    let every: Vec<_> = paints.iter().collect();
    assert!(count(&every) > 0);
    assert_eq!(count(&all), count(&every));
}

#[test]
fn finds_by_type_in_the_language_of_the_client() {
    let paints = paints_with(&[]);
    let russian = |kind| match kind {
        ProductType::Wash => "Проливка".to_owned(),
        _ => String::new(),
    };
    assert!(search(&paints, "проливка").is_empty());
    let found = search_with(&paints, "проливка", russian);
    assert!(!found.is_empty());
    assert!(found.iter().all(|p| p.product_type == ProductType::Wash));
}
