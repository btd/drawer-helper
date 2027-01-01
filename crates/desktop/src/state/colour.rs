//! Any colour that the user wants to mix, without a project.

use std::sync::Arc;

use paint_core::{
    advice::{Recipe, TargetResult, Wanted},
    photo::Picture,
    projects::DataError,
};

use super::{FileProblem, Mixing};
use crate::work::{Outcome, Want};

#[derive(Debug)]
pub enum ColourProblem {
    File(FileProblem),
    InvalidCode,
    /// The colour of this paint is not known.
    NoColour(String),
}

#[derive(Debug, Default)]
pub struct AnyColour {
    /// The picture in which the colour is pointed at, with its name.
    pub picture: Option<(String, Arc<Picture>)>,
    /// A paint is being chosen.
    pub picks_paint: bool,
    pub problem: Option<ColourProblem>,
    want: Option<(u64, Want)>,
    result: Option<Outcome<Box<TargetResult>>>,
    pub mixing: Option<Mixing>,
}

impl AnyColour {
    /// Forgets the recipes of the colour before.
    pub fn ask(&mut self, number: u64, want: Want) {
        self.picks_paint = false;
        self.problem = None;
        self.want = Some((number, want));
        self.result = None;
    }

    /// What is wanted now, to ask for its recipes again.
    pub fn want(&self) -> Option<(u64, Want)> {
        self.want.clone()
    }

    pub fn is_waiting(&self) -> bool {
        self.want.is_some() && self.result.is_none()
    }

    /// An answer for a colour that is no longer wanted is dropped.
    pub fn answered(&mut self, number: u64, result: Outcome<Box<TargetResult>>) {
        if self.want.as_ref().is_some_and(|(own, _)| *own == number) {
            self.result = Some(result);
        }
    }

    pub fn result(&self) -> Option<&TargetResult> {
        self.result.as_ref()?.as_deref().ok()
    }

    pub fn error(&self) -> Option<&DataError> {
        self.result.as_ref()?.as_ref().err().map(|e| &**e)
    }

    /// A mix that starts with one of the recipes, or else with the best that can be mixed.
    pub fn mix(&mut self, recipe: Option<usize>) {
        let Some(result) = self.result() else { return };
        let chosen = recipe.and_then(|index| recipes_of(result).get(index).map(|r| r.0.clone()));
        let mixing = match chosen {
            None => Mixing::from(result),
            Some(chosen) => Mixing::from(&TargetResult {
                recommended: Some(chosen),
                ..result.clone()
            }),
        };
        self.mixing = Some(mixing);
    }
}

/// The recipes and whether each is the recommended one, the closest one first.
pub fn recipes_of(result: &TargetResult) -> Vec<(&Recipe, bool)> {
    let recommended = result.recommended.iter().map(|r| (r, true));
    let others = result.alternatives.iter().map(|r| (r, false));
    let mut all: Vec<_> = recommended.chain(others).collect();
    all.sort_by(|(a, _), (b, _)| a.delta_e.total_cmp(&b.delta_e));
    all
}

/// Whether a paint is wanted whose kind cannot be mixed from others.
pub fn is_unmixable(result: &TargetResult) -> bool {
    matches!(&result.target.wanted, Wanted::Paint(paint) if !paint.mixable)
}

#[cfg(test)]
mod tests {
    use paint_core::{
        advice::{Target, answer},
        catalogue::built_in,
        colour::Lab,
        mixer::KubelkaMunk,
        shelf::Shelf,
    };

    use super::*;
    use crate::state::{Place, State, parts_of};

    fn result(colour: Lab) -> Box<TargetResult> {
        let mut paints = Shelf::default().resolve(built_in());
        for paint in &mut paints {
            paint.owned = ["72.021", "72.001", "72.051"].contains(&paint.code.as_str());
        }
        let target = Target::new("any", Wanted::Colour(colour));
        let mut report = answer(&KubelkaMunk, &paints, vec![target]);
        Box::new(report.results.remove(0))
    }

    fn navy() -> Lab {
        Lab::new(25.0, 0.0, -25.0)
    }

    #[test]
    fn an_answer_for_a_former_colour_is_dropped() {
        let mut any = AnyColour::default();
        any.ask(1, Want::Colour(navy()));
        any.ask(2, Want::Colour(navy()));
        any.answered(1, Ok(result(navy())));
        assert!(any.is_waiting());
        any.answered(2, Ok(result(navy())));
        assert!(any.result().is_some() && !any.is_waiting());
        any.ask(3, Want::Colour(navy()));
        assert!(any.result().is_none(), "recipes of another colour");
    }

    #[test]
    fn a_mix_starts_with_the_chosen_recipe() {
        let mut any = AnyColour::default();
        any.mix(None);
        assert!(any.mixing.is_none());
        let grey = Lab::new(30.0, 0.0, -15.0);
        any.ask(1, Want::Colour(grey));
        any.answered(1, Ok(result(grey)));
        let last = recipes_of(any.result().unwrap()).len() - 1;
        assert!(last > 0);
        let expected = parts_of(recipes_of(any.result().unwrap())[last].0);
        any.mix(Some(last));
        assert_eq!(any.mixing.as_ref().unwrap().parts, expected);
    }

    #[test]
    fn a_free_mix_is_left_with_its_place_and_a_step_waits() {
        let mut state = State::default();
        let mut any = AnyColour::default();
        any.ask(1, Want::Colour(navy()));
        any.answered(1, Ok(result(navy())));
        state.any = Some(any);
        state.go(Place::Colour);
        assert_eq!(state.back(), Some(Place::Shelf));
        state.any.as_mut().unwrap().mix(None);
        state.go(Place::Mixing);
        assert!(state.is_free_mix() && state.mixing().is_some());
        assert_eq!(state.back(), Some(Place::Colour));
        state.go(Place::Colour);
        assert!(!state.is_free_mix() && state.mixing().is_none());
        assert!(state.any.as_ref().unwrap().result().is_some());
    }
}
