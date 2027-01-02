use paint_core::{
    colour::{Colour, Lab, delta_e},
    mixer::{KubelkaMunk, PigmentMixer},
};

fn lab(hex: &str) -> Lab {
    Colour::Hex(hex.into()).lab()
}

fn mix(parts: &[(&str, u8)]) -> Lab {
    let pigments: Vec<_> = parts
        .iter()
        .map(|(hex, drops)| (KubelkaMunk.pigment(lab(hex), None), *drops))
        .collect();
    let parts: Vec<_> = pigments.iter().map(|(p, drops)| (p, *drops)).collect();
    KubelkaMunk.mix(&parts)
}

#[test]
fn matches_the_reference_mix() {
    let green = mix(&[("#002185", 1), ("#FCD200", 1)]);
    assert!(delta_e(green, lab("#3D933E")) < 0.2);
}

#[test]
fn one_paint_keeps_its_exact_colour() {
    let outside_the_screen = Lab::new(60.0, -90.0, 0.0);
    let pigment = KubelkaMunk.pigment(outside_the_screen, None);
    assert_eq!(KubelkaMunk.mix(&[(&pigment, 1)]), outside_the_screen);
    assert_eq!(mix(&[("#2F6F73", 1)]), lab("#2F6F73"));
}

#[test]
fn mixing_a_paint_with_itself_changes_almost_nothing() {
    // The spectrum used for white is slightly above 1, which the model cannot return.
    for hex in ["#2F6F73", "#FFFFFF", "#D5007F", "#101010"] {
        let same = mix(&[(hex, 1), (hex, 2)]);
        let error = delta_e(same, lab(hex));
        assert!(error < 0.2, "{hex} {error}");
    }
}

#[test]
fn blue_and_yellow_give_green() {
    let green = mix(&[("#0A3C9B", 1), ("#F5D400", 1)]);
    assert!(green.a < -20.0 && green.b > 10.0, "{green:?}");
}

#[test]
fn order_does_not_matter() {
    let a = mix(&[("#0A3C9B", 2), ("#F5D400", 1), ("#FFFFFF", 3)]);
    let b = mix(&[("#FFFFFF", 3), ("#0A3C9B", 2), ("#F5D400", 1)]);
    assert!(delta_e(a, b) < 1e-9);
}
