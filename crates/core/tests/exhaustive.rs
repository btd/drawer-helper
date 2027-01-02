mod common;

use common::{SHELF, lab, one_series, paints_with, test_colours};
use paint_core::{
    colour::{Colour, Lab, delta_e},
    mixer::{KubelkaMunk, PigmentMixer},
    solver::closest_recipes,
};

/// A plain search written separately from the solver: every drop count from 0 to 6 for every paint
/// of every trio, without shortcuts.
fn brute_force(shelf: &[Lab], target: Lab) -> [f64; 3] {
    let pigments: Vec<_> = shelf
        .iter()
        .map(|c| KubelkaMunk.pigment(*c, None))
        .collect();
    let mut best = [f64::INFINITY; 3];
    for a in 0..pigments.len() {
        for b in 0..pigments.len() {
            for c in 0..pigments.len() {
                if a == b || b == c || a == c {
                    continue;
                }
                for drops in 0..343_u32 {
                    let counts = [drops % 7, drops / 7 % 7, drops / 49].map(|n| n as u8);
                    let total: u8 = counts.iter().sum();
                    if total == 0 || total > 6 {
                        continue;
                    }
                    let parts: Vec<_> = [a, b, c]
                        .iter()
                        .zip(counts)
                        .filter(|(_, n)| *n > 0)
                        .map(|(p, n)| (&pigments[*p], n))
                        .collect();
                    let error = delta_e(target, KubelkaMunk.mix(&parts));
                    let slot = &mut best[parts.len() - 1];
                    *slot = slot.min(error);
                }
            }
        }
    }
    best
}

fn shelf_labs() -> Vec<Lab> {
    let paints = paints_with(&SHELF);
    paints
        .iter()
        .filter(|p| p.owned && p.mixable)
        .filter_map(|p| p.lab())
        .collect()
}

#[test]
fn no_allowed_recipe_is_closer_than_the_one_found() {
    let shelf = &shelf_labs()[..7];
    let targets: Vec<Lab> = test_colours().into_iter().map(lab).collect();
    let found = closest_recipes(&KubelkaMunk, &one_series(shelf), &targets);
    for (target, closest) in targets.iter().zip(found) {
        let expected = brute_force(shelf, *target);
        for (recipe, expected) in closest.iter().zip(expected) {
            assert!((recipe.as_ref().unwrap().delta_e - expected).abs() < 1e-6);
        }
    }
}

#[test]
fn every_way_of_writing_a_colour_gives_the_same_recipe() {
    let shelf = shelf_labs();
    for rgb in test_colours() {
        let exact = lab(rgb);
        let [r, g, b] = rgb;
        let forms = [
            Colour::Rgb(rgb).lab(),
            Colour::Hex(format!("#{r:02x}{g:02x}{b:02x}")).lab(),
            Colour::Lab([exact.l, exact.a, exact.b]).lab(),
        ];
        let found = closest_recipes(&KubelkaMunk, &one_series(&shelf), &forms);
        assert!(found[0] == found[1] && found[1] == found[2], "{rgb:?}");
    }
}

#[test]
fn repeated_runs_give_the_same_result() {
    let shelf = shelf_labs();
    let targets: Vec<Lab> = test_colours().into_iter().map(lab).collect();
    assert_eq!(
        closest_recipes(&KubelkaMunk, &one_series(&shelf), &targets),
        closest_recipes(&KubelkaMunk, &one_series(&shelf), &targets)
    );
}
