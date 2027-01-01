//! The threads that draw small pictures of effects, and that plan an effect while it is brushed on.

use std::sync::{Arc, mpsc::Receiver};

use image::RgbImage;
use paint_core::{
    catalogue::ResolvedPaint,
    effects::Effect,
    ground::Ground,
    mixer::KubelkaMunk,
    painting::DETAILS_FROM,
    plan::{EffectPlan, Tones},
    project::{ProjectEffect, ProjectPicture, Shelf},
    projects::Stored,
    reference::Outline,
    replan::{Replan, replan},
    shows::Lies,
    weathering::{Layer, Paintwork, amounts, each_alone},
};

use super::{Answers, Told, coats};

/// Which small pictures are wanted.
#[derive(Clone, Debug, PartialEq)]
pub enum SmallPictures {
    /// Each of them alone.
    Each(Vec<Layer>),
    /// One effect with a little, some and a lot of it.
    Amounts(Layer),
}

/// Everything that decides how small pictures of effects look.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectLook {
    pub picture: ProjectPicture,
    pub coats: Vec<(Tones, Vec<Outline>)>,
    pub wanted: SmallPictures,
}

#[derive(Debug)]
pub struct EffectAsk {
    /// Tells answers apart.
    pub number: u64,
    pub stored: Arc<Stored>,
    pub look: EffectLook,
}

/// The painted picture that was looked at last, because other effects lie on the same.
struct Seen {
    id: String,
    coats: Vec<(Tones, Vec<Outline>)>,
    clean: RgbImage,
    ground: Ground,
}

impl Seen {
    fn of(stored: &Stored, look: &EffectLook) -> Option<Self> {
        // Why it cannot be read is told where it is shown.
        let picture = stored.open_picture(&look.picture).ok()?;
        let picture = picture.reduced(DETAILS_FROM);
        let relief = stored.relief(&look.picture);
        let work = Paintwork {
            coats: &coats(&look.coats),
            layers: &[],
            relief: relief.as_ref(),
            above: look.picture.above(),
        };
        Some(Self {
            id: look.picture.id.clone(),
            coats: look.coats.clone(),
            clean: work.clean(&picture),
            ground: work.ground(&picture),
        })
    }

    fn draw(&self, wanted: &SmallPictures) -> Vec<Option<RgbImage>> {
        match wanted {
            SmallPictures::Each(layers) => each_alone(&self.clean, &self.ground, layers),
            SmallPictures::Amounts(layer) => {
                let drawn = amounts(&self.clean, &self.ground, layer);
                drawn.into_iter().flatten().map(Some).collect()
            }
        }
    }
}

/// Only the newest pictures are drawn.
pub(super) fn draw(asks: &Receiver<EffectAsk>, answers: &Answers) {
    let mut last: Option<Seen> = None;
    while let Ok(first) = asks.recv() {
        let EffectAsk {
            number,
            stored,
            look,
        } = asks.try_iter().last().unwrap_or(first);
        let is_same = |seen: &Seen| seen.id == look.picture.id && seen.coats == look.coats;
        if !last.as_ref().is_some_and(is_same) {
            last = Seen::of(&stored, &look);
        }
        let drawn = last.as_ref().map(|seen| seen.draw(&look.wanted));
        answers.send(Told::EffectsDrawn(number, drawn.unwrap_or_default()));
    }
}

/// An effect as it is saved when the user is done with it.
#[derive(Debug)]
pub struct PlanAsk {
    /// Tells answers apart.
    pub number: u64,
    pub stored: Arc<Stored>,
    pub paints: Arc<Vec<ResolvedPaint>>,
    pub effect: Effect,
    pub change: Replan,
}

#[derive(Clone, Debug)]
pub struct Planned {
    pub effect: ProjectEffect,
    pub plan: EffectPlan,
    pub lies: Lies,
}

impl PlanAsk {
    fn plan(&self) -> Result<Planned, String> {
        let new = replan(&KubelkaMunk, &self.paints, &self.stored, &self.change)?;
        let project = new.project;
        let plan = project
            .view(&KubelkaMunk, &Shelf::new(&self.paints), &[])
            .plan;
        let effect = project.effects[project.effect(self.effect)?].clone();
        let lies = project.lies(&plan, &effect, |own| self.stored.picture_size(own));
        let mut plans = plan.effects.into_iter();
        let plan = plans.find(|p| p.effect == self.effect);
        Ok(Planned {
            effect,
            plan: plan.expect("each effect of a project is planned"),
            lies,
        })
    }
}

/// Only the newest state is planned.
pub(super) fn plan(asks: &Receiver<PlanAsk>, answers: &Answers) {
    while let Ok(first) = asks.recv() {
        let ask = asks.try_iter().last().unwrap_or(first);
        let planned = ask.plan().map(Box::new);
        answers.send(Told::EffectPlanned(ask.number, planned));
    }
}
