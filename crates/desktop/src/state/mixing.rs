//! A mix that the user puts together drop by drop. Nothing is saved before they use it.

use std::sync::Arc;

use paint_core::{
    advice::{Ingredient, Recipe, TargetResult},
    catalogue::ResolvedPaint,
    colour::Lab,
    mix::Mix,
    project::OwnIngredient,
    projects::DataError,
    solver::{MAX_DROPS, MAX_PAINTS},
};

use crate::work::{self, PaintId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub paint: PaintId,
    pub drops: u8,
}

/// Why nothing was changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    Drops,
    Paints,
    LastDrop,
}

/// Why a paint cannot be in a mix, with its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unfit {
    NotOwned(String),
    NotMixable(String),
    NoColour(String),
    /// The range that the mix is of.
    OtherSeries(String),
    /// A paint of the mix without a range.
    NoRange(String),
}

/// What can be added to a mix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kin {
    Any,
    /// Only paints of this range.
    Of(String),
    /// Nothing, because this paint has no range.
    Nothing(String),
}

impl Unfit {
    pub fn of(paint: &ResolvedPaint) -> Option<Self> {
        let why = if !paint.mixable {
            Self::NotMixable
        } else if !paint.owned {
            Self::NotOwned
        } else if paint.lab().is_none() {
            Self::NoColour
        } else {
            return None;
        };
        Some(why(paint.label()))
    }
}

#[derive(Clone, Debug)]
pub enum MixProblem {
    Limit(Limit),
    Unfit(Unfit),
    Data(Arc<DataError>),
}

#[derive(Debug, Default)]
pub struct Mixing {
    start: Vec<Part>,
    pub parts: Vec<Part>,
    /// A paint is being chosen.
    pub is_choosing: bool,
    pub problem: Option<MixProblem>,
}

pub fn parts_of(recipe: &Recipe) -> Vec<Part> {
    parts_of_mix(&recipe.ingredients)
}

pub fn parts_of_mix(ingredients: &[Ingredient]) -> Vec<Part> {
    let part = |i: &Ingredient| Part {
        paint: PaintId::of(&i.paint),
        drops: i.drops,
    };
    ingredients.iter().map(part).collect()
}

/// As the core takes them.
pub fn ingredients(parts: &[Part]) -> Vec<OwnIngredient> {
    let ingredient = |part: &Part| OwnIngredient {
        paint: part.paint.to_ref(),
        drops: part.drops.into(),
    };
    parts.iter().map(ingredient).collect()
}

impl Mixing {
    pub fn new(start: Vec<Part>) -> Self {
        Self {
            is_choosing: start.is_empty(),
            parts: start.clone(),
            start,
            ..Default::default()
        }
    }

    /// Starts with the recipe in use, or else with the best other one that can be mixed today.
    pub fn from(result: &TargetResult) -> Self {
        let is_ready = |r: &&Recipe| r.ingredients.iter().all(|i| Unfit::of(&i.paint).is_none());
        let mut recipes = result.recommended.iter().chain(&result.alternatives);
        let start = recipes.find(is_ready).map(parts_of);
        Self::new(start.unwrap_or_default())
    }

    pub fn drops(&self) -> u8 {
        self.parts.iter().map(|p| p.drops).sum()
    }

    pub fn has(&self, paint: &ResolvedPaint) -> bool {
        self.position(&PaintId::of(paint)).is_some()
    }

    fn position(&self, paint: &PaintId) -> Option<usize> {
        self.parts.iter().position(|p| p.paint == *paint)
    }

    fn refuse(&mut self, limit: Limit) {
        self.problem = Some(MixProblem::Limit(limit));
    }

    /// Opens the choice of another paint, if there is room for one.
    pub fn choose_paint(&mut self) {
        self.problem = None;
        if self.parts.len() >= MAX_PAINTS {
            self.refuse(Limit::Paints);
        } else if self.drops() >= MAX_DROPS {
            self.refuse(Limit::Drops);
        } else {
            self.is_choosing = true;
        }
    }

    fn first<'a>(&self, paints: &'a [ResolvedPaint]) -> Option<&'a ResolvedPaint> {
        self.parts.iter().find_map(|p| p.paint.find(paints))
    }

    pub fn kin(&self, paints: &[ResolvedPaint]) -> Kin {
        match self.first(paints) {
            None => Kin::Any,
            Some(first) => match &first.range {
                Some(range) => Kin::Of(range.clone()),
                None => Kin::Nothing(first.label()),
            },
        }
    }

    /// Why this paint cannot be beside those of the mix.
    fn apart(&self, paint: &ResolvedPaint, paints: &[ResolvedPaint]) -> Option<Unfit> {
        let first = self.first(paints)?;
        if PaintId::of(first) == PaintId::of(paint) || first.mixes_with(paint) {
            return None;
        }
        Some(match self.kin(paints) {
            Kin::Of(range) => Unfit::OtherSeries(range),
            _ => Unfit::NoRange(first.label()),
        })
    }

    /// Whether the paint can be added as a new one.
    pub fn takes(&self, paint: &ResolvedPaint, paints: &[ResolvedPaint]) -> bool {
        !self.has(paint) && Unfit::of(paint).is_none() && self.apart(paint, paints).is_none()
    }

    /// One more drop of a paint, which may be a new one.
    pub fn more(&mut self, paint: &ResolvedPaint, paints: &[ResolvedPaint]) {
        let unfit = Unfit::of(paint).or_else(|| self.apart(paint, paints));
        self.problem = unfit.map(MixProblem::Unfit);
        if self.problem.is_some() {
            return;
        }
        let id = PaintId::of(paint);
        let place = self.position(&id);
        if place.is_none() && self.parts.len() >= MAX_PAINTS {
            return self.refuse(Limit::Paints);
        }
        if self.drops() >= MAX_DROPS {
            return self.refuse(Limit::Drops);
        }
        self.is_choosing = false;
        match place {
            Some(place) => self.parts[place].drops += 1,
            None => self.parts.push(Part {
                paint: id,
                drops: 1,
            }),
        }
    }

    /// One drop less. Without its last drop, a paint is gone. The last drop of the mix stays, if
    /// its paint can still be used.
    pub fn less(&mut self, paint: &PaintId, is_fit: bool) {
        let Some(place) = self.position(paint) else {
            return;
        };
        self.problem = None;
        if self.drops() == 1 && is_fit {
            return self.refuse(Limit::LastDrop);
        }
        self.parts[place].drops -= 1;
        if self.parts[place].drops == 0 {
            self.parts.remove(place);
        }
        self.is_choosing |= self.parts.is_empty();
    }

    pub fn is_changed(&self) -> bool {
        self.parts != self.start
    }

    pub fn start_again(&mut self) {
        *self = Self::new(std::mem::take(&mut self.start));
    }

    /// Paints of the mix that can no longer be used.
    pub fn unfit(&self, paints: &[ResolvedPaint]) -> Vec<Unfit> {
        let known = self.parts.iter().filter_map(|p| p.paint.find(paints));
        known
            .filter_map(|p| Unfit::of(p).or_else(|| self.apart(p, paints)))
            .collect()
    }

    /// `None` if there is nothing to mix, or a paint can no longer be used.
    pub fn result(&self, paints: &[ResolvedPaint], wanted: Option<Lab>) -> Option<Mix> {
        work::try_mix(paints, &ingredients(&self.parts), wanted).ok()
    }
}

#[cfg(test)]
mod tests {
    use paint_core::{
        advice::{Target, Wanted, answer},
        catalogue::built_in,
        mixer::KubelkaMunk,
        shelf::Shelf as ShelfFile,
    };

    use super::*;

    const OWNED: [&str; 5] = ["72.001", "72.021", "72.051", "72.023", "72.056"];

    /// The catalogue, with some paints owned.
    fn paints() -> Vec<ResolvedPaint> {
        let mut all = ShelfFile::default().resolve(built_in());
        for paint in &mut all {
            paint.owned = paint.vendor == "Vallejo" && OWNED.contains(&paint.code.as_str());
        }
        all
    }

    fn paint<'a>(paints: &'a [ResolvedPaint], code: &str) -> &'a ResolvedPaint {
        id(code).find(paints).unwrap()
    }

    fn id(code: &str) -> PaintId {
        PaintId {
            vendor: "Vallejo".into(),
            code: code.into(),
        }
    }

    fn mix(parts: &[(&str, u8)]) -> Mixing {
        let part = |(code, drops): &(&str, u8)| Part {
            paint: id(code),
            drops: *drops,
        };
        Mixing::new(parts.iter().map(part).collect())
    }

    fn drops(mixing: &Mixing) -> Vec<(&str, u8)> {
        let parts = mixing.parts.iter();
        parts.map(|p| (p.paint.code.as_str(), p.drops)).collect()
    }

    fn limit(mixing: &Mixing) -> Option<Limit> {
        match mixing.problem {
            Some(MixProblem::Limit(limit)) => Some(limit),
            _ => None,
        }
    }

    #[test]
    fn drops_are_added_and_taken_away_one_by_one() {
        let paints = paints();
        let mut own = mix(&[("72.021", 2), ("72.001", 2)]);
        own.more(paint(&paints, "72.021"), &paints);
        assert_eq!(drops(&own), [("72.021", 3), ("72.001", 2)]);
        own.less(&id("72.001"), true);
        own.less(&id("72.001"), true);
        assert_eq!(drops(&own), [("72.021", 3)]);
        assert!(own.is_changed());
        own.start_again();
        assert_eq!(drops(&own), [("72.021", 2), ("72.001", 2)]);
        assert!(!own.is_changed());
    }

    #[test]
    fn a_paint_is_added_with_one_drop() {
        let paints = paints();
        let mut own = mix(&[("72.021", 1)]);
        own.choose_paint();
        assert!(own.is_choosing);
        own.more(paint(&paints, "72.001"), &paints);
        assert!(!own.is_choosing);
        own.more(paint(&paints, "72.001"), &paints);
        assert_eq!(drops(&own), [("72.021", 1), ("72.001", 2)]);
        // A paint that cannot be in a mix is refused with the reason.
        for (code, why) in [
            ("72.056", Unfit::NotMixable as fn(String) -> Unfit),
            ("72.010", Unfit::NotOwned),
        ] {
            let paint = paint(&paints, code);
            own.more(paint, &paints);
            let why = why(paint.label());
            assert!(matches!(&own.problem, Some(MixProblem::Unfit(p)) if *p == why));
        }
        assert_eq!(own.parts.len(), 2);
    }

    #[test]
    fn each_limit_is_named_and_changes_nothing() {
        let paints = paints();
        let mut full = mix(&[("72.021", 5), ("72.001", 1)]);
        full.more(paint(&paints, "72.021"), &paints);
        assert_eq!(limit(&full), Some(Limit::Drops));
        full.choose_paint();
        assert_eq!(limit(&full), Some(Limit::Drops));
        assert!(!full.is_choosing);
        assert_eq!(full.drops(), 6);
        full.less(&id("72.021"), true);
        assert_eq!(limit(&full), None, "it no longer applies");

        let mut three = mix(&[("72.021", 1), ("72.001", 1), ("72.051", 1)]);
        three.choose_paint();
        assert_eq!(limit(&three), Some(Limit::Paints));
        three.more(paint(&paints, "72.023"), &paints);
        assert_eq!(limit(&three), Some(Limit::Paints));
        assert_eq!(three.parts.len(), 3);

        let mut last = mix(&[("72.021", 1)]);
        last.less(&id("72.021"), true);
        assert_eq!(limit(&last), Some(Limit::LastDrop));
        assert_eq!(drops(&last), [("72.021", 1)]);
    }

    #[test]
    fn only_paints_of_one_series_are_put_together() {
        let mut paints = paints();
        for paint in &mut paints {
            paint.owned |= paint.code == "70.951";
            if paint.code == "72.051" {
                paint.range = None;
            }
        }
        let takes = |own: &Mixing, code: &str| own.takes(paint(&paints, code), &paints);
        let mut own = mix(&[]);
        assert_eq!(own.kin(&paints), Kin::Any);
        assert!(takes(&own, "70.951") && takes(&own, "72.051"));

        own.more(paint(&paints, "72.021"), &paints);
        assert_eq!(own.kin(&paints), Kin::Of("Game Color".into()));
        assert!(takes(&own, "72.001"));
        for code in ["70.951", "72.051"] {
            assert!(!takes(&own, code), "{code}");
            own.more(paint(&paints, code), &paints);
            let why = Unfit::OtherSeries("Game Color".into());
            assert!(matches!(&own.problem, Some(MixProblem::Unfit(p)) if *p == why));
        }
        assert_eq!(drops(&own), [("72.021", 1)]);

        let mut own = mix(&[("72.051", 1)]);
        assert!(matches!(own.kin(&paints), Kin::Nothing(_)));
        assert!(!takes(&own, "72.001"));
        own.more(paint(&paints, "72.051"), &paints);
        assert_eq!(drops(&own), [("72.051", 2)]);

        // From a time when this was possible.
        let old = mix(&[("72.021", 1), ("70.951", 1)]);
        assert_eq!(old.unfit(&paints).len(), 1);
    }

    #[test]
    fn a_paint_that_is_gone_from_the_shelf_can_only_be_taken_away() {
        let mut paints = paints();
        let mut own = mix(&[("72.021", 1)]);
        let wanted = Some(Lab::new(40.0, 0.0, -20.0));
        assert!(own.result(&paints, wanted).is_some());
        for paint in &mut paints {
            paint.owned &= paint.code != "72.021";
        }
        let label = paint(&paints, "72.021").label();
        assert_eq!(own.unfit(&paints), [Unfit::NotOwned(label)]);
        assert!(own.result(&paints, wanted).is_none());
        own.less(&id("72.021"), false);
        assert!(own.parts.is_empty() && own.is_choosing);
        assert!(own.result(&paints, wanted).is_none());
        own.more(paint(&paints, "72.001"), &paints);
        assert!(own.result(&paints, wanted).is_some());
    }

    #[test]
    fn it_starts_with_the_recipe_of_the_step_or_the_best_other_one() {
        let paints = paints();
        let target = Target::new("base", Wanted::Colour(Lab::new(45.0, 0.0, -15.0)));
        let mut result = answer(&KubelkaMunk, &paints, vec![target])
            .results
            .remove(0);
        assert!(result.recommended.is_some() && !result.alternatives.is_empty());
        let first = parts_of(result.recommended.as_ref().unwrap());
        assert_eq!(Mixing::from(&result).parts, first);
        for part in &mut result.recommended.as_mut().unwrap().ingredients {
            part.paint.owned = false;
        }
        let second = parts_of(&result.alternatives[0]);
        assert_eq!(Mixing::from(&result).parts, second);
        result.recommended = None;
        result.alternatives.clear();
        let empty = Mixing::from(&result);
        assert!(empty.parts.is_empty() && empty.is_choosing);
    }
}
