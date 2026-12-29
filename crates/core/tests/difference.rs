use paint_core::colour::{Lab, describe_difference};

fn words(target: [f64; 3], mix: [f64; 3]) -> String {
    let lab = |[l, a, b]: [f64; 3]| Lab::new(l, a, b);
    describe_difference(lab(target), lab(mix))
}

#[test]
fn describes_lightness_and_colourfulness() {
    let blue = [50.0, 0.0, -40.0];
    assert_eq!(words(blue, [56.0, 0.0, -40.0]), "lighter");
    assert_eq!(words(blue, [30.0, 0.0, -40.0]), "much darker");
    assert_eq!(words(blue, [50.0, 0.0, -32.0]), "duller");
    assert_eq!(words(blue, [50.0, 0.0, -43.0]), "slightly more colourful");
    assert_eq!(
        words(blue, [48.0, 0.0, -32.0]),
        "duller and slightly darker"
    );
}

#[test]
fn describes_the_direction_of_a_hue_shift() {
    let turned = |hue: f64, by: f64| {
        let at = |h: f64| {
            [
                50.0,
                40.0 * h.to_radians().cos(),
                40.0 * h.to_radians().sin(),
            ]
        };
        words(at(hue), at(hue + by))
    };
    assert_eq!(turned(60.0, 10.0), "yellower");
    assert_eq!(turned(60.0, -10.0), "redder");
    assert_eq!(turned(95.0, 10.0), "greener");
    assert_eq!(turned(200.0, 10.0), "bluer");
    assert_eq!(turned(200.0, -10.0), "greener");
    assert_eq!(turned(265.0, 10.0), "more purple");
    assert_eq!(turned(355.0, 10.0), "redder");
}

#[test]
fn makes_no_hue_claim_for_greys() {
    assert_eq!(words([50.0, 2.0, 0.0], [60.0, -2.0, 0.0]), "lighter");
    assert_eq!(words([50.0, 0.0, 0.0], [50.0, 0.0, 8.0]), "more colourful");
}

#[test]
fn always_says_something() {
    assert_eq!(
        words([50.0, 0.0, 0.0], [50.5, 0.0, 0.0]),
        "slightly lighter"
    );
}
