use std::{fs, thread};

use paint_core::{
    catalogue::{PaintRef, ProductType, built_in},
    colour::Colour,
    message::Missing,
    shelf::{AddOutcome, Details, NewPaint, PaintChange, ShelfError, ShelfStore},
};

fn store() -> (tempfile::TempDir, ShelfStore) {
    let dir = tempfile::tempdir().unwrap();
    let store = ShelfStore::new(dir.path(), built_in());
    (dir, store)
}

fn code(code: &str) -> PaintRef {
    PaintRef {
        vendor: Some("Vallejo".into()),
        code: Some(code.into()),
        name: None,
    }
}

fn new(paint: PaintRef) -> NewPaint {
    NewPaint {
        paint,
        details: Details::default(),
    }
}

fn owned(store: &ShelfStore) -> Vec<String> {
    let paints = store.paints().unwrap();
    paints
        .into_iter()
        .filter(|p| p.owned)
        .map(|p| p.code)
        .collect()
}

fn hex(text: &str) -> Colour {
    Colour::Hex(text.into())
}

#[test]
fn adds_several_paints_and_reports_each() {
    let (_dir, store) = store();
    let black = PaintRef {
        name: Some("Black".into()),
        ..Default::default()
    };
    let outcomes = store
        .add(vec![
            new(code("72.021")),
            new(black),
            new(code("99.999")),
            new(code("72.021")),
        ])
        .unwrap();
    assert!(matches!(&outcomes[0], AddOutcome::Added { paint } if paint.name == "Magic Blue"));
    assert!(matches!(&outcomes[1], AddOutcome::Ambiguous { matches } if matches.len() > 1));
    assert!(matches!(&outcomes[2], AddOutcome::Unknown { missing, .. }
        if missing == &[Missing::Name, Missing::ProductType, Missing::ChartColour]));
    assert!(matches!(&outcomes[3], AddOutcome::AlreadyOwned { .. }));
    assert_eq!(owned(&store), ["72.021"]);
}

#[test]
fn a_code_with_another_paints_name_is_not_saved() {
    let (_dir, store) = store();
    let wrong = PaintRef {
        name: Some("Dead White".into()),
        ..code("72.021")
    };
    let outcomes = store.add(vec![new(wrong)]).unwrap();
    assert!(
        matches!(&outcomes[0], AddOutcome::Unknown { closest, .. } if closest[0].code == "72.021")
    );
    assert!(owned(&store).is_empty());
}

#[test]
fn a_paint_outside_the_catalogue_needs_details() {
    let (_dir, store) = store();
    let add = |product_type, chart_colour| {
        let details = Details {
            name: Some("Grey Primer".into()),
            product_type,
            chart_colour,
            ..Default::default()
        };
        store
            .add(vec![NewPaint {
                paint: code("74.699"),
                details,
            }])
            .unwrap()
            .remove(0)
    };
    let outcome = add(Some(ProductType::Matte), None);
    assert!(
        matches!(outcome, AddOutcome::Unknown { missing, .. } if missing == [Missing::ChartColour])
    );
    assert!(matches!(
        add(Some(ProductType::Primer), None),
        AddOutcome::Added { .. }
    ));
    assert_eq!(owned(&store), ["74.699"]);
}

#[test]
fn a_used_up_paint_keeps_its_details() {
    let (_dir, store) = store();
    store.add(vec![new(code("72.021"))]).unwrap();
    let measured = PaintChange {
        measured_colour: Some(Some(hex("#1F4E9A"))),
        ..Default::default()
    };
    let updated = store.update(&code("72.021"), measured).unwrap();
    assert_eq!(updated.before.chart_colour, updated.after.chart_colour);
    assert_eq!(updated.after.measured_colour, Some(hex("#1F4E9A")));

    let used_up = PaintChange {
        owned: Some(false),
        ..Default::default()
    };
    store.update(&code("72.021"), used_up).unwrap();
    assert!(owned(&store).is_empty());

    let outcome = store.add(vec![new(code("72.021"))]).unwrap().remove(0);
    assert!(
        matches!(outcome, AddOutcome::Added { paint } if paint.measured_colour == Some(hex("#1F4E9A")))
    );

    let removed = PaintChange {
        measured_colour: Some(None),
        ..Default::default()
    };
    let updated = store.update(&code("72.021"), removed).unwrap();
    assert_eq!(updated.after.measured_colour, None);
    assert_eq!(updated.after.chart_colour, updated.before.chart_colour);
}

#[test]
fn corrected_details_change_only_what_is_given() {
    let (_dir, store) = store();
    let details = Details {
        product_type: Some(ProductType::Satin),
        ..Default::default()
    };
    let updated = store
        .update(
            &code("72.021"),
            PaintChange {
                details,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(updated.after.product_type, ProductType::Satin);
    assert_eq!(updated.after.name, "Magic Blue");
    assert!(!updated.after.owned);
}

#[test]
fn a_corrected_range_is_used_until_it_is_removed() {
    let (_dir, store) = store();
    let correct = |range: &str| {
        let details = Details {
            range: Some(range.into()),
            ..Default::default()
        };
        let change = PaintChange {
            details,
            ..Default::default()
        };
        store.update(&code("72.021"), change).unwrap()
    };
    let updated = correct("Game Color New");
    assert_eq!(updated.before.range.as_deref(), Some("Game Color"));
    assert_eq!(updated.after.range.as_deref(), Some("Game Color New"));
    assert_eq!(updated.after.name, "Magic Blue");
    let found = store.paints().unwrap();
    let found = found.iter().find(|p| p.code == "72.021").unwrap();
    assert_eq!(found.range.as_deref(), Some("Game Color New"));

    assert_eq!(correct("").after.range.as_deref(), Some("Game Color"));
}

#[test]
fn simultaneous_edits_both_survive() {
    let (_dir, store) = store();
    let codes: Vec<String> = (1..=8).map(|n| format!("72.00{n}")).collect();
    thread::scope(|scope| {
        for c in &codes {
            scope.spawn(|| store.add(vec![new(code(c))]).unwrap());
        }
    });
    assert_eq!(owned(&store), codes);
}

#[test]
fn a_hand_edit_during_a_save_is_not_lost() {
    let (_dir, store) = store();
    let by_hand =
        r#"{"version": 1, "paints": [{"vendor": "Vallejo", "code": "72.001", "owned": true}]}"#;
    let result = store.edit(|shelf| {
        fs::write(store.path(), by_hand).unwrap();
        shelf.entries.clear();
        shelf.entries.push(
            serde_json::from_str(r#"{"vendor": "Vallejo", "code": "72.021", "owned": true}"#)
                .unwrap(),
        );
        Ok(())
    });
    assert!(matches!(result, Err(ShelfError::Changed { .. })));
    assert_eq!(fs::read_to_string(store.path()).unwrap(), by_hand);
}

#[cfg(unix)]
#[test]
fn a_failed_save_leaves_the_shelf_intact() {
    use std::os::unix::fs::PermissionsExt;
    let (dir, store) = store();
    store.add(vec![new(code("72.001"))]).unwrap();
    let allow = |mode| fs::set_permissions(dir.path(), fs::Permissions::from_mode(mode)).unwrap();
    allow(0o500);
    let result = store.add(vec![new(code("72.021"))]);
    allow(0o700);
    assert!(result.unwrap_err().to_string().contains("intact"));
    assert_eq!(owned(&store), ["72.001"]);
}

#[test]
fn an_invalid_shelf_is_never_overwritten() {
    let (_dir, store) = store();
    fs::write(store.path(), "{").unwrap();
    assert!(matches!(
        store.add(vec![new(code("72.001"))]),
        Err(ShelfError::Invalid { .. })
    ));
    assert_eq!(fs::read_to_string(store.path()).unwrap(), "{");
}

fn mark(store: &ShelfStore, wanted: &str, unavailable: bool) -> bool {
    let change = PaintChange {
        unavailable: Some(unavailable),
        ..Default::default()
    };
    store
        .update(&code(wanted), change)
        .unwrap()
        .after
        .unavailable
}

#[test]
fn a_paint_that_cannot_be_got_is_marked_until_it_is_taken_back() {
    let (_dir, store) = store();
    store.add(vec![new(code("72.021"))]).unwrap();
    let before = fs::read_to_string(store.path()).unwrap();
    assert!(mark(&store, "72.005", true));
    assert!(mark(&store, "72.021", true));
    let used_up = PaintChange {
        owned: Some(false),
        ..Default::default()
    };
    assert!(
        store
            .update(&code("72.021"), used_up)
            .unwrap()
            .after
            .unavailable
    );
    store.add(vec![new(code("72.021"))]).unwrap();
    assert!(!mark(&store, "72.005", false));
    assert!(!mark(&store, "72.021", false));
    assert_eq!(fs::read_to_string(store.path()).unwrap(), before);
}

#[test]
fn kinds_are_switched_off_and_on() {
    let (_dir, store) = store();
    store.add(vec![new(code("72.021"))]).unwrap();
    let in_use = |wanted: &str| {
        let paints = store.paints().unwrap();
        paints.iter().find(|p| p.code == wanted).unwrap().in_use
    };
    let (speed, air, ink) = (
        ProductType::Speedpaint,
        ProductType::Airbrush,
        ProductType::Ink,
    );
    assert!(in_use("72.021") && in_use("72.085") && !in_use("72.401"));
    assert!(
        !fs::read_to_string(store.path())
            .unwrap()
            .contains("kinds_off")
    );

    assert_eq!(store.set_kinds(&[ink], &[speed]).unwrap(), [ink, air]);
    assert!(!in_use("72.085") && in_use("72.401"));
    assert_eq!(store.set_kinds(&[], &[ink, air]).unwrap(), []);
    assert!(in_use("72.085"));
    assert_eq!(store.read().unwrap().kinds_off, []);

    let error = store.set_kinds(&[ink], &[ink]).unwrap_err().to_string();
    assert!(error.contains("ink is in off and in on"), "{error}");
}

#[test]
fn every_warpaints_fanatic_paint_can_be_added_and_removed() {
    let (_dir, store) = store();
    let codes: Vec<_> = (3001..=3216).map(|n| format!("WP{n}P")).collect();
    let paint = |code: &String| PaintRef {
        vendor: Some("the army painter".into()),
        code: Some(code.clone()),
        ..Default::default()
    };
    let new = codes.iter().map(|code| NewPaint {
        paint: paint(code),
        ..Default::default()
    });
    store.add(new.collect()).unwrap();
    let owned = || store.paints().unwrap().into_iter().filter(|p| p.owned);
    assert_eq!(owned().count(), 216);
    assert!(owned().all(|p| p.vendor == "The Army Painter" && !p.code.ends_with('P')));
    for code in codes.iter().take(5) {
        let gone = PaintChange {
            owned: Some(false),
            ..Default::default()
        };
        store.update(&paint(code), gone).unwrap();
    }
    assert_eq!(owned().count(), 211);
}
