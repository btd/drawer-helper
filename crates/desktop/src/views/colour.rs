//! Any colour: three ways to give it, and the recipes for it.

use gpui_kit::{AnyElement, Context, Div, Window, div, prelude::*, px};
use paint_core::{
    advice::{TargetResult, Wanted},
    colour::difference,
    solver::Verdict,
};

use super::{beside, column, row, told, warning};
use crate::{
    CANVAS, Desk,
    choosing::MIX_OWN,
    colouring::{PAINT, PICTURE},
    drawing::Drawing,
    icons::IconName,
    look,
    outlining::Files,
    state::{AnyColour, ColourProblem, is_unmixable, read_code, recipes_of},
    words::Told,
};

/// Longer lines and fields would be harder to follow.
const WIDEST: f32 = 880.0;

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
        let page = look::scroller("colour", &self.colour_page, content);
        match self.colour_canvas(any, window, cx) {
            Some(canvas) => {
                let picture = column().gap_3().p_4().child(canvas.flex_1());
                beside(picture, page, window).into_any_element()
            }
            None => page.flex_1().into_any_element(),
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
            on_stroke: None,
            on_key: None,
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
        Some(warning(told(text)))
    }

    fn colour_paint(&self, any: &AnyColour, window: &Window, cx: &mut Context<Self>) -> Div {
        let cancel = look::button("cancel", self.words.get("cancel"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.pick_colour_paint(false, window, cx)));
        column()
            .gap_5()
            .p_4()
            .max_w(px(WIDEST))
            .child(look::title(self.words.get("colour-from-paint")))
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
        let picture = look::icon_button(PICTURE, IconName::Pipette, words.get(key), cx).on_click(
            cx.listener(|desk, _, window, cx| desk.choose_files(Files::Colour, window, cx)),
        );
        let paint = look::icon_button(PAINT, IconName::Palette, words.get("colour-from-paint"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.pick_colour_paint(true, window, cx)));
        let how = has_picture.then(|| look::text(words.get("colour-point-how")));
        let label = words.get("colour-code");
        let typed = read_code(&self.colour_code.read(cx).value());
        let typed = typed.map(|c| look::sample(words, Some(c.lab()), look::CONTROL));
        let field = look::field("colour-code", label.clone(), &self.colour_code, window, cx);
        let show = look::icon_button(
            "show-recipes",
            IconName::Droplets,
            words.get("show-mixes"),
            cx,
        )
        .on_click(cx.listener(|desk, _, window, cx| desk.want_code(window, cx)));
        let is_invalid = matches!(any.problem, Some(ColourProblem::InvalidCode));
        let field = row()
            .flex_wrap()
            .gap_3()
            .child(field.w(px(180.0)))
            .children(typed)
            .child(show);
        let code = column()
            .gap_1()
            .child(look::text(label))
            .child(field)
            .children(is_invalid.then(|| look::text(words.get("colour-invalid"))));
        let ways = row().flex_wrap().gap_2().child(picture).child(paint);
        column()
            .gap_5()
            .p_4()
            .children(self.no_paints(cx))
            .child(look::title(words.get("which-colour")))
            .children(how)
            .child(ways)
            .children(self.colour_told(any))
            .child(code)
            .children(self.any_recipes(any, cx))
    }

    /// The wanted colour and what it is mixed from.
    fn any_recipes(&self, any: &AnyColour, cx: &mut Context<Self>) -> Option<Div> {
        let words = &self.words;
        let part = column()
            .gap_5()
            .pt_4()
            .border_t_1()
            .border_color(look::grey(look::LINE));
        if any.is_waiting() {
            return Some(part.child(look::text(words.get("working-out"))));
        }
        if let Some(error) = any.error() {
            return Some(part.child(warning(told(words.data_error(error)))));
        }
        let result = any.result()?;
        let sample = look::sample(words, result.target.lab(), look::SAMPLE_BIG);
        let about = column()
            .flex_1()
            .gap_1()
            .child(look::text(words.get("wanted")))
            .children(self.wanted_paint(result))
            .children(self.how_close(result));
        let wanted = div().flex().gap_4().child(sample).child(about);
        let part = part.child(wanted);
        if is_unmixable(result) {
            return Some(part.child(look::text(words.get("not-mixable"))));
        }
        let cards = recipes_of(result).into_iter().enumerate();
        let cards = cards.map(|(index, (recipe, _))| {
            self.recipe_card(index, recipe, ("recipe-mix", false), cx)
                .on_click(cx.listener(move |desk, _, window, cx| {
                    desk.mix_any(Some(index), window, cx);
                }))
        });
        let cards: Vec<_> = cards.collect();
        let none = cards.is_empty().then(|| look::text(words.get("no-recipe")));
        let ready = (!cards.is_empty()).then(|| {
            let cards = div().flex().flex_wrap().gap_3().children(cards);
            let title = look::text(words.get("recipes-ready"));
            column().gap_2().child(title).child(cards)
        });
        let mix = look::icon_button(MIX_OWN, IconName::Droplets, words.get("mix-any"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.mix_any(None, window, cx)));
        Some(
            part.children(none)
                .children(ready)
                .child(row().child(mix))
                .children(self.helpful_paint(result)),
        )
    }

    fn wanted_paint(&self, result: &TargetResult) -> Option<Div> {
        match &result.target.wanted {
            Wanted::Paint(paint) => Some(look::paint_line(&self.words, paint, None)),
            Wanted::Colour(_) => None,
        }
    }

    /// What differs, if the best recipe stays visibly away from the wanted colour.
    fn how_close(&self, result: &TargetResult) -> Option<impl IntoElement + use<>> {
        let recipe = result.recommended.as_ref()?;
        let wanted = result.target.lab()?;
        (result.verdict == Some(Verdict::OutOfReach)).then(|| {
            let difference = self.words.difference(&difference(wanted, recipe.predicted));
            let args = [("difference", difference.into())];
            look::text(self.words.with("out-of-reach", args))
        })
    }
}
