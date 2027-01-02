//! Any colour: three ways to give it, and the recipes for it.

use gpui_kit::{AnyElement, Context, Div, Window, div, prelude::*};
use paint_core::advice::{TargetResult, Wanted};

use super::{
    beside, buttons, column, group, one_panel, row, warning,
    ways::{Titled, in_groups},
};
use crate::{
    CANVAS, Desk,
    choosing::MIX_OWN,
    colouring::{PAINT, PICTURE},
    drawing::{Drawing, Tools},
    icons::IconName,
    look::{
        colours::{self, colour},
        elements::{button, field, heading, line, normal, note, scrolled_panel},
        foundation::*,
        paints::Sample,
    },
    outlining::Files,
    state::{AnyColour, ColourProblem, is_unmixable, read_code, recipes_of},
    words::Told,
};

impl Desk {
    pub(crate) fn colour_page(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(any) = &self.state.any else {
            return div().into_any_element();
        };
        let content = if any.picks_paint {
            self.colour_paint(any, window, cx)
        } else {
            self.any_colour(any, window, cx)
        };
        match self.colour_canvas(any, window, cx) {
            Some(canvas) => {
                let panel = scrolled_panel("colour", &self.colour_page, content);
                beside(canvas, panel, window).into_any_element()
            }
            None => one_panel("colour", &self.colour_page, content).into_any_element(),
        }
    }

    fn colour_canvas(
        &self,
        any: &AnyColour,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let (name, _) = any.picture.as_ref().filter(|_| !any.picks_paint)?;
        let args = [("picture", name.as_str().into())];
        let drawing = Drawing {
            id: CANVAS,
            label: self.words.with("canvas-point", args),
            image: self.colour_picture.clone()?,
            overlay: Box::new(|_, _| ()),
            on_press: |desk, (at, _), window, cx| desk.want_point(at, window, cx),
            brush: None,
            on_key: None,
            tools: Tools::default(),
        };
        Some(self.drawing(drawing, window, cx))
    }

    fn colour_told(&self, any: &AnyColour) -> Option<Div> {
        let words = &self.words;
        let text: Told = match any.problem.as_ref()? {
            ColourProblem::File(problem) => self.file_told(problem),
            ColourProblem::InvalidCode => return None,
            ColourProblem::NoColour(paint) => {
                let args = [("paint", paint.as_str().into())];
                words.with("no-paint-colour", args).into()
            }
        };
        Some(warning(text, vec![]))
    }

    fn colour_paint(&self, any: &AnyColour, window: &Window, cx: &mut Context<Self>) -> Div {
        let cancel = button("cancel", IconName::X, self.words.get("cancel"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.pick_colour_paint(false, window, cx)));
        column()
            .gap(AROUND)
            .child(heading(self.words.get("colour-from-paint")))
            .children(self.colour_told(any))
            .child(row().child(cancel))
            .child(self.paint_chooser(window, cx))
    }

    fn any_colour(&self, any: &AnyColour, window: &Window, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let has_picture = any.picture.is_some();
        let key = if has_picture {
            "another-picture"
        } else {
            "colour-from-picture"
        };
        let picture = button(PICTURE, IconName::Pipette, words.get(key), cx).on_click(
            cx.listener(|desk, _, window, cx| desk.choose_files(Files::Colour, window, cx)),
        );
        let paint = button(PAINT, IconName::Palette, words.get("colour-from-paint"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.pick_colour_paint(true, window, cx)));
        let how = has_picture.then(|| normal(words.get("colour-point-how")));
        let label = words.get("colour-code");
        let typed = read_code(&self.colour_code.read(cx).value());
        let typed = typed.map(|c| colour(words, Some(c.lab()), COLOUR_SMALL, Surface::Panel));
        let field = field(
            "colour-code",
            label.clone(),
            IconName::Hash,
            &self.colour_code,
            window,
            cx,
        );
        let show = button(
            "show-recipes",
            IconName::Droplets,
            words.get("show-mixes"),
            cx,
        )
        .on_click(cx.listener(|desk, _, window, cx| desk.want_code(window, cx)));
        let is_invalid = matches!(any.problem, Some(ColourProblem::InvalidCode));
        let field = buttons().child(field.w(NAME)).children(typed).child(show);
        let code = column()
            .gap(TIGHT)
            .child(note(label))
            .child(field)
            .children(is_invalid.then(|| normal(words.get("colour-invalid"))));
        let ways = buttons().child(picture).child(paint);
        column()
            .gap(AROUND)
            .children(self.no_paints(cx))
            .child(heading(words.get("which-colour")))
            .children(how)
            .child(ways)
            .children(self.colour_told(any))
            .child(code)
            .children(self.any_recipes(any, cx))
    }

    /// The wanted colour and what it is mixed from.
    fn any_recipes(&self, any: &AnyColour, cx: &mut Context<Self>) -> Option<Div> {
        let words = &self.words;
        let part = column().gap(AROUND).child(line());
        if any.is_waiting() {
            return Some(part.child(normal(words.get("working-out"))));
        }
        if let Some(error) = any.error() {
            return Some(part.child(warning(words.data_error(error), vec![])));
        }
        let result = any.result()?;
        let sample = colour(words, result.target.lab(), COLOUR_LARGE, Surface::Panel);
        let about = column()
            .flex_1()
            .gap(TIGHT)
            .child(normal(words.get("wanted")))
            .children(self.wanted_paint(result))
            .children(result.is_far().then(|| normal(words.get("nothing-close"))));
        let wanted = div().flex().gap(AROUND).child(sample).child(about);
        let part = part.child(wanted);
        if is_unmixable(result) {
            return Some(part.child(normal(words.get("not-mixable"))));
        }
        let wanted = result.target.lab();
        let is_far = result.is_far();
        let cards = recipes_of(result).into_iter().enumerate();
        let cards = cards.map(|(index, ready)| {
            self.recipe_card(index, &ready, wanted, ("recipe-mix", false), is_far, cx)
                .on_click(cx.listener(move |desk, _, window, cx| {
                    desk.mix_any(Some(index), window, cx);
                }))
                .into_any_element()
        });
        let own = Titled {
            title: words.get("from-yours"),
            cards: cards.collect(),
        };
        let none = own.cards.is_empty() && !is_far;
        let none = none.then(|| normal(words.get("no-recipe")));
        let closer = result.closer.iter();
        let closer = closer.map(|recipe| self.closer_card(recipe, wanted, None, cx));
        let to_buy = Titled {
            title: words.get("buy"),
            cards: closer.collect(),
        };
        let ways = in_groups(vec![own, to_buy]);
        let nothing_closer = is_far
            .then(|| self.nothing_closer(&result.closer))
            .flatten();
        let suggested = result.suggested.iter().filter(|_| result.closer.is_empty());
        let suggested = suggested.map(|s| {
            let sample = colour(words, Sample::of(&s.paint), COLOUR_LARGE, Surface::Panel);
            let line = colours::paint(words, &s.paint, None).flex_1();
            let both = div().flex().gap(AROUND).child(sample).child(line);
            group().child(normal(words.get("to-buy"))).child(both)
        });
        let suggested: Vec<_> = suggested.collect();
        let mix = button(MIX_OWN, IconName::Droplets, words.get("mix-any"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.mix_any(None, window, cx)));
        Some(
            part.children(none)
                .children(ways)
                .children(nothing_closer)
                .children(suggested)
                .child(row().child(mix)),
        )
    }

    fn wanted_paint(&self, result: &TargetResult) -> Option<Div> {
        match &result.target.wanted {
            Wanted::Paint(paint) => Some(colours::paint(&self.words, paint, None)),
            Wanted::Colour(_) => None,
        }
    }
}
