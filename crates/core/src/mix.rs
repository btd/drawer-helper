//! What a mix of given drops looks like, and what one more drop does. Nothing is saved.

use crate::{
    advice::{Ingredient, predict},
    catalogue::ResolvedPaint,
    colour::{Difference, Lab, delta_e, difference},
    mixer::PigmentMixer,
    project::{OwnIngredient, Shelf, common_divisor, read_ingredients},
    solver::{MAX_DROPS, Verdict},
};

/// How a mix compares with the wanted colour.
#[derive(Clone, Debug, PartialEq)]
pub struct Compared {
    pub delta_e: f64,
    /// How the mix is. `None` if it is close.
    pub difference: Option<Difference>,
    pub verdict: Verdict,
}

#[derive(Clone, Debug)]
pub struct OneMore {
    /// The paint that gets one more drop.
    pub paint: ResolvedPaint,
    pub predicted: Lab,
    pub compared: Option<Compared>,
}

#[derive(Clone, Debug)]
pub struct Mix {
    /// The drops as they were given.
    pub ingredients: Vec<Ingredient>,
    pub predicted: Lab,
    pub wanted: Option<Lab>,
    pub compared: Option<Compared>,
    /// For each paint of the mix. Empty if there is no room for another drop.
    pub one_more: Vec<OneMore>,
}

fn compare(wanted: Lab, predicted: Lab) -> Compared {
    let distance = delta_e(wanted, predicted);
    let verdict = Verdict::of(distance);
    Compared {
        delta_e: distance,
        difference: (verdict != Verdict::Close).then(|| difference(wanted, predicted)),
        verdict,
    }
}

pub fn try_mix<M: PigmentMixer>(
    mixer: &M,
    shelf: &Shelf<'_>,
    ingredients: &[OwnIngredient],
    wanted: Option<Lab>,
) -> Result<Mix, String> {
    let read = read_ingredients(ingredients, shelf)?;
    let total: u64 = read.iter().map(|(_, drops)| drops).sum();
    if total > u64::from(MAX_DROPS) {
        return Err(format!(
            "it has {total} drops, and at most {MAX_DROPS} are allowed"
        ));
    }
    let ingredients: Vec<Ingredient> = read
        .into_iter()
        .map(|(paint, drops)| Ingredient {
            paint,
            drops: drops as u8,
        })
        .collect();
    let predict = |ingredients: &[Ingredient]| {
        predict(mixer, ingredients).ok_or_else(|| "a paint has no colour value".to_owned())
    };
    let predicted = predict(&ingredients)?;
    let mut one_more = Vec::new();
    if total < u64::from(MAX_DROPS) {
        for index in 0..ingredients.len() {
            let mut more = ingredients.clone();
            more[index].drops += 1;
            let predicted = predict(&more)?;
            one_more.push(OneMore {
                paint: more.swap_remove(index).paint,
                predicted,
                compared: wanted.map(|w| compare(w, predicted)),
            });
        }
    }
    Ok(Mix {
        compared: wanted.map(|w| compare(w, predicted)),
        ingredients,
        predicted,
        wanted,
        one_more,
    })
}

impl Mix {
    /// The same mix with as few drops as possible, if that is fewer.
    pub fn with_fewer_drops(&self) -> Option<Vec<Ingredient>> {
        let drops = self.ingredients.iter().map(|i| u64::from(i.drops));
        let divisor = drops.fold(0, common_divisor) as u8;
        let fewer = |i: &Ingredient| Ingredient {
            paint: i.paint.clone(),
            drops: i.drops / divisor,
        };
        (divisor > 1).then(|| self.ingredients.iter().map(fewer).collect())
    }
}
