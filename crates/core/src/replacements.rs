//! What to do without a paint that the user cannot get.

use serde::{Deserialize, Serialize};

use crate::{
    advice::{Ingredient, Recipe, Stock},
    catalogue::{ResolvedPaint, Series, same_vendor},
    colour::{Lab, delta_e, describe_difference},
    edit::ProjectEdit,
    message::Problem,
    mixer::PigmentMixer,
    project::{Shelf, StepAt},
    projects::{DataError, ProjectStore, Seen},
    solver::{self, NEAR_LIMIT},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WayKind {
    /// From owned paints.
    Mix,
    /// Another paint of the same series, or of the same maker for one that is not mixed.
    SameSeries,
    /// A paint of the other maker, used pure.
    OtherSeries,
}

impl WayKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Mix => "mix",
            Self::SameSeries => "same_series",
            Self::OtherSeries => "other_series",
        }
    }
}

/// What was taken instead of a paint.
#[derive(Clone, Debug)]
pub enum With {
    Mix,
    Paint(Box<ResolvedPaint>),
}

#[derive(Clone, Debug)]
pub enum Instead {
    /// A recipe for each colour.
    Mix(Vec<Recipe>),
    /// One paint for all of them.
    Paint(Box<ResolvedPaint>),
}

/// The colour that a way is furthest from.
#[derive(Clone, Debug, PartialEq)]
pub struct Furthest {
    /// Which of the wanted colours it is.
    pub index: usize,
    pub wanted: Lab,
    pub offered: Lab,
    pub delta_e: f64,
}

impl Furthest {
    /// `None` if both look the same.
    pub fn difference(&self) -> Option<String> {
        (self.delta_e >= solver::CLOSE_LIMIT)
            .then(|| describe_difference(self.wanted, self.offered))
    }

    fn of(wanted: &[Lab], offered: impl Iterator<Item = Lab>) -> Option<Self> {
        let all = wanted.iter().zip(offered).enumerate();
        let all = all.map(|(index, (wanted, offered))| Self {
            index,
            wanted: *wanted,
            offered,
            delta_e: delta_e(*wanted, offered),
        });
        all.reduce(|most, next| {
            if next.delta_e > most.delta_e {
                next
            } else {
                most
            }
        })
    }
}

#[derive(Clone, Debug)]
pub struct Way {
    pub kind: WayKind,
    pub instead: Instead,
    /// Missing for a paint without a colour.
    pub furthest: Option<Furthest>,
}

impl Way {
    pub fn taken(&self) -> With {
        match &self.instead {
            Instead::Mix(_) => With::Mix,
            Instead::Paint(paint) => With::Paint(paint.clone()),
        }
    }

    pub fn title(&self, paint: &ResolvedPaint) -> String {
        match self.kind {
            WayKind::Mix => "Mix of owned paints".into(),
            WayKind::SameSeries if paint.mixable => "Same series".into(),
            WayKind::SameSeries => "Same maker".into(),
            WayKind::OtherSeries if paint.mixable => "Other maker, pure".into(),
            WayKind::OtherSeries => "Other maker".into(),
        }
    }

    fn is_near(&self) -> bool {
        self.furthest
            .as_ref()
            .is_none_or(|f| f.delta_e <= NEAR_LIMIT)
    }

    /// What is used for a colour. A paint is one drop of it.
    pub fn recipe(&self, index: usize, wanted: Lab) -> Option<Recipe> {
        match &self.instead {
            Instead::Mix(recipes) => recipes.get(index).cloned(),
            Instead::Paint(paint) => {
                let predicted = paint.lab()?;
                let paint = (**paint).clone();
                Some(Recipe {
                    ingredients: vec![Ingredient { paint, drops: 1 }],
                    predicted,
                    delta_e: delta_e(wanted, predicted),
                })
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Replacement {
    pub paint: ResolvedPaint,
    /// At most one of each kind, in the order of the kinds.
    pub ways: Vec<Way>,
    /// The best mix, if it is too far away to be one of the ways.
    pub far_mix: Option<Way>,
}

impl Replacement {
    pub fn way(&self, kind: WayKind) -> Option<&Way> {
        self.ways.iter().find(|w| w.kind == kind)
    }
}

/// The ways to these colours without the paint. Without colours, those to its own one.
pub fn replace<M: PigmentMixer>(
    mixer: &M,
    paints: &[ResolvedPaint],
    paint: &ResolvedPaint,
    wanted: &[Lab],
) -> Replacement {
    let own = paint.lab();
    let wanted = match wanted {
        // One that is used as it is stands for its own colour only.
        [] => own.as_slice(),
        _ if !paint.mixable => own.as_slice(),
        given => given,
    };
    let others = others(paints, paint);
    let mut mix = paint.mixable.then(|| mix(mixer, &others, wanted)).flatten();
    let far_mix = mix.take_if(|w| !w.is_near());
    let [same, other] = if paint.mixable {
        pure(&others, paint, wanted)
    } else {
        as_it_is(&others, paint)
    };
    Replacement {
        paint: paint.clone(),
        ways: [mix, same, other].into_iter().flatten().collect(),
        far_mix,
    }
}

pub(crate) fn others(paints: &[ResolvedPaint], paint: &ResolvedPaint) -> Vec<ResolvedPaint> {
    let others = paints.iter();
    let others = others.filter(|p| !p.is_same(&paint.vendor, &paint.code));
    others.cloned().collect()
}

/// The recipe to recommend for each colour. Empty if no paint can be mixed.
pub(crate) fn best_mixes<M: PigmentMixer>(
    mixer: &M,
    paints: &[ResolvedPaint],
    wanted: &[Lab],
) -> Vec<Recipe> {
    let stock = Stock::new(paints);
    let found = solver::closest_recipes(mixer, &stock.mixables(), wanted).into_iter();
    let recipes = found.filter_map(|c| Some(stock.recipe(solver::choose(c)?.recommended)));
    recipes.collect()
}

fn mix<M: PigmentMixer>(mixer: &M, paints: &[ResolvedPaint], wanted: &[Lab]) -> Option<Way> {
    let recipes = best_mixes(mixer, paints, wanted);
    Some(Way {
        kind: WayKind::Mix,
        furthest: Some(Furthest::of(wanted, recipes.iter().map(|r| r.predicted))?),
        instead: Instead::Mix(recipes),
    })
}

/// A paint to buy from the series of the paint, and one from the other maker.
fn pure(paints: &[ResolvedPaint], paint: &ResolvedPaint, wanted: &[Lab]) -> [Option<Way>; 2] {
    let of = |kind: WayKind, series: Option<Series>| {
        let here = |p: &&ResolvedPaint| p.mixable && p.can_be_bought() && p.series() == series;
        let all = paints.iter().filter(here).filter_map(|p| {
            let colour = p.lab()?;
            let furthest = Furthest::of(wanted, std::iter::repeat(colour))?;
            Some((p, furthest))
        });
        series.as_ref()?;
        closest(kind, all)
    };
    [
        of(WayKind::SameSeries, paint.series()),
        of(WayKind::OtherSeries, Some(other_series(paint))),
    ]
}

/// A paint of the same type, which may be owned, from each maker.
fn as_it_is(paints: &[ResolvedPaint], paint: &ResolvedPaint) -> [Option<Way>; 2] {
    let other = other_series(paint).vendor;
    [
        (WayKind::SameSeries, &paint.vendor),
        (WayKind::OtherSeries, &other),
    ]
    .map(|(kind, vendor)| {
        let can_be_used = |p: &ResolvedPaint| p.can_be_bought() || (p.owned && p.in_use);
        let here = |p: &&ResolvedPaint| {
            p.product_type == paint.product_type && same_vendor(&p.vendor, vendor) && can_be_used(p)
        };
        let mut here = paints.iter().filter(here);
        let Some(wanted) = paint.lab() else {
            let same = here.find(|p| p.name.eq_ignore_ascii_case(&paint.name))?;
            return Some(Way {
                kind,
                instead: Instead::Paint(Box::new(same.clone())),
                furthest: None,
            });
        };
        let all = here.filter_map(|p| Some((p, Furthest::of(&[wanted], [p.lab()?].into_iter())?)));
        closest(kind, all)
    })
}

fn closest<'a>(
    kind: WayKind,
    all: impl Iterator<Item = (&'a ResolvedPaint, Furthest)>,
) -> Option<Way> {
    let (paint, furthest) = all.min_by(|(_, a), (_, b)| a.delta_e.total_cmp(&b.delta_e))?;
    let way = Way {
        kind,
        instead: Instead::Paint(Box::new(paint.clone())),
        furthest: Some(furthest),
    };
    way.is_near().then_some(way)
}

/// Where a pure paint comes from: Warpaints Fanatic, and for its own paints Game Color.
pub fn other_series(paint: &ResolvedPaint) -> Series {
    const ARMY_PAINTER: &str = "The Army Painter";
    let (vendor, range) = if same_vendor(&paint.vendor, ARMY_PAINTER) {
        ("Vallejo", "Game Color")
    } else {
        (ARMY_PAINTER, "Warpaints Fanatic")
    };
    Series {
        vendor: vendor.into(),
        range: range.into(),
    }
}

/// What was changed in several projects.
#[derive(Debug, Default)]
pub struct Changed {
    /// Name of the project and the step.
    pub steps: Vec<(String, StepAt)>,
    /// The projects after the change. Each has its own undo.
    pub projects: Vec<Seen>,
    /// Projects that could not be changed, for example because someone else changed them.
    pub left_out: Vec<(String, DataError)>,
}

/// Does without a paint in all open steps of these projects that need it.
pub fn replace_in<M: PigmentMixer>(
    store: &ProjectStore,
    mixer: &M,
    paints: &[ResolvedPaint],
    (paint, with): (&ResolvedPaint, &With),
    projects: &[Seen],
) -> Changed {
    let edit = ProjectEdit {
        replace: Some((paint.clone(), with.clone())),
        ..Default::default()
    };
    let shelf = Shelf::new(paints);
    let change = |seen: &Seen| {
        let stored = store.find_revision(&seen.name, &seen.revision)?;
        let steps = stored.project.needing(paint);
        let edited = edit.apply(mixer, &shelf, &stored);
        let edited = edited.map_err(|e| DataError::Request(Problem::Call(e)))?;
        let saved = store.save_change(&stored, edited.project, &edited.pictures)?;
        Ok((saved.seen(), steps))
    };
    let mut changed = Changed::default();
    for seen in projects {
        match change(seen) {
            Ok((after, steps)) => {
                let steps = steps.into_iter().map(|(at, _)| (after.name.clone(), at));
                changed.steps.extend(steps);
                changed.projects.push(after);
            }
            Err(problem) => changed.left_out.push((seen.name.clone(), problem)),
        }
    }
    changed
}
