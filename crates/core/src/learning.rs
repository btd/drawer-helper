//! What measured mixes teach about paints: how strong each one is in a mix, and the real colour of
//! the mixes themselves.

use std::sync::Arc;

use serde::Serialize;

use crate::{
    colour::{Lab, delta_e},
    mixer::{KubelkaMunk, KubelkaMunkPigment, PigmentMixer, blend},
};

/// Further than this from the measured colour, a mix is not explained by any strengths.
pub const UNEXPLAINED: f64 = 8.0;
/// A strength between these two can come from the photo alone.
const AS_EXPECTED: std::ops::RangeInclusive<f64> = 0.87..=1.15;

/// The logarithm of the largest strength. That of the smallest is its negative.
const LIMIT: f64 = 2.0 * std::f64::consts::LN_2;
const PHOTO_ERROR: f64 = 3.0;
/// How far the logarithm of a strength usually is from 0.
const USUAL: f64 = 0.7;
const FIRST_STEP: f64 = 0.4;
const LAST_STEP: f64 = 0.005;

/// A mix with its real colour.
#[derive(Clone, Debug, PartialEq)]
pub struct MeasuredMix {
    /// Places of the paints in the list, each with its drops.
    pub parts: Vec<(usize, u8)>,
    pub colour: Lab,
}

/// What is known about a paint from the mixes that it is in.
#[derive(Clone, Debug, PartialEq)]
pub struct Learned {
    /// Place of the paint in the list, as in the parts of a mix.
    pub paint: usize,
    /// How many drops one drop counts as. Only says something beside paints of the same group.
    pub strength: f64,
    /// `None` if the paint is only in mixes that no strengths explain.
    pub group: Option<usize>,
    pub measured: Vec<MeasuredMix>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Strength {
    Stronger,
    Weaker,
    AsExpected,
}

impl Learned {
    /// `None` without a group.
    pub fn in_words(&self) -> Option<Strength> {
        self.group?;
        Some(if AS_EXPECTED.contains(&self.strength) {
            Strength::AsExpected
        } else if self.strength > 1.0 {
            Strength::Stronger
        } else {
            Strength::Weaker
        })
    }
}

/// How a measured mix fits what is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Fit {
    Fits,
    /// No strengths explain it. It counts only for its own recipe.
    Alone,
    /// Strengths explain it, but other ones than the other mixes need.
    Apart,
}

/// The measured colour of these drops, if exactly this mix was measured.
pub(crate) fn measured<'a>(
    parts: impl ExactSizeIterator<Item = (Option<&'a Learned>, u8)> + Clone,
) -> Option<Lab> {
    let (first, _) = parts.clone().next()?;
    let all: u32 = parts.clone().map(|(_, drops)| u32::from(drops)).sum();
    let is_same = |mix: &&MeasuredMix| {
        let of_mix: u32 = mix.parts.iter().map(|(_, drops)| u32::from(*drops)).sum();
        let has = |(paint, drops): (Option<&Learned>, u8)| {
            let own = mix
                .parts
                .iter()
                .find(|(p, _)| Some(*p) == paint.map(|l| l.paint));
            own.is_some_and(|(_, own)| u32::from(*own) * all == u32::from(drops) * of_mix)
        };
        mix.parts.len() == parts.len() && parts.clone().all(has)
    };
    Some(first?.measured.iter().find(is_same)?.colour)
}

/// Whether the strengths of these paints can be compared.
pub(crate) fn are_connected<'a>(mut paints: impl Iterator<Item = Option<&'a Learned>>) -> bool {
    let group = |learned: Option<&Learned>| learned?.group;
    let Some(first) = paints.next().and_then(group) else {
        return false;
    };
    paints.all(|p| group(p) == Some(first))
}

pub struct Taught {
    /// For each paint. `None` if it is in no mix.
    pub paints: Vec<Option<Arc<Learned>>>,
    /// For each mix.
    pub fits: Vec<Fit>,
}

/// Works out the strengths of paints, given by their colours. A paint without a colour has `None`,
/// and a mix with it must not be given. The order of the mixes changes nothing.
pub fn learn(colours: &[Option<Lab>], mixes: &[MeasuredMix]) -> Taught {
    let mut order: Vec<_> = (0..mixes.len()).collect();
    order.sort_by(|a, b| {
        let [a, b] = [a, b].map(|i| &mixes[*i]);
        let channels = |mix: &MeasuredMix| [mix.colour.l, mix.colour.a, mix.colour.b];
        let by_colour = || {
            let pairs = channels(a).into_iter().zip(channels(b));
            pairs.map(|(a, b)| a.total_cmp(&b)).find(|o| o.is_ne())
        };
        a.parts
            .cmp(&b.parts)
            .then_with(|| by_colour().unwrap_or(std::cmp::Ordering::Equal))
    });

    let mut search = Search {
        pigments: vec![None; colours.len()],
        strengths: vec![0.0; colours.len()],
    };
    for (paint, _) in mixes.iter().flat_map(|m| &m.parts) {
        let colour = colours[*paint].expect("a mix of paints with a colour");
        let pigment = || Arc::new(KubelkaMunk.pigment(colour, None));
        search.pigments[*paint].get_or_insert_with(pigment);
    }

    let mut fits = vec![Fit::Fits; mixes.len()];
    let mut groups: Vec<Option<usize>> = vec![None; colours.len()];
    for &index in &order {
        let mix = &mixes[index];
        if search.explain(mix) > UNEXPLAINED {
            fits[index] = Fit::Alone;
            continue;
        }
        let own: Vec<_> = mix.parts.iter().filter_map(|(p, _)| groups[*p]).collect();
        let places = mix.parts.iter().map(|(p, _)| *p);
        let first = own.iter().copied().chain(places.clone()).min();
        for group in groups
            .iter_mut()
            .filter(|g| g.is_some_and(|g| own.contains(&g)))
        {
            *group = first;
        }
        places.for_each(|p| groups[p] = first);
    }

    let mut known: Vec<_> = groups.iter().flatten().copied().collect();
    known.sort_unstable();
    known.dedup();
    for group in known {
        let paints: Vec<_> = (0..colours.len())
            .filter(|p| groups[*p] == Some(group))
            .collect();
        let used = order.iter().filter(|i| fits[**i] == Fit::Fits);
        let used = used.map(|i| (*i, &mixes[*i]));
        let used: Vec<_> = used
            .filter(|(_, m)| groups[m.parts[0].0] == Some(group))
            .collect();
        let own: Vec<_> = used.iter().map(|(_, mix)| *mix).collect();
        search.find(&paints, &own, USUAL);
        for (index, mix) in used {
            if search.distance(mix) > UNEXPLAINED {
                fits[index] = Fit::Apart;
            }
        }
    }

    let learned = |paint: usize| {
        let has = |m: &&MeasuredMix| m.parts.iter().any(|(p, _)| *p == paint);
        let measured: Vec<_> = order
            .iter()
            .map(|i| &mixes[*i])
            .filter(has)
            .cloned()
            .collect();
        let strength = search.strengths[paint].exp();
        (!measured.is_empty()).then(|| {
            Arc::new(Learned {
                paint,
                strength,
                group: groups[paint],
                measured,
            })
        })
    };
    Taught {
        paints: (0..colours.len()).map(learned).collect(),
        fits,
    }
}

/// How far a mix of paints with these colours is from `colour` with the strengths that explain it
/// best. A paint counts as `drops`.
pub(crate) fn explained_to(parts: &[(Lab, u8)], colour: Lab) -> f64 {
    let pigments = parts
        .iter()
        .map(|(colour, _)| KubelkaMunk.pigment(*colour, None));
    let mut search = Search {
        pigments: pigments.map(|p| Some(Arc::new(p))).collect(),
        strengths: vec![0.0; parts.len()],
    };
    let drops = parts.iter().map(|(_, drops)| *drops);
    search.explain(&MeasuredMix {
        parts: drops.enumerate().collect(),
        colour,
    })
}

struct Search {
    pigments: Vec<Option<Arc<KubelkaMunkPigment>>>,
    /// As logarithms, so that twice as strong is as far as half as strong.
    strengths: Vec<f64>,
}

impl Search {
    fn distance(&self, mix: &MeasuredMix) -> f64 {
        let part = |(paint, drops): &(usize, u8)| {
            let pigment = self.pigments[*paint].as_deref();
            let strength = self.strengths[*paint].exp();
            (pigment.expect("made for every mix"), *drops, strength)
        };
        delta_e(blend(mix.parts.iter().map(part)), mix.colour)
    }

    /// The distance with the strengths that suit this mix best, which are forgotten again.
    fn explain(&mut self, mix: &MeasuredMix) -> f64 {
        let paints: Vec<_> = mix.parts.iter().map(|(paint, _)| *paint).collect();
        self.find(&paints, &[mix], f64::INFINITY);
        let distance = self.distance(mix);
        paints.iter().for_each(|p| self.strengths[*p] = 0.0);
        distance
    }

    /// Moves one strength after the other, as long as that helps.
    fn find(&mut self, paints: &[usize], mixes: &[&MeasuredMix], usual: f64) {
        let own = |paint: &usize| {
            let has = |m: &&&MeasuredMix| m.parts.iter().any(|(p, _)| p == paint);
            (
                *paint,
                mixes.iter().filter(has).copied().collect::<Vec<_>>(),
            )
        };
        let paints: Vec<(usize, Vec<&MeasuredMix>)> = paints.iter().map(own).collect();
        let cost = |search: &Self, paint: usize, mixes: &[&MeasuredMix]| {
            let errors = mixes
                .iter()
                .map(|m| (search.distance(m) / PHOTO_ERROR).powi(2));
            (search.strengths[paint] / usual).powi(2) + errors.sum::<f64>()
        };
        let mut step = FIRST_STEP;
        while step > LAST_STEP {
            let mut moved = false;
            for (paint, mixes) in &paints {
                let mut least = cost(self, *paint, mixes);
                for by in [step, -step] {
                    let before = self.strengths[*paint];
                    self.strengths[*paint] = (before + by).clamp(-LIMIT, LIMIT);
                    let now = cost(self, *paint, mixes);
                    if now < least - 1e-9 {
                        least = now;
                        moved = true;
                    } else {
                        self.strengths[*paint] = before;
                    }
                }
            }
            if !moved {
                step /= 2.0;
            }
        }
    }
}
