//! How paints are drawn.

use image::RgbImage;
use paint_core::{
    catalogue::{ProductType, built_in},
    colour::{Colour, Lab, delta_e, screen_hex},
    look::{Look, picture},
    shelf::Shelf,
};

const SIZES: [[u32; 2]; 5] = [[44, 44], [80, 80], [120, 120], [300, 80], [60, 200]];

fn hex(text: &str) -> Lab {
    Colour::Hex(text.into()).lab()
}

fn lab(pixel: [u8; 3]) -> Lab {
    let [r, g, b] = pixel;
    hex(&format!("#{r:02X}{g:02X}{b:02X}"))
}

fn draw(look: Look, colour: Lab, size: [u32; 2]) -> RgbImage {
    picture(look, colour, size).unwrap()
}

/// The share of the area that has exactly this colour.
fn unchanged(image: &RgbImage, colour: Lab) -> f64 {
    let own = screen_hex(colour);
    let same = image.pixels().filter(|p| {
        let [r, g, b] = p.0;
        format!("#{r:02X}{g:02X}{b:02X}") == own
    });
    same.count() as f64 / f64::from(image.width() * image.height())
}

/// The darkest and the lightest colour.
fn ends(image: &RgbImage) -> [Lab; 2] {
    let light = |p: &&image::Rgb<u8>| p.0.iter().map(|v| u32::from(*v)).sum::<u32>();
    let (dark, bright) = (
        image.pixels().min_by_key(light),
        image.pixels().max_by_key(light),
    );
    [dark, bright].map(|p| lab(p.unwrap().0))
}

/// Every colour that a paint with this look has, black, and white.
fn colours(look: Look) -> Vec<Lab> {
    let paints = Shelf::default().resolve(built_in());
    let own = paints.iter().filter(|p| p.look == look);
    let mut all: Vec<_> = own.filter_map(|p| p.lab()).collect();
    assert!(!all.is_empty(), "{look:?}");
    all.extend([hex("#000000"), hex("#FFFFFF"), hex("#808080")]);
    all
}

#[test]
fn at_least_half_keeps_the_colour_at_every_size() {
    for look in Look::ALL {
        let few = colours(look)
            .into_iter()
            .step_by(12)
            .chain([hex("#FFFFFF")]);
        for colour in few {
            for size in SIZES {
                let share = unchanged(&draw(look, colour, size), colour);
                let hex = screen_hex(colour);
                assert!(share >= 0.5, "{look:?} {hex} {size:?}: {share:.2}");
                assert_eq!(share == 1.0, look == Look::Flat, "{look:?} {hex} {size:?}");
            }
        }
    }
}

#[test]
fn a_look_shows_on_every_colour() {
    for look in [Look::Metal, Look::Wet, Look::Glow, Look::Rough] {
        for colour in colours(look) {
            let [dark, bright] = ends(&draw(look, colour, [80, 80]));
            let hex = screen_hex(colour);
            assert!(delta_e(dark, bright) >= 10.0, "{look:?} {hex}");
            let is_light = colour.l > 85.0;
            if matches!(look, Look::Metal | Look::Wet) && !is_light {
                assert!(delta_e(colour, bright) >= 5.0, "{look:?} {hex}");
            }
        }
    }
}

#[test]
fn the_same_paint_is_drawn_the_same_way() {
    for look in Look::ALL {
        let once = || draw(look, hex("#C4905E"), [80, 80]);
        assert_eq!(once(), once());
    }
}

/// A wide field is a longer one, not a stretched one.
#[test]
fn parts_follow_the_shorter_side() {
    let colour = hex("#A7ACB0");
    let changed = |size: [u32; 2]| {
        let image = draw(Look::Wet, colour, size);
        (1.0 - unchanged(&image, colour)) * f64::from(size[0] * size[1])
    };
    let (square, wide) = (changed([80, 80]), changed([320, 80]));
    assert!((square - wide).abs() < 2.0, "{square} {wide}");
}

#[test]
fn a_type_has_its_usual_look() {
    for kind in ProductType::ALL {
        let expected = match kind {
            ProductType::Metallic => Look::Metal,
            _ => Look::Flat,
        };
        assert_eq!(Look::of(kind), expected);
    }
}
