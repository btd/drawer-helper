//! The choice of a paint by its code or name.

use gpui_kit::{Context, Div, Window, prelude::*};
use paint_core::catalogue::ResolvedPaint;

use super::{column, group, named, row};
use crate::{
    Desk,
    icons::IconName,
    look::{
        colours::{self, card, colour},
        elements::{field, main_button, normal, note},
        foundation::*,
    },
    state::{Named, Place, colour_of},
    work::PaintId,
};

/// More would not be looked through. More digits find the paint sooner.
const MOST: usize = 6;

impl Desk {
    /// The field that names a paint, and below it the paint that is meant.
    pub(super) fn paint_field(
        &self,
        is_asked: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let words = &self.words;
        let label = words.get("which-paint-field");
        let field = field(
            "naming",
            label.clone(),
            IconName::Palette,
            &self.naming,
            window,
            cx,
        );
        let field = named(label, field);
        let meant = match self.named(cx) {
            Named::Nothing => None,
            Named::Unknown => {
                let typed = self.naming.read(cx).value().trim().to_owned();
                let args = [("wanted", typed.into())];
                Some(column().child(normal(words.with("no-paint", args))))
            }
            Named::One(paint) => {
                let ok = is_asked.then(|| {
                    let ok = main_button("take", IconName::Check, words.get("ok"), cx)
                        .on_click(cx.listener(|desk, _, window, cx| desk.take_named(window, cx)));
                    row().child(ok)
                });
                let line = colours::paint(words, paint, None);
                Some(group().child(line).children(ok))
            }
            Named::Several(paints) => {
                let shown = paints.iter().take(MOST);
                let shown = shown.map(|p| self.candidate(p, false, cx));
                let shown: Vec<_> = shown.collect();
                let more = (paints.len() > MOST).then(|| {
                    let args = [("shown", MOST.into()), ("total", paints.len().into())];
                    note(words.with("count-shown", args))
                });
                let title = normal(words.get("which-of"));
                let list = column().gap(AROUND).child(title).children(shown);
                Some(list.children(more))
            }
        };
        let left_out = self.left_out_of_naming(cx);
        let left_out = self.left_out("naming-kinds", left_out, cx);
        group().child(field).children(meant).children(left_out)
    }

    /// The field, and all paints of the user with their colours until something is typed.
    pub(super) fn paint_chooser(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let is_typed = !matches!(self.named(cx), Named::Nothing);
        let field = self.paint_field(true, window, cx);
        let own = match &self.state.shelf.paints {
            Some(Ok(paints)) if !is_typed => paints.as_slice(),
            _ => &[],
        };
        let mut own: Vec<_> = own
            .iter()
            .filter(|p| p.owned && p.in_use && self.fits(p))
            .collect();
        own.sort_by(|a, b| (&a.code, &a.vendor).cmp(&(&b.code, &b.vendor)));
        let own = own.into_iter().map(|p| self.candidate(p, true, cx));
        let own: Vec<_> = own.collect();
        column()
            .gap(AROUND)
            .child(field)
            .child(column().gap(AROUND).children(own))
    }

    /// Whether the paint can be used for what is chosen now.
    fn fits(&self, paint: &ResolvedPaint) -> bool {
        match self.state.place {
            Place::Step if self.state.is_step_of_effect() => paint.colour().is_some(),
            Place::Step | Place::Colour => colour_of(paint).is_ok(),
            Place::Mixing | Place::Outline | Place::Effect | Place::Refine
                if self.state.mixing().is_some() =>
            {
                let Some(Ok(paints)) = &self.state.shelf.paints else {
                    return false;
                };
                let mixing = self.state.mixing();
                mixing.is_none_or(|m| m.takes(paint, paints))
            }
            _ => true,
        }
    }

    fn candidate(
        &self,
        paint: &ResolvedPaint,
        has_colour: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let id = PaintId::of(paint);
        let origin = self.words.origin(paint);
        let label = format!("{} {}. {origin}", paint.name, paint.code);
        let key = format!("take-{}-{}", paint.vendor, paint.code);
        let shown =
            has_colour.then(|| colour(&self.words, paint.lab(), COLOUR_MEDIUM, Surface::Control));
        let content = row()
            .gap(INSIDE)
            .children(shown)
            .child(colours::paint(&self.words, paint, None).flex_1());
        card(key, label, false, content, cx)
            .on_click(cx.listener(move |desk, _, window, cx| desk.take(id.clone(), window, cx)))
    }
}
