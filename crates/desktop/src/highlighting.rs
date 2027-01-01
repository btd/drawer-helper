//! The shadow and the highlights of the area that is outlined: which suit it, small pictures of
//! each, what the user chooses, and where a highlight is taken away.

use std::sync::Arc;

use gpui_kit::{Context, RenderImage, Window};
use paint_core::{
    highlights::{Choices, Suggestion, wanted},
    outline::Mark,
    plan::{AreaPlan, Step, Tones},
    shows::Spread,
};

use crate::{
    Desk, Shown,
    brushing::marks_after,
    drawing::BRUSH,
    look, on_screen,
    outlining::CANVAS,
    state::{AreaColour, Choosing, Outlining, Place},
    work::{AreaLook, HighlightAsk, HighlightPictures, Known, PictureSize},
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
    /// One for each of `Step::CHOICES`.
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
                area.and_then(|a| self.plan_of(a))
                    .is_some_and(AreaPlan::is_special)
            }
            AreaColour::Same(area) => self.plan_of(area).is_some_and(AreaPlan::is_special),
            _ => false,
        }
    }

    /// Whether it has the place and the steps that it was planned with.
    fn is_as_planned(&self, own: &Outlining) -> bool {
        let Some(opened) = &own.opened else {
            return false;
        };
        let was_special = self
            .plan_of(opened.area.name())
            .is_some_and(AreaPlan::is_special);
        own.has_saved_place()
            && own.steps == opened.area.input.steps
            && self.is_special(own) == was_special
    }

    /// The shadow and the highlights that are on.
    pub fn chosen_steps(&self, own: &Outlining) -> Vec<Step> {
        if let Some(steps) = &own.steps {
            let chosen = Step::CHOICES.into_iter();
            return chosen.filter(|s| steps.contains(s)).collect();
        }
        let area = own.opened.as_ref().map(|o| o.area.name());
        if let Some(plan) = area.and_then(|a| self.plan_of(a))
            && self.is_as_planned(own)
        {
            return plan.chosen();
        }
        let suggestion = self.highlights.suggestion.as_ref();
        suggestion.map(Suggestion::steps).unwrap_or_default()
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
        Some(wanted(known, &self.chosen_steps(own)).0)
    }

    /// Turns the shadow or a highlight on or off. From then on, the user has chosen.
    pub fn switch_step(&mut self, step: Step, cx: &mut Context<Self>) {
        let Some(own) = self.state.outlining() else {
            return;
        };
        let chosen = self.chosen_steps(own);
        self.sketch(cx, |own| {
            own.switch(step, &chosen);
            None
        });
        self.ask_pictures();
    }

    // A highlight only in places

    /// The highlight that the brush takes away in the shown picture.
    pub(crate) fn brushed_highlight(&self, own: &Outlining) -> Option<Step> {
        let (picture, _) = own.used()?;
        let step = own.brushed.filter(|_| *picture == own.picture)?;
        self.chosen_steps(own).contains(&step).then_some(step)
    }

    /// Takes the brush for a highlight, in the picture that the area is outlined in. `None` leads
    /// back to the outline.
    pub fn brush_highlight(
        &mut self,
        step: Option<Step>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let used = self.state.outlining().and_then(Outlining::used);
        let Some(picture) = used.map(|(id, _)| id.clone()) else {
            return;
        };
        if step.is_some() && self.state.outlining().is_some_and(|o| o.picture != picture) {
            self.show_picture(&picture, cx);
        }
        self.sketch(cx, |own| {
            own.brush_highlight(step);
            None
        });
        look::focus_of(&CANVAS.into(), cx).focus(window, cx);
    }

    pub(crate) fn brush_over(&mut self, points: &[[f64; 2]], cx: &mut Context<Self>) {
        let radius = self.view.radius(BRUSH);
        self.sketch(cx, |own| {
            own.brush_over(points, radius);
            None
        });
        self.ask_pictures();
    }

    /// The strokes over this highlight that are not in the drawn picture yet.
    pub(crate) fn strokes_over(&self, own: &Outlining, step: Step) -> Vec<Mark> {
        let Some((picture, outlines)) = own.used().filter(|_| self.is_drawing()) else {
            return Vec::new();
        };
        let mut drawn = self.drawn.iter().map(|(key, _)| key);
        let drawn = drawn.find(|key| key.picture == *picture);
        let coat = drawn.and_then(|key| key.coats.iter().find(|c| c.outlines == *outlines));
        let count = coat.map_or(0, |c| c.leave_out.of(step).len());
        let strokes = own.left_out(picture).map(|l| l.of(step));
        // What takes a highlight away erases.
        let marks = marks_after(strokes.unwrap_or_default(), count).into_iter();
        let marks = marks.map(|mark| Mark {
            adds: !mark.adds,
            ..mark
        });
        marks.collect()
    }

    /// Where a highlight of the area is painted.
    pub fn spread_of(&self, own: &Outlining, step: Step) -> Spread {
        /// Sides of the picture that is looked at. Enough to tell whether anything is left.
        const SIDE: f64 = 500.0;
        let Some((picture, outlines)) = own.used() else {
            return Spread::Everywhere;
        };
        let strokes = own.left_out(picture).map(|l| l.of(step));
        let Some(strokes) = strokes.filter(|s| !s.is_empty()) else {
            return Spread::Everywhere;
        };
        let size = match self.pictures.get(&(picture.clone(), PictureSize::Large)) {
            Some(Shown::Ready(image)) => image.size(0).map(|side| f64::from(side.0)),
            _ => gpui_kit::size(SIDE, SIDE),
        };
        let by = SIDE / size.width.max(size.height);
        let side = |own: f64| ((own * by).round() as u32).max(1);
        Spread::of(outlines, strokes, (side(size.width), side(size.height)))
    }

    /// Shows all highlights until the page is left.
    pub fn show_all_highlights(&mut self, cx: &mut Context<Self>) {
        self.sketch(cx, |own| {
            own.shows_all = true;
            None
        });
    }
}
