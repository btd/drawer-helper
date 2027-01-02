//! Predicts the colour of mixed paints.

use std::sync::Arc;

use palette::{IntoColor, Xyz, white_point::D65};

use crate::{
    colour::{Lab, linear_rgb},
    learning::{Learned, are_connected, measured},
    spectra::{BANDS, BASE, MATCHING},
};

/// Mixing model. Colours go in and out as CIELAB, without rounding.
pub trait PigmentMixer: Sync {
    type Pigment: Sync;

    /// `learned` is what measured mixes say about the paint.
    fn pigment(&self, colour: Lab, learned: Option<&Arc<Learned>>) -> Self::Pigment;

    /// The colour of the given numbers of equal drops.
    fn mix(&self, parts: &[(&Self::Pigment, u8)]) -> Lab;
}

/// Single-constant Kubelka-Munk model, as used by spectral.js.
#[derive(Clone, Copy, Debug, Default)]
pub struct KubelkaMunk;

pub struct KubelkaMunkPigment {
    colour: Lab,
    absorption: [f64; BANDS],
    luminance: f64,
    learned: Option<Arc<Learned>>,
}

impl PigmentMixer for KubelkaMunk {
    type Pigment = KubelkaMunkPigment;

    fn pigment(&self, colour: Lab, learned: Option<&Arc<Learned>>) -> KubelkaMunkPigment {
        let reflectance = reflectance(linear_rgb(colour).map(|v| v.clamp(0.0, 1.0)));
        KubelkaMunkPigment {
            colour,
            absorption: reflectance.map(|r| (1.0 - r).powi(2) / (2.0 * r)),
            luminance: sum(&MATCHING[1], &reflectance).max(f64::EPSILON),
            learned: learned.cloned(),
        }
    }

    fn mix(&self, parts: &[(&KubelkaMunkPigment, u8)]) -> Lab {
        if let [(only, _)] = parts {
            return only.colour;
        }
        let learned = parts
            .iter()
            .map(|(p, drops)| (p.learned.as_deref(), *drops));
        if let Some(colour) = measured(learned.clone()) {
            return colour;
        }
        let connected = are_connected(learned.map(|(learned, _)| learned));
        blend(parts.iter().map(|(pigment, drops)| {
            let learned = pigment.learned.as_ref().filter(|_| connected);
            (*pigment, *drops, learned.map_or(1.0, |l| l.strength))
        }))
    }
}

/// The colour of paints with their drops, where each drop counts as `strength` drops.
pub(crate) fn blend<'a>(parts: impl Iterator<Item = (&'a KubelkaMunkPigment, u8, f64)>) -> Lab {
    let mut absorption = [0.0; BANDS];
    let mut total = 0.0;
    for (pigment, drops, strength) in parts {
        let concentration = f64::from(drops).powi(2) * pigment.luminance * strength.powi(2);
        total += concentration;
        for (sum, own) in absorption.iter_mut().zip(&pigment.absorption) {
            *sum += own * concentration;
        }
    }
    let reflectance = absorption.map(|sum| {
        let ks = sum / total;
        1.0 + ks - (ks * ks + 2.0 * ks).sqrt()
    });
    let [x, y, z] = MATCHING.each_ref().map(|row| sum(row, &reflectance));
    Xyz::<D65, f64>::new(x, y, z).into_color()
}

fn sum(weights: &[f64; BANDS], values: &[f64; BANDS]) -> f64 {
    weights.iter().zip(values).map(|(w, v)| w * v).sum()
}

/// Splits a linear RGB colour into seven base colours with known spectra.
fn reflectance([r, g, b]: [f64; 3]) -> [f64; BANDS] {
    let white = r.min(g).min(b);
    let (r, g, b) = (r - white, g - white, b - white);
    let amounts = [
        white,
        g.min(b),
        r.min(b),
        r.min(g),
        (r - b).min(r - g).max(0.0),
        (g - b).min(g - r).max(0.0),
        (b - g).min(b - r).max(0.0),
    ];
    std::array::from_fn(|band| {
        let value: f64 = amounts
            .iter()
            .zip(&BASE)
            .map(|(a, base)| a * base[band])
            .sum();
        value.max(f64::EPSILON)
    })
}
