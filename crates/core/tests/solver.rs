use paint_core::{
    colour::{Colour, Lab, delta_e},
    mixer::KubelkaMunk,
    solver::{Closest, MAX_DROPS, Recipe, THIRD_PAINT_MARGIN, choose, closest_recipes},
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
    for closest in closest_recipes(&KubelkaMunk, &paints, &targets) {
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
    let [closest] = closest_recipes(&KubelkaMunk, &[grey, grey, grey], &[grey])
        .try_into()
        .unwrap();
    assert_eq!(closest[0].as_ref().unwrap().ingredients, [(0, 1)]);
    assert_eq!(closest[1].as_ref().unwrap().ingredients, [(0, 1), (1, 1)]);
    assert_eq!(choose(closest).unwrap().alternatives, []);
}

#[test]
fn few_or_no_paints_still_work() {
    let target = lab("#2F6F73");
    let none = closest_recipes(&KubelkaMunk, &[], &[target]).remove(0);
    assert!(choose(none).is_none());
    let one = closest_recipes(&KubelkaMunk, &[lab("#FFFFFF")], &[target]).remove(0);
    let choice = choose(one).unwrap();
    assert_eq!(choice.recommended.ingredients, [(0, 1)]);
    assert!((choice.recommended.delta_e - delta_e(target, lab("#FFFFFF"))).abs() < 1e-12);
}
