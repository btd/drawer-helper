//! The highlights of the area that is outlined: which suit it, small pictures of each, and what the
//! user chooses.

use std::sync::Arc;

use gpui_kit::{Context, RenderImage, Window};
use paint_core::{
    advice::Wanted,
    highlights::{Choices, Suggestion, wanted},
    plan::{AreaPlan, Step, Tones},
};

use crate::{
    Desk, on_screen,
    state::{AreaColour, Choosing, Outlining, Place},
    work::{AreaLook, HighlightAsk, HighlightPictures, Known},
};

/// What is known about the highlights of the area that is outlined. The old answer stays until the
/// new one is there.
#[derive(Default)]
pub(crate) struct Highlights {
    /// Number of the outlining.
    own: u64,
    asked: Option<AreaLook>,
    number: u64,
    is_answered: bool,
    pub suggestion: Option<Suggestion>,
    /// Those that were read from what is outlined.
    read: Option<Tones>,
    /// Whether pictures can be drawn, because there is a colour.
    pub has_colour: bool,
    pub not_visible: Vec<Step>,
    /// One for each of `Step::HIGHLIGHTS`.
    pub pictures: Vec<Arc<RenderImage>>,
    /// Not shown any more, and to be released.
    old: Vec<Arc<RenderImage>>,
}

impl Highlights {
    fn start(&mut self, own: u64) {
        let mut old = std::mem::take(&mut self.old);
        old.append(&mut self.pictures);
        *self = Self {
            own,
            number: self.number,
            is_answered: true,
            old,
            ..Default::default()
        };
    }
}

/// The steps that are painted with these highlights.
fn steps_with(highlights: &[Step]) -> Vec<Step> {
    if highlights.is_empty() {
        return vec![Step::Base];
    }
    let used = |step: &Step| !step.is_highlight() || highlights.contains(step);
    Step::ALL.into_iter().filter(used).collect()
}

impl Desk {
    /// Asks again as soon as something changes that decides about the highlights.
    pub(crate) fn ask_highlights(&mut self) {
        let own = self.state.outlining();
        let id = own.map_or(0, |o| o.id);
        if self.highlights.own != id {
            self.highlights.start(id);
        }
        let look = self.state.outlining().and_then(|own| self.look_of(own));
        let Some((area, stored)) = look.zip(self.stored()) else {
            return;
        };
        if self.highlights.asked.as_ref() == Some(&area) {
            return;
        }
        let known = &mut self.highlights;
        known.number += 1;
        known.is_answered = false;
        known.asked = Some(area.clone());
        self.work.highlights(HighlightAsk {
            number: known.number,
            stored,
            area,
        });
    }

    /// `None` as long as it has no place or no colour, or gets another colour.
    fn look_of(&self, own: &Outlining) -> Option<AreaLook> {
        if own.choosing.is_some() {
            return None;
        }
        let (id, outlines) = own.used()?;
        let open = self.state.open.as_ref()?;
        let picture = open.pictures().iter().find(|p| p.id == *id)?;
        let is_special = self.is_special(own);
        let given = |tones: Option<Tones>| tones.map_or(Known::Nothing, Known::Given);
        let known = match &own.colour {
            AreaColour::Outlined if picture.model.is_some() => return None,
            AreaColour::Outlined => {
                let planned = self.saved_tones(own);
                Known::Outlined(planned.filter(|_| self.is_as_planned(own)))
            }
            AreaColour::Point(point) => Known::Given(Tones::plain(point.colour?)),
            _ => given(self.known_tones(own)),
        };
        let input = own.opened.as_ref().map(|o| &o.area.input);
        let name = own.opened.as_ref().map(|o| o.area.name());
        let stored = self.stored()?;
        let others = stored.project.areas.iter();
        let others = others.filter(|a| Some(a.name()) != name && !a.input.outlines.is_empty());
        let others = others.filter(|a| a.input.picture.as_ref() == Some(&picture.label));
        Some(AreaLook {
            picture: picture.clone(),
            outlines: outlines.clone(),
            others: others.map(|a| a.input.outlines.clone()).collect(),
            known,
            said: input.and_then(|i| i.surface),
            share: input.and_then(|i| i.share),
            is_special,
        })
    }

    pub(crate) fn suggested(&mut self, number: u64, suggestion: Suggestion, tones: Option<Tones>) {
        let own = &mut self.highlights;
        if number != own.number {
            return;
        }
        own.suggestion = Some(suggestion);
        own.has_colour = tones.is_some();
        let is_read = own
            .asked
            .as_ref()
            .is_some_and(|a| matches!(a.known, Known::Outlined(_)));
        own.read = tones.filter(|_| is_read);
    }

    pub(crate) fn highlights_drawn(
        &mut self,
        number: u64,
        drawn: Option<Box<(Choices, HighlightPictures)>>,
    ) {
        let own = &mut self.highlights;
        if number != own.number {
            return;
        }
        own.is_answered = true;
        own.old.append(&mut own.pictures);
        if let Some((choices, pictures)) = drawn.map(|d| *d) {
            own.not_visible = choices.not_visible;
            let pictures = pictures.iter().map(|p| Arc::new(on_screen(p)));
            own.pictures = pictures.collect();
        }
    }

    pub(crate) fn release_highlights(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for image in self.highlights.old.drain(..) {
            cx.drop_image(image, Some(window));
        }
    }

    pub(crate) fn is_looking_at_highlights(&self) -> bool {
        self.state.place == Place::Outline && !self.highlights.is_answered
    }

    /// Whether the area is painted with one paint that cannot be mixed.
    pub(crate) fn is_special(&self, own: &Outlining) -> bool {
        match &own.colour {
            AreaColour::Paint(id) => self.state.paint(id).is_some_and(|p| !p.mixable),
            AreaColour::Saved => {
                let area = own.opened.as_ref().map(|o| o.area.name());
                area.and_then(|a| self.plan_of(a)).is_some_and(is_special)
            }
            AreaColour::Same(area) => self.plan_of(area).is_some_and(is_special),
            _ => false,
        }
    }

    /// Whether it has the place and the steps that it was planned with.
    fn is_as_planned(&self, own: &Outlining) -> bool {
        let Some(opened) = &own.opened else {
            return false;
        };
        let was_special = self.plan_of(opened.area.name()).is_some_and(is_special);
        own.has_saved_place()
            && own.steps == opened.area.input.steps
            && self.is_special(own) == was_special
    }

    /// The highlights that are on.
    pub fn chosen_highlights(&self, own: &Outlining) -> Vec<Step> {
        if let Some(steps) = &own.steps {
            let chosen = Step::HIGHLIGHTS.into_iter();
            return chosen.filter(|s| steps.contains(s)).collect();
        }
        let area = own.opened.as_ref().map(|o| o.area.name());
        if let Some(plan) = area.and_then(|a| self.plan_of(a))
            && self.is_as_planned(own)
        {
            return plan.highlights();
        }
        let suggestion = self.highlights.suggestion.as_ref();
        suggestion.map(|s| s.suggested.clone()).unwrap_or_default()
    }

    /// The colours that the area is planned with.
    fn saved_tones(&self, own: &Outlining) -> Option<Tones> {
        self.plan_of(own.opened.as_ref()?.area.name())?.tones()
    }

    /// The colours that are known before those of the highlights are worked out. `None` as long as
    /// it has none.
    pub(crate) fn known_tones(&self, own: &Outlining) -> Option<Tones> {
        if own.choosing == Some(Choosing::Mix)
            && let Some(mix) = self.area_mix(own)
        {
            return Some(Tones::plain(mix.predicted));
        }
        match &own.colour {
            AreaColour::Outlined => {
                let read = self
                    .highlights
                    .read
                    .filter(|_| self.highlights.own == own.id);
                read.or_else(|| self.saved_tones(own).filter(|_| !own.is_recoloured()))
            }
            AreaColour::Saved => self.saved_tones(own),
            AreaColour::Point(point) => point.colour.map(Tones::plain),
            AreaColour::Paint(paint) => self.state.paint(paint)?.lab().map(Tones::plain),
            AreaColour::Same(area) => self.plan_of(area)?.tones(),
            AreaColour::Mix(_, colour) => Some(Tones::plain(*colour)),
        }
    }

    /// What the part that is being painted looks like. `None` as long as it has no colour.
    pub(crate) fn own_tones(&self, own: &Outlining) -> Option<Tones> {
        let keeps_colour = !own.is_recoloured() && own.choosing != Some(Choosing::Mix);
        if keeps_colour && self.is_as_planned(own) {
            return self.saved_tones(own);
        }
        let known = self.known_tones(own)?;
        Some(wanted(known, &steps_with(&self.chosen_highlights(own))).0)
    }

    /// Turns a highlight on or off. From then on, the user has chosen.
    pub fn switch_highlight(&mut self, step: Step, cx: &mut Context<Self>) {
        let Some(own) = self.state.outlining() else {
            return;
        };
        let mut chosen = self.chosen_highlights(own);
        if chosen.contains(&step) {
            chosen.retain(|s| *s != step);
        } else {
            chosen.push(step);
        }
        self.sketch(cx, |own| {
            own.steps = Some(steps_with(&chosen));
            None
        });
        self.ask_pictures();
    }

    /// Shows all highlights until the page is left.
    pub fn show_all_highlights(&mut self, cx: &mut Context<Self>) {
        self.sketch(cx, |own| {
            own.shows_all = true;
            None
        });
    }
}

fn is_special(plan: &AreaPlan) -> bool {
    let mut steps = plan.steps.iter();
    steps.any(|s| matches!(&s.result.target.wanted, Wanted::Paint(p) if !p.mixable))
}
