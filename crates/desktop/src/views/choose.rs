//! The choice of a paint by its code or name.

use gpui_kit::{Context, Div, Window, prelude::*};
use paint_core::catalogue::ResolvedPaint;

use super::{column, row};
use crate::{
    Desk,
    icons::IconName,
    look,
    state::{Named, Place, Unfit, colour_of},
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
        let field = look::field("naming", label.clone(), &self.naming, window, cx);
        let field = column().gap_1().child(look::text(label)).child(field);
        let meant = match self.named(cx) {
            Named::Nothing => None,
            Named::Unknown => {
                let typed = self.naming.read(cx).value().trim().to_owned();
                let args = [("wanted", typed.into())];
                Some(column().child(look::text(words.with("no-paint", args))))
            }
            Named::One(paint) => {
                let ok = is_asked.then(|| {
                    let ok = look::main_button("take", IconName::Check, words.get("ok"), cx)
                        .on_click(cx.listener(|desk, _, window, cx| desk.take_named(window, cx)));
                    row().child(ok)
                });
                let line = look::paint_line(words, paint, None);
                Some(column().gap_3().child(line).children(ok))
            }
            Named::Several(paints) => {
                let shown = paints.iter().take(MOST);
                let shown = shown.map(|p| self.candidate(p, false, cx));
                let shown: Vec<_> = shown.collect();
                let more = (paints.len() > MOST).then(|| {
                    let args = [("shown", MOST.into()), ("total", paints.len().into())];
                    look::dim(words.with("count-shown", args))
                });
                let title = look::text(words.get("which-of"));
                let list = column().gap_2().child(title).children(shown);
                Some(list.children(more))
            }
        };
        column().gap_3().child(field).children(meant)
    }

    /// The field, and all paints of the user with their colours until something is typed.
    pub(super) fn paint_chooser(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let is_typed = !matches!(self.named(cx), Named::Nothing);
        let field = self.paint_field(true, window, cx);
        let own = match &self.state.shelf.paints {
            Some(Ok(paints)) if !is_typed => paints.as_slice(),
            _ => &[],
        };
        let mut own: Vec<_> = own.iter().filter(|p| p.owned && self.fits(p)).collect();
        own.sort_by(|a, b| (&a.code, &a.vendor).cmp(&(&b.code, &b.vendor)));
        let own = own.into_iter().map(|p| self.candidate(p, true, cx));
        let own: Vec<_> = own.collect();
        column()
            .gap_4()
            .child(field)
            .child(column().gap_2().children(own))
    }

    /// Whether the paint can be used for what is chosen now.
    fn fits(&self, paint: &ResolvedPaint) -> bool {
        match self.state.place {
            Place::Step | Place::Colour => colour_of(paint).is_ok(),
            Place::Mixing | Place::Outline if self.state.mixing().is_some() => {
                let is_new = self.state.mixing().is_none_or(|m| !m.has(paint));
                is_new && Unfit::of(paint).is_none()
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
        let sample = has_colour.then(|| look::sample(&self.words, paint.lab(), look::SAMPLE_SMALL));
        look::control(key, label, cx)
            .flex()
            .child(
                look::framed()
                    .p_2()
                    .gap_3()
                    .children(sample)
                    .child(look::paint_line(&self.words, paint, None)),
            )
            .on_click(cx.listener(move |desk, _, window, cx| desk.take(id.clone(), window, cx)))
    }
}
