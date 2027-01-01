//! What the user does without a paint that they cannot get.

use gpui_kit::{Context, SharedString, Window};
use paint_core::replacements::WayKind;

use crate::{
    Desk, look,
    state::Place,
    work::{Ask, ListFor, PaintId, Replaced},
};

pub(crate) const TAKE_BACK: &str = "take-back";

pub(crate) fn way_id(kind: WayKind) -> SharedString {
    format!("way-{}", kind.name().replace('_', "-")).into()
}

impl Desk {
    /// Marks the paint and shows the ways without it, or takes the mark back.
    pub fn cannot_get(
        &mut self,
        paint: PaintId,
        of: ListFor,
        unavailable: bool,
        cx: &mut Context<Self>,
    ) {
        if self.state.shelf.is_saving {
            return;
        }
        self.state.shelf.is_saving = true;
        self.work.ask(Ask::CannotGet(paint.clone(), unavailable));
        let is_page = self.state.place == Place::Shelf;
        if !is_page && unavailable {
            self.state.replace(paint, of);
        } else if !is_page && self.state.replacing(&paint).is_some() {
            self.state.replacing = None;
        }
        self.follow_ways();
        cx.notify();
    }

    pub fn show_ways(&mut self, paint: PaintId, of: ListFor, cx: &mut Context<Self>) {
        self.state.replace(paint, of);
        self.follow_ways();
        cx.notify();
    }

    /// Asks for the ways that are shown, if they are others than before.
    pub(crate) fn follow_ways(&mut self) {
        self.state.follow_opened_paint();
        let own = self.state.replacing.as_ref();
        let asked = own.map(|r| (r.paint.clone(), r.of.clone()));
        let is_missing = own.is_some_and(|r| r.ways.is_none());
        if self.ways_asked != asked || (is_missing && !self.awaits_ways) {
            self.ways_asked.clone_from(&asked);
            self.awaits_ways = is_missing;
            self.work.ask(Ask::Ways(asked));
        }
    }

    pub fn take_way(&mut self, kind: WayKind, cx: &mut Context<Self>) {
        let Some((number, way, projects)) = self.state.take_way(kind) else {
            return;
        };
        let own = self.state.replacing.as_ref();
        let Some(Ok(ways)) = own.and_then(|r| r.ways.as_ref()) else {
            return;
        };
        let what = Box::new((ways.found.paint.clone(), way.taken()));
        self.work.ask(Ask::Replace(number, what, projects));
        cx.notify();
    }

    /// Takes back what was taken, in all projects.
    pub fn take_way_back(&mut self, cx: &mut Context<Self>) {
        if let Some((number, projects)) = self.state.take_way_back() {
            self.work.ask(Ask::TakeBack(number, projects));
            cx.notify();
        }
    }

    /// What was pressed is gone afterwards, so the focus goes to what leads back.
    pub(crate) fn way_taken(
        &mut self,
        number: u64,
        outcome: crate::work::Outcome<Box<Replaced>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_focused = |id: &SharedString| look::focus_of(id, cx).is_focused(window);
        let ways = [WayKind::Mix, WayKind::SameSeries, WayKind::OtherSeries].map(way_id);
        let had_way = ways.iter().any(is_focused);
        let had_undo = is_focused(&TAKE_BACK.into());
        self.state.replaced(number, outcome);
        let Some(own) = &self.state.replacing else {
            return;
        };
        let next = if had_way && own.taken.is_some() {
            TAKE_BACK.into()
        } else if had_undo && own.taken.is_none() {
            switch_id(&own.paint)
        } else {
            return;
        };
        look::focus_of(&next, cx).focus(window, cx);
        look::follow_focus();
    }
}

/// Of the switch at a paint.
pub(crate) fn switch_id(paint: &PaintId) -> SharedString {
    format!("cannot-get-{}-{}", paint.vendor, paint.code).into()
}
