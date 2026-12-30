use paint_desktop::{drawing::BRUSH, look::*};

fn light(colour: u32) -> f64 {
    let channel = |shift: u32| {
        let v = f64::from((colour >> shift) & 0xff) / 255.0;
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
}

fn contrast(a: u32, b: u32) -> f64 {
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

const SURFACES: [u32; 4] = [GROUND, PANEL, RAISED, EDGE_DARK];

#[test]
fn text_is_readable_on_every_surface() {
    for surface in SURFACES {
        for text in [TEXT, DIM] {
            assert!(contrast(text, surface) >= 4.5, "{text:x} on {surface:x}");
        }
    }
}

#[test]
fn frames_and_marks_are_visible_on_every_surface() {
    for surface in SURFACES {
        for mark in [FRAME, ACCENT] {
            assert!(contrast(mark, surface) >= 3.0, "{mark:x} on {surface:x}");
        }
    }
}

#[test]
fn every_colour_has_a_visible_border() {
    assert!(contrast(EDGE_LIGHT, TILE) >= 3.0);
    assert!(contrast(EDGE_DARK, EDGE_LIGHT) >= 3.0);
    // Every grey, so also white, black, the background and the tile.
    for grey in (0..=0xff).map(|v| v * 0x01_01_01) {
        let best = contrast(EDGE_DARK, grey).max(contrast(EDGE_LIGHT, grey));
        assert!(best >= 3.0, "{grey:x}");
    }
}

#[test]
fn everything_but_the_accent_is_grey() {
    for colour in [
        GROUND, PANEL, RAISED, LINE, FRAME, TEXT, DIM, TILE, EDGE_DARK, EDGE_LIGHT,
    ] {
        assert_eq!(colour % 0x01_01_01, 0, "{colour:x}");
    }
}

#[test]
fn sizes_are_those_of_the_contract() {
    const {
        assert!(
            SMALL_TEXT >= 16.0 && TITLE_TEXT > SMALL_TEXT && BIG_TEXT >= 26.0 && CONTROL >= 44.0
        );
        assert!(SAMPLE_BIG >= 120.0 && SAMPLE_SMALL >= 80.0);
        assert!(BRUSH == 16.0);
    }
}
