#![allow(dead_code)]

use paint_core::{
    catalogue::{PaintRef, ResolvedPaint, built_in},
    colour::{Colour, Lab},
    shelf::{NewPaint, ShelfStore},
};

/// Game Color paints the shelf tests use as the user's collection.
pub const SHELF: [&str; 11] = [
    "72.001", "72.005", "72.008", "72.021", "72.023", "72.051", "72.096", "72.098", "72.101",
    "72.118", "72.119",
];

pub fn paints_with(codes: &[&str]) -> Vec<ResolvedPaint> {
    let dir = tempfile::tempdir().unwrap();
    let store = ShelfStore::new(dir.path(), built_in());
    let new = |code: &&str| NewPaint {
        paint: PaintRef {
            code: Some((*code).into()),
            ..Default::default()
        },
        ..Default::default()
    };
    store.add(codes.iter().map(new).collect()).unwrap();
    store.paints().unwrap()
}

/// 60 fixed colours spread over the whole screen range, including greys.
pub fn test_colours() -> Vec<[u8; 3]> {
    let mut colours: Vec<[u8; 3]> = (0..8).map(|n| [n * 36; 3]).collect();
    let mut seed: u32 = 7;
    let mut next = || {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (seed >> 16) as u8
    };
    colours.extend((0..52).map(|_| [next(), next(), next()]));
    colours
}

pub fn lab(rgb: [u8; 3]) -> Lab {
    Colour::Rgb(rgb).lab()
}
