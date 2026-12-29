use paint_core::colour::{Colour, Lab, delta_e, fits_screen, screen_hex};
use serde_json::json;

#[test]
fn reads_every_form_and_keeps_it_unchanged() {
    for value in [
        json!("#133C7D"),
        json!("133c7d"),
        json!("#fa0"),
        json!({ "rgb": [19, 60, 125] }),
        json!({ "lab": [26.1, 11.0, -41.5] }),
    ] {
        let colour = Colour::parse(&value).unwrap();
        assert_eq!(serde_json::to_value(&colour).unwrap(), value);
    }
}

#[test]
fn rejects_unreadable_colours_with_an_example() {
    for value in [
        json!("teal"),
        json!("#12345"),
        json!("#ééé"),
        json!(5),
        json!({ "rgb": [1, 2] }),
        json!({ "rgb": [1, 2, 256] }),
        json!({ "rgb": [1, 2, 3.5] }),
        json!({ "lab": [101, 0, 0] }),
        json!({ "rgb": [1, 2, 3], "lab": [1, 2, 3] }),
        json!({ "hsl": [1, 2, 3] }),
    ] {
        let message = Colour::parse(&value).unwrap_err().to_string();
        assert!(message.contains("#133C7D"), "{message}");
    }
}

#[test]
fn the_same_colour_in_any_form_has_the_same_lab() {
    let hex = Colour::Hex("#133C7D".into()).lab();
    let rgb = Colour::Rgb([0x13, 0x3C, 0x7D]).lab();
    let lab = Colour::Lab([hex.l, hex.a, hex.b]).lab();
    assert_eq!(hex, rgb);
    assert_eq!(hex, lab);
    assert_eq!(screen_hex(hex), "#133C7D");
    assert!((Colour::Hex("#FFF".into()).lab().l - 100.0).abs() < 1e-3);
}

/// Pairs from the CIEDE2000 test data of Sharma, Wu and Dalal.
#[test]
fn matches_ciede2000_reference_pairs() {
    for (a, b, expected) in [
        ([50.0, 2.6772, -79.7751], [50.0, 0.0, -82.7485], 2.0425),
        ([50.0, 2.5, 0.0], [73.0, 25.0, -18.0], 27.1492),
        ([50.0, 2.5, 0.0], [50.0, 3.2592, 0.335], 1.0),
        ([2.0776, 0.0795, -1.135], [0.9033, -0.0636, -0.5514], 0.9082),
    ] {
        let lab = |[l, a, b]: [f64; 3]| Lab::new(l, a, b);
        assert!((delta_e(lab(a), lab(b)) - expected).abs() < 1e-4);
    }
}

#[test]
fn knows_which_colours_a_screen_can_show() {
    assert!(fits_screen(Colour::Hex("#FFFFFF".into()).lab()));
    assert!(fits_screen(Colour::Hex("#0000FF".into()).lab()));
    assert!(!fits_screen(Lab::new(60.0, -90.0, 0.0)));
}
