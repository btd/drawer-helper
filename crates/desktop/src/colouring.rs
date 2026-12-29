//! What the user does to mix any colour, without a project.

use std::sync::Arc;

use gpui_kit::{Context, Window};
use paint_core::message::PictureProblem;

use crate::{
    CANVAS, Desk, look, on_screen,
    outlining::Files,
    state::{ColourProblem, FileProblem, Place, is_unmixable, read_code},
    work::{Ask, ColourPicture, PaintId, Want},
};

pub(crate) const PICTURE: &str = "colour-picture";
pub(crate) const PAINT: &str = "colour-paint";

impl Desk {
    /// Goes on with the colour before, if there was one.
    pub fn mix_colour(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let any = self.state.any.get_or_insert_default();
        any.picks_paint = false;
        any.problem = None;
        self.work.ask(Ask::Recipes(any.want()));
        self.view.reset();
        self.colour_page.set_offset(Default::default());
        self.go(Place::Colour, window, cx);
        look::focus_of(&PICTURE.into(), cx).focus(window, cx);
    }

    fn ask_recipes(&mut self, want: Want, cx: &mut Context<Self>) {
        let number = self.state.next_number();
        if let Some(any) = &mut self.state.any {
            any.ask(number, want.clone());
            self.work.ask(Ask::Recipes(Some((number, want))));
            self.colour_page.set_offset(Default::default());
            cx.notify();
        }
    }

    fn clear_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.colour_code
            .update(cx, |input, cx| input.set_value("", window, cx));
    }

    pub(crate) fn colour_opened(
        &mut self,
        opened: Result<ColourPicture, PictureProblem>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = self.opening.take().unwrap_or_default();
        let opened = match opened {
            Ok(opened) => opened,
            Err(problem) => {
                return self.file_problem(Files::Colour, Some(FileProblem::Picture(problem)));
            }
        };
        let Some(any) = &mut self.state.any else {
            return;
        };
        any.picture = Some((name, opened.picture));
        let new = Some(Arc::new(on_screen(&opened.view)));
        if let Some(old) = std::mem::replace(&mut self.colour_picture, new) {
            cx.drop_image(old, Some(window));
        }
        if self.state.place == Place::Colour {
            self.view.reset();
            look::focus_of(&CANVAS.into(), cx).focus(window, cx);
        }
    }

    /// The colour at this place of the picture, as fractions of its sides.
    pub fn want_point(&mut self, at: [f64; 2], window: &mut Window, cx: &mut Context<Self>) {
        let any = self.state.any.as_ref();
        if let Some((_, picture)) = any.and_then(|a| a.picture.as_ref()) {
            let want = Want::Point(picture.clone(), at);
            self.clear_code(window, cx);
            self.ask_recipes(want, cx);
        }
    }

    pub(crate) fn colour_code_changed(&mut self, cx: &mut Context<Self>) {
        if let Some(any) = &mut self.state.any {
            any.problem = None;
        }
        cx.notify();
    }

    pub fn want_code(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        match read_code(&self.colour_code.read(cx).value()) {
            Some(colour) => self.ask_recipes(Want::Colour(colour.lab()), cx),
            None => {
                if let Some(any) = &mut self.state.any {
                    any.problem = Some(ColourProblem::InvalidCode);
                    cx.notify();
                }
            }
        }
    }

    /// Opens the choice of a paint, or closes it.
    pub fn pick_colour_paint(
        &mut self,
        is_open: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(any) = &mut self.state.any {
            any.picks_paint = is_open;
            any.problem = None;
            if is_open {
                self.ask_paint(window, cx);
            } else {
                look::focus_of(&PAINT.into(), cx).focus(window, cx);
            }
            self.colour_page.set_offset(Default::default());
            cx.notify();
        }
    }

    pub(crate) fn want_paint(
        &mut self,
        paint: &PaintId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(known) = self.state.paint(paint) else {
            return;
        };
        if known.mixable && known.lab().is_none() {
            let problem = ColourProblem::NoColour(known.label());
            if let Some(any) = &mut self.state.any {
                any.problem = Some(problem);
            }
            return cx.notify();
        }
        self.clear_code(window, cx);
        self.ask_recipes(Want::Paint(paint.clone()), cx);
        look::focus_of(&PAINT.into(), cx).focus(window, cx);
    }

    /// Starts to mix, with this recipe or the best one.
    pub fn mix_any(&mut self, recipe: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(any) = &mut self.state.any else {
            return;
        };
        if any.result().is_none_or(is_unmixable) {
            return;
        }
        any.mix(recipe);
        let is_choosing = any.mixing.as_ref().is_some_and(|m| m.is_choosing);
        self.show_mix(is_choosing, window, cx);
    }

    /// Escape: closes the choice of a paint, or leads back.
    pub(crate) fn leave_colour(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.any.as_ref().is_some_and(|a| a.picks_paint) {
            self.pick_colour_paint(false, window, cx);
        } else {
            self.go(Place::Shelf, window, cx);
        }
    }
}
