//! "Can't get it" at a paint, and the ways without it.

use gpui_kit::{AnyElement, Context, Div, div, prelude::*};
use paint_core::{
    catalogue::ResolvedPaint,
    colour::difference,
    replacements::{Instead, Way, WayKind, other_series},
};

use super::{buttons, column, done, group, shelf::capitalised, told, warning};
use crate::{
    Desk,
    icons::IconName,
    look::{
        colours::{self, card, pair, tile},
        elements::{button, heading, normal, note, quiet_button, small, toggle},
        foundation::*,
        paints::Sample,
    },
    replacing::{TAKE_BACK, switch_id, way_id},
    state::Replacing,
    work::{ListFor, PaintId, Ways},
};

impl Desk {
    /// The switch at a paint that is not owned, and below it the ways without the paint.
    pub(super) fn cannot_get_it(
        &self,
        paint: &ResolvedPaint,
        of: &ListFor,
        is_wide: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = PaintId::of(paint);
        let is_marked = paint.unavailable;
        let own = self.state.replacing(&id).filter(|r| r.is_open);
        let more = (is_marked && own.is_none()).then(|| {
            let (id, of) = (id.clone(), of.clone());
            let name = format!("ways-{}-{}", id.vendor, id.code);
            button(name, IconName::Palette, self.words.get("ways-show"), cx).on_click(
                cx.listener(move |desk, _, _, cx| desk.show_ways(id.clone(), of.clone(), cx)),
            )
        });
        let of = of.clone();
        let switch = toggle(switch_id(&id), self.words.get("cannot-get"), is_marked, cx).on_click(
            cx.listener(move |desk, _, _, cx| {
                desk.cannot_get(id.clone(), of.clone(), !is_marked, cx);
            }),
        );
        column()
            .gap(INSIDE)
            .child(buttons().child(switch).children(more))
            .children(own.map(|own| self.ways(own, is_wide, cx)))
    }

    /// What was taken instead of a paint, and which projects were left out.
    pub(super) fn taken(&self, cx: &mut Context<Self>) -> Option<Div> {
        let words = &self.words;
        let own = self.state.replacing.as_ref()?;
        let left_out = own.left_out.iter();
        let left_out = left_out.map(|error| warning(words.data_error(error), vec![]));
        let taken = own.taken.as_ref().map(|taken| {
            let args = [
                ("paint", taken.paint.as_str().into()),
                ("paints", words.list(&taken.instead).into()),
            ];
            let undo = quiet_button(TAKE_BACK, IconName::Undo2, words.get("undo"), cx)
                .on_click(cx.listener(|desk, _, _, cx| desk.take_way_back(cx)));
            done(words.with("instead-of", args), vec![undo])
        });
        let is_empty = own.left_out.is_empty() && taken.is_none();
        (!is_empty).then(|| group().children(taken).children(left_out))
    }

    fn ways(&self, own: &Replacing, is_wide: bool, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let ways = match &own.ways {
            None => return column().child(note(words.get("loading"))),
            Some(Err(error)) => return told(words.data_error(error)),
            Some(Ok(ways)) => ways,
        };
        let all = &ways.found.ways;
        if all.is_empty() {
            return column().child(normal(words.get("ways-none")));
        }
        let steps = ways.needing.steps.len();
        let count = (steps > 1).then(|| {
            let projects = ways.needing.projects.len();
            let args = [("steps", steps.into()), ("projects", projects.into())];
            normal(words.with("ways-steps", args))
        });
        let count_of = u16::try_from(all.len()).unwrap_or(1);
        let tiles = all.iter().map(|way| self.way(own, ways, way, cx));
        let tiles = div()
            .grid()
            .map(|d| match is_wide {
                true => d.grid_cols(count_of),
                false => d.grid_cols(1).grid_rows(count_of),
            })
            .gap(AROUND)
            .children(tiles);
        column().gap(INSIDE).children(count).child(tiles)
    }

    /// One way. It can be pressed if a step needs the paint.
    fn way(&self, own: &Replacing, ways: &Ways, way: &Way, cx: &mut Context<Self>) -> AnyElement {
        let words = &self.words;
        let paint = &ways.found.paint;
        let (title, used, names) = match &way.instead {
            Instead::Paint(new) => {
                let range = new.range.as_ref().unwrap_or(&new.vendor).clone();
                let other = || other_series(&paint.vendor).range;
                let (key, series) = match way.kind {
                    WayKind::SameSeries if paint.mixable => ("way-same", range),
                    WayKind::SameSeries => ("way-same", new.vendor.clone()),
                    _ if paint.mixable => ("way-pure", other()),
                    _ => ("way-other", other()),
                };
                let title = words.with(key, [("series", series.into())]);
                (title, colours::paint(words, new, None), new.label())
            }
            Instead::Mix(recipes) => {
                let index = way.furthest.as_ref().map_or(0, |f| f.index);
                let recipe = recipes.get(index);
                let parts = recipe.iter().flat_map(|r| &r.ingredients);
                let names: Vec<_> = parts.map(|i| i.paint.label()).collect();
                let used = recipe.map_or_else(column, |recipe| self.mixed(recipe));
                (words.get("way-mix"), used, words.list(&names))
            }
        };
        let steps = &ways.needing.steps;
        let furthest = way.furthest.as_ref();
        let step = furthest.and_then(|f| steps.get(f.index));
        let step = step.filter(|_| steps.len() > 1 && paint.mixable).map(|s| {
            let args = [
                ("area", words.owner(&s.at.of).into()),
                ("step", words.step(s.at.step).into()),
            ];
            let at = words.with("area-step", args);
            small(match own.of {
                ListFor::Project(_) => at,
                ListFor::All => {
                    let project = s.project.as_str().into();
                    words.with("needed-for", [("project", project), ("areas", at.into())])
                }
            })
        });
        let differs = furthest.map(|f| {
            let text = match f.difference() {
                Some(_) => words.difference(&difference(f.wanted, f.offered)),
                None => words.get("almost-same"),
            };
            capitalised(&text)
        });
        let halves = furthest.map(|f| {
            let offered = Sample {
                colour: Some(f.offered),
                look: way.look(),
            };
            let wanted = Sample {
                colour: Some(f.wanted),
                look: ways.found.wanted_look(),
            };
            let halves = [
                (words.get("wanted"), wanted),
                (words.get("instead"), offered),
            ];
            pair(words, halves, COLOUR_LARGE, Surface::Control)
        });
        let mixed = (!way.mixed.is_empty()).then(|| words.get("way-rest-mixed"));
        let label = [
            Some(title.clone()),
            Some(names),
            differs.clone(),
            mixed.clone(),
        ];
        let label = label.into_iter().flatten().collect::<Vec<_>>().join(". ");
        let content = column()
            .gap(INSIDE)
            // On top, so that they stand in one line in all tiles.
            .children(halves)
            .child(column().child(heading(title)).children(step))
            .children(differs.map(normal))
            .child(used)
            .children(mixed.map(small));
        if ways.needing.projects.is_empty() {
            return tile(content).into_any_element();
        }
        let kind = way.kind;
        card(way_id(kind), label, false, content, cx)
            .on_click(cx.listener(move |desk, _, _, cx| desk.take_way(kind, cx)))
            .into_any_element()
    }
}
