//! What a colour can be mixed from, and the paints to buy that come closer.

use gpui_kit::{AnyElement, Context, Div, SharedString, div, prelude::*, px};
use paint_core::{
    advice::Recipe,
    colour::{Lab, delta_e, difference},
    compromise::{BestIn, is_bright},
};

use super::{column, group, row, shelf::capitalised};
use crate::{
    Desk,
    look::{
        colours::{self, card, colour, pair, tile},
        elements::{mark, name, normal},
        foundation::*,
        paints::Sample,
    },
    state::{OwnWay, SAME_COLOUR},
};

/// Cards below their title.
pub(super) struct Titled {
    pub title: String,
    pub cards: Vec<AnyElement>,
}

/// Groups of cards below each other. All cards are as high as the highest one of all groups.
pub(super) fn in_groups(groups: Vec<Titled>) -> Option<Div> {
    let mut groups = groups.into_iter().filter(|g| !g.cards.is_empty());
    let first = groups.next()?;
    let space = px(Style::Normal.size()[1]) + AROUND;
    let mut cells: Vec<Div> = first.cards.into_iter().map(|c| div().child(c)).collect();
    let mut shift = px(0.0);
    // One grid gives all rows one height. The title of a later group stands in the space that is
    // left when its cards are moved down.
    for Titled { title, cards } in groups {
        shift += space;
        let mut title = Some(title);
        cells.extend(cards.into_iter().map(|card| {
            let title = title.take().map(normal);
            let title = title.map(|t| div().absolute().left_0().right_0().top(-space).child(t));
            div().relative().top(shift).children(title).child(card)
        }));
    }
    let rows = u16::try_from(cells.len()).unwrap_or(u16::MAX);
    let cells = cells.into_iter().map(|cell| cell.flex());
    let cells = div()
        .grid()
        .grid_cols(1)
        .grid_rows(rows)
        .gap(AROUND)
        .pb(shift)
        .children(cells);
    let all = column().gap(AROUND);
    Some(all.child(normal(first.title)).child(cells))
}

impl Desk {
    fn best_in(&self, best_in: &[BestIn], wanted: Lab) -> Option<String> {
        let name = |best: &BestIn| {
            self.words.get(match best {
                BestIn::Overall => "best-overall",
                BestIn::Darkness if is_bright(wanted) => "best-brightness",
                BestIn::Darkness => "best-darkness",
                BestIn::Vividness => "best-vividness",
            })
        };
        let names: Vec<_> = best_in.iter().map(name).collect();
        (!names.is_empty()).then(|| names.join(" · "))
    }

    fn paints_in_words(&self, recipe: &Recipe) -> String {
        let paints = recipe.ingredients.iter().map(|i| {
            let drops = self.words.count("drops", i.drops.into());
            format!("{} {drops} {}", i.drops, i.paint.label())
        });
        self.words.list(&paints.collect::<Vec<_>>())
    }

    /// A recipe with its colour beside the wanted one, which can be pressed. The key is of the
    /// name of the button. `is_far` if no recipe comes near the wanted colour.
    pub(super) fn recipe_card(
        &self,
        index: usize,
        ready: &OwnWay<'_>,
        wanted: Option<Lab>,
        (key, is_used): (&str, bool),
        is_far: bool,
        cx: &mut Context<Self>,
    ) -> impl StatefulInteractiveElement + IntoElement + use<> {
        let words = &self.words;
        let paints = self.paints_in_words(ready.recipe);
        let label = words.with(key, [("paints", paints.into())]);
        let best = wanted.and_then(|wanted| self.best_in(&ready.best_in, wanted));
        let measured = ready
            .recipe
            .is_measured()
            .then(|| words.get("measured-mix"));
        let label = [best.clone(), measured.clone(), Some(label)];
        let label = label.into_iter().flatten();
        let label = label.collect::<Vec<_>>().join(". ");
        let used = is_used.then(|| mark(words.get("in-use")));
        let has_top = best.is_some() || is_used || measured.is_some();
        let measured = measured.map(mark);
        let best = best.map(|best| name(best).flex_1());
        let top = has_top.then(|| {
            let top = row().flex_wrap().gap(GROUP).children(best);
            top.children(measured).children(used)
        });
        let content = self.shown_way(ready.recipe, wanted, is_far, top);
        card(format!("recipe-{index}"), label, is_used, content, cx).flex_1()
    }

    /// A paint to buy, pure or in a mix. Without a step that can wait for it, it is not pressed.
    pub(super) fn closer_card(
        &self,
        recipe: &Recipe,
        wanted: Option<Lab>,
        waits: Option<(usize, bool)>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some((index, is_taken)) = waits else {
            let shown = tile(self.shown_way(recipe, wanted, true, None));
            return shown.flex_1().into_any_element();
        };
        let words = &self.words;
        let paints = self.paints_in_words(recipe);
        let key = if is_taken {
            "closer-taken"
        } else {
            "closer-take"
        };
        let label = words.with(key, [("paints", paints.into())]);
        let top = is_taken.then(|| row().child(mark(words.get("on-list"))));
        let content = self.shown_way(recipe, wanted, true, top);
        let id: SharedString = format!("closer-{index}").into();
        card(id, label, is_taken, content, cx)
            .flex_1()
            .on_click(cx.listener(move |desk, _, _, cx| desk.wait_for_closer(index, cx)))
            .into_any_element()
    }

    fn shown_way(
        &self,
        recipe: &Recipe,
        wanted: Option<Lab>,
        is_far: bool,
        top: Option<Div>,
    ) -> Div {
        let shown = self.compared(recipe, wanted, Surface::Control);
        let differs = wanted.filter(|_| is_far).map(|wanted| {
            let differs = difference(wanted, recipe.predicted);
            normal(capitalised(&self.words.difference(&differs)))
        });
        let about = group()
            .flex_1()
            .children(top)
            .child(self.drops(recipe))
            .children(differs);
        let content = div().flex().items_start().gap(AROUND);
        content.child(shown).child(about)
    }

    /// The colour of a mix or of a paint alone, and touching it the wanted one if there is one.
    pub(super) fn compared(&self, recipe: &Recipe, wanted: Option<Lab>, on: Surface) -> Div {
        let words = &self.words;
        let mix = Sample {
            colour: Some(recipe.predicted),
            look: recipe.look(),
        };
        let differs = |w: &Lab| delta_e(recipe.predicted, *w) >= SAME_COLOUR;
        let Some(wanted) = wanted.filter(differs) else {
            return colour(words, mix, COLOUR_LARGE, on);
        };
        let halves = [
            (words.get("predicted"), mix),
            (words.get("wanted"), wanted.into()),
        ];
        let both = pair(words, halves, COLOUR_LARGE, on);
        div().flex_none().w(COLOUR_LARGE).child(both)
    }

    /// What is painted with, and whether its colour was measured.
    pub(super) fn mixed(&self, recipe: &Recipe) -> Div {
        group()
            .children(self.measured_mark(recipe))
            .child(self.drops(recipe))
    }

    pub(super) fn measured_mark(&self, recipe: &Recipe) -> Option<Div> {
        let is_measured = recipe.is_measured();
        is_measured.then(|| row().child(mark(self.words.get("measured-mix"))))
    }

    /// The drops of a mix, or a paint alone that is to be bought.
    fn drops(&self, recipe: &Recipe) -> Div {
        let lines = recipe.ingredients.iter();
        let lines = lines.map(|i| {
            let is_pure = recipe.ingredients.len() == 1 && !i.paint.owned;
            colours::paint(&self.words, &i.paint, (!is_pure).then_some(i.drops))
        });
        column().gap(AROUND).children(lines)
    }

    /// Instead of a paint to buy, for a colour that is not reached.
    pub(super) fn nothing_closer(&self, closer: &[Recipe]) -> Option<impl IntoElement + use<>> {
        (closer.is_empty()).then(|| normal(self.words.get("nothing-closer")))
    }
}
