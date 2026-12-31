//! The thread that works out which highlights suit an area, and draws a small picture of each.

use std::sync::{Arc, mpsc::Receiver};

use image::RgbImage;
use paint_core::{
    highlights::{Choices, Found, Suggestion, share_in},
    model::Shape,
    painting::{DETAILS_FROM, details},
    photo::Picture,
    plan::{Step, Surface, Tones},
    project::ProjectPicture,
    projects::Stored,
    reference::{Outline, read_areas},
    relief::Relief,
};

use super::{Answers, Told};

/// Where the colours of an area come from.
#[derive(Clone, Debug, PartialEq)]
pub enum Known {
    /// It is painted with a paint whose colour is not known.
    Nothing,
    Given(Tones),
    /// Read from what is outlined. Those that are planned already count more.
    Outlined(Option<Tones>),
}

/// Everything that decides which highlights suit an area, and how they look.
#[derive(Clone, Debug, PartialEq)]
pub struct AreaLook {
    pub picture: ProjectPicture,
    pub outlines: Vec<Outline>,
    /// Those of the other areas in the same picture.
    pub others: Vec<Vec<Outline>>,
    pub known: Known,
    /// What the agent says about the surface, and about the share of the miniature.
    pub said: Option<Surface>,
    pub share: Option<f64>,
    /// The paint cannot be mixed.
    pub is_special: bool,
}

#[derive(Debug)]
pub struct HighlightAsk {
    /// Tells answers apart.
    pub number: u64,
    pub stored: Arc<Stored>,
    pub area: AreaLook,
}

/// The picture that was looked at last, because it is often needed again.
struct Seen {
    id: String,
    picture: Option<Picture>,
    small: Option<RgbImage>,
    shape: Option<(Shape, f64)>,
    relief: Option<Relief>,
}

impl Seen {
    fn of(stored: &Stored, picture: &ProjectPicture) -> Self {
        // Why it cannot be read is told where it is outlined.
        let opened = stored.open_picture(picture).ok();
        let zoom = picture.model.as_ref().and_then(|m| m.zoom).unwrap_or(1.0);
        let shape = stored.open_shape(picture).ok().flatten();
        Self {
            id: picture.id.clone(),
            small: opened.as_ref().map(|p| p.reduced(DETAILS_FROM)),
            picture: opened,
            relief: shape.as_ref().map(|shape| Relief::of_shape(shape, zoom)),
            shape: shape.map(|shape| (shape, zoom)),
        }
    }

    fn tones(&self, area: &AreaLook) -> Option<Tones> {
        match &area.known {
            Known::Nothing => None,
            Known::Given(tones) => Some(*tones),
            Known::Outlined(planned) => {
                let read = self.read(&area.outlines);
                let Some(planned) = planned else { return read };
                Some(Tones {
                    shadow: planned.shadow.or(read.and_then(|r| r.shadow)),
                    highlight: planned.highlight.or(read.and_then(|r| r.highlight)),
                    ..*planned
                })
            }
        }
    }

    fn read(&self, outlines: &[Outline]) -> Option<Tones> {
        let reading = read_areas(self.picture.as_ref()?, &[("", outlines)]).pop()?;
        let reading = reading.ok()?;
        Some(Tones {
            shadow: reading.shadow.map(|t| t.colour),
            highlight: reading.highlight.map(|t| t.colour),
            ..Tones::plain(reading.base.colour)
        })
    }

    fn suggestion(&self, area: &AreaLook) -> Suggestion {
        let shape = self.shape.as_ref();
        let found = shape.and_then(|(shape, zoom)| Found::of(shape, *zoom, &area.outlines));
        let measured = || {
            let small = self.small.as_ref().filter(|_| found.is_none())?;
            share_in(small.dimensions(), &area.outlines, &area.others)
        };
        let share = area.share.or_else(measured);
        Suggestion::of(area.is_special, share, area.said, found)
    }

    fn draw(&self, area: &AreaLook, tones: Tones) -> Option<(Choices, Pictures)> {
        let choices = Choices::of(tones);
        let relief = self.relief.as_ref();
        let small = self.small.as_ref()?;
        let details = details(small, &area.outlines, &choices.tones, relief)?;
        Some((choices, details.pictures))
    }
}

/// One for each of `Step::HIGHLIGHTS`.
pub type Pictures = [RgbImage; Step::HIGHLIGHTS.len()];

/// Only the newest area is looked at. What suits it is told before its pictures are drawn.
pub(super) fn run(asks: &Receiver<HighlightAsk>, answers: &Answers) {
    let mut last: Option<Seen> = None;
    let mut next = asks.recv().ok();
    while let Some(first) = next {
        let HighlightAsk {
            number,
            stored,
            area,
        } = asks.try_iter().last().unwrap_or(first);
        let is_known = last.as_ref().is_some_and(|seen| seen.id == area.picture.id);
        if !is_known {
            last = None;
        }
        let seen = last.get_or_insert_with(|| Seen::of(&stored, &area.picture));
        let tones = seen.tones(&area);
        answers.send(Told::Suggested(number, seen.suggestion(&area), tones));
        next = asks.try_recv().ok();
        if next.is_none() {
            let drawn = tones.and_then(|tones| seen.draw(&area, tones));
            answers.send(Told::HighlightsDrawn(number, drawn.map(Box::new)));
            next = asks.recv().ok();
        }
    }
}
