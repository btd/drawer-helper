mod common;

use common::one_series;
use paint_core::{
    colour::{Colour, Lab, delta_e},
    mixer::KubelkaMunk,
    solver::{
        Closest, MAX_DROPS, Recipe, THIRD_PAINT_MARGIN, Verdict, candidates, choose,
        closest_recipes,
    },
};

fn lab(hex: &str) -> Lab {
    Colour::Hex(hex.into()).lab()
}

fn recipe(paints: usize, delta_e: f64) -> Option<Recipe> {
    Some(Recipe {
        ingredients: (0..paints).map(|p| (p, 1)).collect(),
        predicted: Lab::new(50.0, 0.0, 0.0),
        delta_e,
    })
}

/// Number of paints in the recommended recipe and in each alternative.
fn chosen(errors: [f64; 3]) -> (usize, Vec<usize>) {
    let closest: Closest = [
        recipe(1, errors[0]),
        recipe(2, errors[1]),
        recipe(3, errors[2]),
    ];
    let choice = choose(closest).unwrap();
    let paints = |r: &Recipe| r.ingredients.len();
    (
        paints(&choice.recommended),
        choice.alternatives.iter().map(paints).collect(),
    )
}

#[test]
fn a_third_paint_must_win_by_the_margin() {
    let two = 1.9;
    assert_eq!(
        chosen([9.0, two, two - THIRD_PAINT_MARGIN + 0.01]),
        (2, vec![1])
    );
    assert_eq!(
        chosen([9.0, two, two - THIRD_PAINT_MARGIN - 0.01]),
        (3, vec![1, 2])
    );
}

#[test]
fn a_simpler_recipe_wins_unless_the_closer_one_beats_it_clearly() {
    assert_eq!(chosen([1.4, 0.2, 0.1]), (1, vec![2]));
    assert_eq!(chosen([1.8, 0.2, 0.1]), (2, vec![1]));
    assert_eq!(chosen([1.0, 1.0, 1.0]), (1, vec![]));
}

#[test]
fn a_simpler_recipe_with_a_worse_verdict_is_not_recommended() {
    assert_eq!(chosen([3.0, 1.6, 1.0]), (2, vec![1]));
    assert_eq!(chosen([6.0, 4.9, 4.8]), (2, vec![1]));
}

#[test]
fn recipes_have_whole_drops_in_lowest_terms() {
    let paints: Vec<_> = ["#FFFFFF", "#101010", "#C8102E", "#F5D400", "#0A3C9B"]
        .map(lab)
        .into();
    let targets: Vec<_> = ["#777777", "#D06010", "#305030", "#E8B0B0", "#2F6F73"]
        .map(lab)
        .into();
    for closest in closest_recipes(&KubelkaMunk, &one_series(&paints), &targets) {
        for (index, recipe) in closest.iter().enumerate() {
            let recipe = recipe.as_ref().unwrap();
            assert_eq!(recipe.ingredients.len(), index + 1);
            assert!(recipe.drops() <= MAX_DROPS);
            let divides = |n: u8| recipe.ingredients.iter().all(|(_, d)| d % n == 0);
            assert!(!(2..=MAX_DROPS).any(divides), "{recipe:?}");
        }
    }
}

#[test]
fn equal_recipes_prefer_fewer_drops_then_the_first_paint() {
    let grey = lab("#808080");
    let [closest] = closest_recipes(&KubelkaMunk, &one_series(&[grey, grey, grey]), &[grey])
        .try_into()
        .unwrap();
    assert_eq!(closest[0].as_ref().unwrap().ingredients, [(0, 1)]);
    assert_eq!(closest[1].as_ref().unwrap().ingredients, [(0, 1), (1, 1)]);
    assert_eq!(choose(closest).unwrap().alternatives, []);
}

#[test]
fn few_or_no_paints_still_work() {
    let target = lab("#2F6F73");
    let none = closest_recipes(&KubelkaMunk, &one_series(&[]), &[target]).remove(0);
    assert!(choose(none).is_none());
    let one = closest_recipes(&KubelkaMunk, &one_series(&[lab("#FFFFFF")]), &[target]).remove(0);
    let choice = choose(one).unwrap();
    assert_eq!(choice.recommended.ingredients, [(0, 1)]);
    assert!((choice.recommended.delta_e - delta_e(target, lab("#FFFFFF"))).abs() < 1e-12);
}

#[test]
fn candidates_are_the_best_recipes_near_the_closest_one() {
    let paints: Vec<_> = [
        "#FFFFFF", "#101010", "#C8102E", "#F5D400", "#0A3C9B", "#6B4A2B", "#4F7A3A", "#E07A20",
    ]
    .map(lab)
    .into();
    let targets: Vec<_> = [
        "#777777", "#D06010", "#305030", "#E8B0B0", "#2F6F73", "#8A6A4A", "#5C17A1",
    ]
    .map(lab)
    .into();
    let choices: Vec<_> = closest_recipes(&KubelkaMunk, &one_series(&paints), &targets)
        .into_iter()
        .map(|c| choose(c).unwrap())
        .collect();
    let asked: Vec<_> = targets.iter().copied().zip(&choices).collect();
    let found = candidates(&KubelkaMunk, &one_series(&paints), &asked);
    let sets: Vec<Vec<usize>> = (1_usize..1 << paints.len())
        .filter(|bits| bits.count_ones() <= 3)
        .map(|bits| (0..paints.len()).filter(|p| bits >> p & 1 == 1).collect())
        .collect();
    let mut three_paints_left_out = 0;
    for ((target, choice), found) in asked.iter().zip(&found) {
        let offered = || choice.alternatives.iter().chain([&choice.recommended]);
        let closest = |most: usize| {
            offered()
                .filter(|r| r.ingredients.len() <= most)
                .map(|r| r.delta_e)
                .fold(f64::INFINITY, f64::min)
        };
        // Every set of paints alone, solved by the normal search.
        let mut expected = Vec::new();
        for set in &sets {
            let own: Vec<_> = set.iter().map(|p| paints[*p]).collect();
            let [best] = closest_recipes(&KubelkaMunk, &one_series(&own), &[*target])
                .try_into()
                .unwrap();
            let best = best[set.len() - 1].clone().unwrap();
            let near = best.delta_e <= closest(3) + 1.5
                && Verdict::of(best.delta_e) == Verdict::of(closest(3));
            let earned = set.len() < 3 || closest(2) - best.delta_e >= THIRD_PAINT_MARGIN;
            three_paints_left_out += usize::from(near && !earned);
            if near && earned {
                expected.push((set.clone(), best.delta_e));
            }
        }
        expected.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        let found: Vec<_> = found
            .iter()
            .map(|r| {
                assert!(r.drops() <= MAX_DROPS);
                let set: Vec<_> = r.ingredients.iter().map(|(p, _)| *p).collect();
                (set, r.delta_e)
            })
            .collect();
        assert_eq!(found, expected);
        assert!(found.iter().any(|(_, error)| *error == closest(3)));
    }
    assert!(three_paints_left_out > 0);
    assert!(found.iter().any(|f| f.len() > 1));
}
