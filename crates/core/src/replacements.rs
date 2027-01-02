//! What to do without a paint that the user cannot get.

use serde::{Deserialize, Serialize};

use crate::{
    advice::{Ingredient, Recipe, Stock},
    catalogue::{ProductType, ResolvedPaint, Series, same_vendor},
    colour::{Lab, delta_e, describe_difference},
    compromise::settle,
    edit::ProjectEdit,
    look::Look,
    message::Problem,
    mixer::PigmentMixer,
    project::{Shelf, StepAt},
    projects::{DataError, ProjectStore, Seen},
    solver::{self, NEAR_LIMIT},
};

/// How far a metallic may be from the one that it replaces. Light changes how it looks more than
/// this, and the colours of most are only known roughly.
pub const METALLIC_LIMIT: f64 = 8.0;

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

/// A colour that a paint is needed for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Needed {
    pub colour: Lab,
    /// How far what is planned with the paint is from it.
    pub off_by: f64,
}

impl Needed {
    /// Nobody can ask for more than the paint itself does.
    pub(crate) fn allows(&self, offered: Lab) -> bool {
        delta_e(self.colour, offered) <= self.off_by.max(NEAR_LIMIT)
    }
}

impl From<Lab> for Needed {
    fn from(colour: Lab) -> Self {
        Self {
            colour,
            off_by: 0.0,
        }
    }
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

    fn new(index: usize, wanted: Lab, offered: Lab) -> Self {
        Self {
            index,
            wanted,
            offered,
            delta_e: delta_e(wanted, offered),
        }
    }

    fn of(all: impl Iterator<Item = Self>) -> Option<Self> {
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
    /// The wanted colours that the paint does not come near, with the mixes of owned paints for
    /// them.
    pub mixed: Vec<(usize, Recipe)>,
    /// Missing for a paint without a colour. Only of those that are not in `mixed`.
    pub furthest: Option<Furthest>,
}

impl Way {
    /// That of the colour which it is furthest from.
    pub fn look(&self) -> Look {
        match &self.instead {
            Instead::Mix(_) => Look::Flat,
            Instead::Paint(paint) => paint.look,
        }
    }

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

    /// What is used for a colour. A paint is one drop of it.
    pub fn recipe(&self, index: usize, wanted: Lab) -> Option<Recipe> {
        if let Some((_, recipe)) = self.mixed.iter().find(|(of, _)| *of == index) {
            return Some(recipe.clone());
        }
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

    /// Of the colour that is wanted. A paint that cannot be mixed is wanted itself.
    pub fn wanted_look(&self) -> Look {
        if self.paint.mixable {
            Look::Flat
        } else {
            self.paint.look
        }
    }
}

/// The ways to these colours without the paint. Without colours, those to its own one.
pub fn replace<M: PigmentMixer>(
    mixer: &M,
    paints: &[ResolvedPaint],
    paint: &ResolvedPaint,
    wanted: &[Needed],
) -> Replacement {
    let own = paint.lab().map(Needed::from);
    let wanted = match wanted {
        // One that is used as it is stands for its own colour only.
        [] => own.as_slice(),
        _ if !paint.mixable => own.as_slice(),
        given => given,
    };
    let others = others(paints, paint);
    let (mut mixed, mut far_mix) = (None, None);
    let [same, other] = if paint.mixable {
        let recipes = best_mixes(mixer, &others, wanted);
        let pure = pure(&others, paint, wanted, &recipes);
        let mut all = wanted.iter().zip(&recipes);
        let is_near = all.all(|(wanted, recipe)| wanted.allows(recipe.predicted));
        let way = mix(wanted, recipes);
        *(if is_near { &mut mixed } else { &mut far_mix }) = way;
        pure
    } else {
        as_it_is(&others, paint)
    };
    Replacement {
        paint: paint.clone(),
        ways: [mixed, same, other].into_iter().flatten().collect(),
        far_mix,
    }
}

pub(crate) fn others(paints: &[ResolvedPaint], paint: &ResolvedPaint) -> Vec<ResolvedPaint> {
    let others = paints.iter();
    let others = others.filter(|p| !p.is_same(&paint.vendor, &paint.code));
    others.cloned().collect()
}

/// The recipe to recommend for each colour. Empty if no paint can be mixed. What is not near enough
/// is the best compromise.
pub(crate) fn best_mixes<M: PigmentMixer>(
    mixer: &M,
    paints: &[ResolvedPaint],
    wanted: &[Needed],
) -> Vec<Recipe> {
    let stock = Stock::new(paints);
    let mixables = stock.mixables();
    let colours: Vec<_> = wanted.iter().map(|w| w.colour).collect();
    let found = solver::closest_recipes(mixer, &mixables, &colours).into_iter();
    let mut choices: Vec<_> = found.map(solver::choose).collect();
    let all = wanted.iter().zip(&mut choices);
    let all = all.filter_map(|(wanted, choice)| Some((wanted, choice.as_mut()?)));
    let far = all.filter(|(wanted, choice)| !wanted.allows(choice.recommended.predicted));
    let far = far.map(|(wanted, choice)| (wanted.colour, choice));
    settle(mixer, &mixables, far.collect());
    let recipes = choices.into_iter().flatten();
    recipes.map(|c| stock.recipe(c.recommended)).collect()
}

fn mix(wanted: &[Needed], recipes: Vec<Recipe>) -> Option<Way> {
    let all = wanted.iter().zip(&recipes).enumerate();
    let all = all.map(|(index, (w, recipe))| Furthest::new(index, w.colour, recipe.predicted));
    Some(Way {
        kind: WayKind::Mix,
        furthest: Some(Furthest::of(all)?),
        instead: Instead::Mix(recipes),
        mixed: Vec::new(),
    })
}

/// A paint to buy from the series of the paint, and one from the other maker. What it does not come
/// near, often the shadow, is mixed if a mix does.
fn pure(
    paints: &[ResolvedPaint],
    paint: &ResolvedPaint,
    wanted: &[Needed],
    mixes: &[Recipe],
) -> [Option<Way>; 2] {
    let of = |kind: WayKind, series: Option<Series>| {
        let here = |p: &&ResolvedPaint| p.mixable && p.can_be_bought() && p.series() == series;
        let all = paints.iter().filter(here).filter_map(|p| {
            let colour = p.lab()?;
            let (near, far): (Vec<_>, Vec<_>) =
                (wanted.iter().enumerate()).partition(|(_, w)| w.allows(colour));
            let mixed = far.into_iter().map(|(index, w)| {
                let mix = mixes.get(index).filter(|mix| w.allows(mix.predicted))?;
                Some((index, mix.clone()))
            });
            let mixed = mixed.collect::<Option<Vec<_>>>()?;
            let near = near.into_iter();
            let near = near.map(|(index, w)| Furthest::new(index, w.colour, colour));
            Some((p, mixed, Furthest::of(near)?))
        });
        series.as_ref()?;
        closest(kind, all)
    };
    [
        of(WayKind::SameSeries, paint.series()),
        of(WayKind::OtherSeries, Some(other_series(&paint.vendor))),
    ]
}

/// A paint of the same type, which may be owned, from each maker.
fn as_it_is(paints: &[ResolvedPaint], paint: &ResolvedPaint) -> [Option<Way>; 2] {
    let other = other_series(&paint.vendor).vendor;
    let limit = match paint.product_type {
        ProductType::Metallic => METALLIC_LIMIT,
        _ => NEAR_LIMIT,
    };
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
                mixed: Vec::new(),
                furthest: None,
            });
        };
        let all = here.filter_map(|p| {
            let found = Furthest::new(0, wanted, p.lab()?);
            (found.delta_e <= limit).then(|| (p, Vec::new(), found))
        });
        closest(kind, all)
    })
}

/// The paint that leaves the least to be mixed, then the closest.
fn closest<'a>(
    kind: WayKind,
    all: impl Iterator<Item = (&'a ResolvedPaint, Vec<(usize, Recipe)>, Furthest)>,
) -> Option<Way> {
    let (paint, mixed, furthest) = all.min_by(|(_, mixed_a, a), (_, mixed_b, b)| {
        let fewer = mixed_a.len().cmp(&mixed_b.len());
        fewer.then(a.delta_e.total_cmp(&b.delta_e))
    })?;
    Some(Way {
        kind,
        instead: Instead::Paint(Box::new(paint.clone())),
        mixed,
        furthest: Some(furthest),
    })
}

/// Where a pure paint comes from: Warpaints Fanatic, and for its own paints Game Color.
pub fn other_series(vendor: &str) -> Series {
    const ARMY_PAINTER: &str = "The Army Painter";
    let (vendor, range) = if same_vendor(vendor, ARMY_PAINTER) {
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
