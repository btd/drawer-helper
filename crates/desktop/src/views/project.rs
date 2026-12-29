//! Areas, one picture, and the recipes of one area.

use std::{cell::Cell, rc::Rc, sync::Arc};

use gpui_kit::{
    AnyElement, Bounds, ClickEvent, Context, Corners, Div, KeyDownEvent, PathBuilder, Pixels,
    RenderImage, Role, Size, TestSupportExt as _, Window, canvas, div, point, prelude::*, px, size,
};
use paint_core::{
    advice::{Advice, Recipe, Wanted},
    catalogue::ResolvedPaint,
    colour::difference,
    plan::{AreaPlan, PlanStep, RecipeFrom},
    project::{ProjectArea, ShelfChange},
    reference::Outline,
    solver::Verdict,
};

use super::{column, row, told};
use crate::{
    Desk, Shown,
    look::{self, grey},
    state::Open,
    words::Told,
    work::{Loaded, PictureSize},
};

const WIDE: f32 = 1100.0;
const NARROW: f32 = 700.0;
const AREAS: f32 = 240.0;
const RECIPES: f32 = 480.0;
/// Height of the picture when it is above or below something.
const PICTURE: f32 = 420.0;

/// The part of `space` that a picture fills, in its middle.
fn fitted(space: Bounds<Pixels>, picture: Size<Pixels>) -> Bounds<Pixels> {
    let scale = (space.size.width / picture.width).min(space.size.height / picture.height);
    let own = size(picture.width * scale, picture.height * scale);
    let rest = space.size - own;
    let origin = space.origin + point(rest.width / 2.0, rest.height / 2.0);
    Bounds { origin, size: own }
}

/// Dark below light, so it is visible on any picture.
fn paint_outline(outline: &Outline, bounds: Bounds<Pixels>, window: &mut Window) {
    for (width, colour) in [(6.0, look::EDGE_DARK), (2.5, look::EDGE_LIGHT)] {
        let mut path = PathBuilder::stroke(px(width));
        for (index, corner) in outline.iter().enumerate() {
            let x = bounds.size.width * corner[0] as f32;
            let y = bounds.size.height * corner[1] as f32;
            let at = bounds.origin + point(x, y);
            if index == 0 {
                path.move_to(at);
            } else {
                path.line_to(at);
            }
        }
        path.close();
        if let Ok(path) = path.build() {
            window.paint_path(path, grey(colour));
        }
    }
}

fn is_done(area: &ProjectArea) -> bool {
    let mut steps = area.steps.iter();
    steps.clone().any(|s| s.done) && steps.all(|s| s.done || s.optional)
}

impl Desk {
    pub(crate) fn project_page(&self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let Some(open) = &self.state.open else {
            return div().into_any_element();
        };
        if let Some(error) = &open.error {
            let problem = told(self.words.data_error(error));
            return problem.flex_1().p_6().into_any_element();
        }
        let Some(loaded) = &open.loaded else {
            let loading = look::dim(self.words.get("loading"));
            return div().flex_1().p_6().child(loading).into_any_element();
        };
        let areas = self.areas(open, width < NARROW, cx);
        let recipes = self.recipes(open, loaded);
        let page = div().flex_1().min_h_0().flex();
        if width >= WIDE {
            let recipes = div()
                .id("recipes")
                .track_scroll(&self.recipes)
                .flex_none()
                .w(px(RECIPES))
                .h_full()
                .overflow_y_scroll()
                .bg(grey(look::PANEL))
                .border_l_1()
                .border_color(grey(look::LINE))
                .child(recipes);
            let picture = self.picture_part(open, cx).flex_1().h_full();
            return page
                .child(areas)
                .child(picture)
                .child(recipes)
                .into_any_element();
        }
        let picture = self.picture_part(open, cx).flex_none().h(px(PICTURE));
        let below = div()
            .id("recipes")
            .track_scroll(&self.recipes)
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .child(recipes.flex_none())
            .child(picture);
        page.when(width < NARROW, |d| d.flex_col())
            .child(areas)
            .child(below)
            .into_any_element()
    }

    fn areas(
        &self,
        open: &Open,
        is_narrow: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let chosen = open.chosen();
        let areas = open.areas().iter().zip(&self.areas).enumerate();
        let buttons = areas.map(|(index, (area, focus))| {
            let is_current = index == chosen;
            let done = is_done(area).then(|| self.words.get("done"));
            let label = match &done {
                Some(done) => format!("{}. {done}", area.name()),
                None => area.name().to_owned(),
            };
            look::control(format!("area-{index}"), label)
                .aria_selected(is_current)
                .track_focus(focus)
                .when(is_current, |d| d.bg(grey(look::RAISED)))
                .flex()
                .items_center()
                .gap_2()
                .px_2()
                .map(|d| {
                    let bar = div().flex_none().w(px(4.0));
                    let bar = if is_current { look::current_bar() } else { bar };
                    d.child(bar)
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(look::BIG_TEXT))
                        .line_height(px(look::BIG_TEXT + 6.0))
                        .child(area.name().to_owned()),
                )
                .children(done.map(|done| div().flex_none().child(done)))
                .on_click(cx.listener(move |desk, _, window, cx| {
                    desk.choose_area(index, window, cx);
                }))
        });
        let buttons: Vec<_> = buttons.collect();
        div()
            .id("areas")
            .role(Role::List)
            .aria_label(self.words.get("areas"))
            .test_support()
            .flex_none()
            .flex()
            .gap_1()
            .p_2()
            .border_color(grey(look::LINE))
            .overflow_y_scroll()
            .map(|d| {
                if is_narrow {
                    d.flex_wrap().max_h(px(170.0)).border_b_1()
                } else {
                    d.flex_col().w(px(AREAS)).h_full().border_r_1()
                }
            })
            .on_key_down(cx.listener(|desk, event: &KeyDownEvent, window, cx| {
                let Some(open) = &desk.state.open else { return };
                let (now, last) = (open.chosen(), open.areas().len().saturating_sub(1));
                let next = match event.keystroke.key.as_str() {
                    "up" | "left" => now.saturating_sub(1),
                    "down" | "right" => (now + 1).min(last),
                    _ => return,
                };
                cx.stop_propagation();
                desk.choose_area(next, window, cx);
                if let Some(focus) = desk.areas.get(next) {
                    focus.focus(window, cx);
                }
            }))
            .children(buttons)
    }

    // Picture

    fn picture_part(&self, open: &Open, cx: &mut Context<Self>) -> Div {
        let shown = open.picture();
        let label = shown.map(|p| p.label.as_str());
        let buttons = open.pictures().iter().map(|picture| {
            let is_current = Some(picture.label.as_str()) == label;
            let own = picture.label.clone();
            look::control(format!("picture-{}", picture.label), own.clone())
                .aria_selected(is_current)
                .when(is_current, |d| d.bg(grey(look::RAISED)))
                .child(
                    look::framed()
                        .gap_2()
                        .px_3()
                        .when(is_current, |d| d.child(look::current_bar()))
                        .child(own.clone()),
                )
                .on_click(cx.listener(move |desk, _, window, cx| {
                    desk.pick_picture(&own, window, cx);
                }))
        });
        let buttons: Vec<_> = buttons.collect();
        let key = shown.map(|p| (p.id.clone(), PictureSize::Large));
        let middle = |content: AnyElement| {
            let space = div().flex_1().min_h_0().w_full();
            space.flex().items_center().justify_center().child(content)
        };
        let picture = match key.map(|key| self.pictures.get(&key)) {
            None => middle(look::dim(self.words.get("no-picture")).into_any_element()),
            Some(Some(Shown::Ready(image))) => self.picture(open, image, cx),
            Some(Some(Shown::Failed(problem))) => {
                let Told { text, detail } = self.words.picture_problem(problem);
                let text = format!("{} {text}", self.words.get("picture-failed"));
                middle(told(Told { text, detail }).p_4().into_any_element())
            }
            Some(_) => middle(look::dim(self.words.get("loading")).into_any_element()),
        };
        column().items_center().gap_3().p_4().child(picture).child(
            row()
                .flex_none()
                .flex_wrap()
                .justify_center()
                .gap_2()
                .children(buttons),
        )
    }

    fn picture(&self, open: &Open, image: &Arc<RenderImage>, cx: &mut Context<Self>) -> Div {
        let label = open.picture().map_or("", |p| p.label.as_str());
        let area = open.area().filter(|_| open.is_outlined());
        let label = match area {
            Some(area) => {
                let args = [("picture", label.into()), ("area", area.name().into())];
                self.words.with("area-picture", args)
            }
            None => self.words.with("picture", [("picture", label.into())]),
        };
        let outlines = area.map(|a| a.input.outlines.clone()).unwrap_or_default();
        let image = image.clone();
        let own = image.size(0);
        let own = size(px(own.width.0 as f32), px(own.height.0 as f32));
        let place = Rc::new(Cell::new(Bounds::default()));
        let drawn = place.clone();
        let drawing = canvas(
            move |space, _, _| {
                let bounds = fitted(space, own);
                drawn.set(bounds);
                bounds
            },
            move |_, bounds, window, _| {
                let corners = Corners::all(px(6.0));
                // Fails only for a frame that does not exist.
                let _ = window.paint_image(bounds, bounds, corners, image, 0, false);
                for outline in &outlines {
                    paint_outline(outline, bounds, window);
                }
            },
        );
        div().flex_1().min_h_0().w_full().child(
            div()
                .id("picture")
                .role(Role::Image)
                .aria_label(label)
                .test_support()
                .size_full()
                .child(drawing.size_full())
                .on_click(cx.listener(move |desk, event: &ClickEvent, window, cx| {
                    let bounds: Bounds<Pixels> = place.get();
                    let from = event.position() - bounds.origin;
                    let x = f64::from(from.x / bounds.size.width);
                    let y = f64::from(from.y / bounds.size.height);
                    let open = desk.state.open.as_ref();
                    if let Some(area) = open.and_then(|o| o.area_at(x, y)) {
                        desk.choose_area(area, window, cx);
                    }
                })),
        )
    }

    // Recipes

    fn recipes(&self, open: &Open, loaded: &Loaded) -> Div {
        let plan = &loaded.view.plan;
        let about = |note: &str| self.words.with("project-note", [("note", note.into())]);
        let project_note = loaded.view.note.as_deref().map(about).map(look::dim);
        let list = column().gap_4().p_4();
        let Some(area) = plan.areas.get(open.chosen()) else {
            return list.children(project_note);
        };
        let note = area.note.as_deref();
        let note = note.map(|n| look::text(self.words.with("note", [("note", n.into())])));
        let is_only = area.steps.len() == 1;
        let steps = area.steps.iter().enumerate().map(|(index, step)| {
            self.step(loaded, area, step, is_only)
                .when(index > 0, |d| d.border_t_1().border_color(grey(look::LINE)))
        });
        list.child(look::big(area.name.clone()))
            .children(note)
            .children(steps)
            .children(project_note)
    }

    fn step(&self, loaded: &Loaded, area: &AreaPlan, step: &PlanStep, is_only: bool) -> Div {
        let words = &self.words;
        let marks = [(step.done, "done"), (step.optional, "optional")];
        let marks: Vec<_> = marks.iter().filter(|(applies, _)| *applies).collect();
        let marks = marks.into_iter().map(|(_, key)| look::mark(words.get(key)));
        let marks: Vec<_> = marks.collect();
        let has_title = !is_only || !marks.is_empty();
        let title = has_title.then(|| {
            row()
                .gap_3()
                .pb_2()
                .when(!is_only, |d| {
                    d.child(look::big(words.step(step.step)).flex_1())
                })
                .children(marks)
        });

        let changes = &loaded.view.shelf_changes;
        let own = changes
            .iter()
            .filter(|(at, _)| at.area == area.name && at.step == step.step);
        let is_used = |change: &ShelfChange| match change {
            ShelfChange::PaintBought(paint) => paints_of(step).any(|p| p.label() == paint.label()),
            _ => false,
        };
        let changes =
            own.map(|(_, change)| look::text(words.shelf_change(change, is_used(change))));
        let alternatives = step.result.alternatives.len();
        let alternatives =
            (alternatives > 0).then(|| look::dim(words.count("alternatives", alternatives)));

        column()
            .gap_3()
            .pt_3()
            .children(title)
            .child(self.how(step))
            .children(changes)
            .children(alternatives)
    }

    /// The colour of a step, and what it is painted with.
    fn how(&self, step: &PlanStep) -> Div {
        let words = &self.words;
        let result = &step.result;
        let beside = |colour, paints: Div| {
            let sample = look::sample(words, colour, look::SAMPLE_BIG);
            div()
                .flex()
                .items_start()
                .gap_4()
                .child(sample)
                .child(paints.flex_1())
        };
        let one = |paints| beside(step.planned_colour, paints);
        if let Wanted::Paint(paint) = &result.target.wanted {
            let line = look::paint_line(words, paint, None);
            let as_it_is = look::dim(words.get("use-as-it-is"));
            return one(column().gap_3().child(line).child(as_it_is));
        }
        if let Some(suggested) = result.suggested.as_ref().filter(|_| waits_for_paint(step)) {
            let line = look::paint_line(words, &suggested.paint, None);
            let to_buy = look::text(words.get("to-buy"));
            return beside(
                suggested.paint.lab(),
                column().gap_3().child(to_buy).child(line),
            );
        }
        let Some(recipe) = &result.recommended else {
            return one(column().child(look::text(words.get("no-recipe"))));
        };
        let is_far = result.verdict == Some(Verdict::OutOfReach);
        let Some(wanted) = step.original_colour.filter(|_| step.less_vivid || is_far) else {
            return one(self.paints(recipe));
        };
        let sample = |colour, key| {
            column()
                .gap_1()
                .child(look::sample(words, Some(colour), look::SAMPLE_BIG))
                .child(look::dim(words.get(key)))
        };
        let reason = if step.less_vivid {
            words.get("less-vivid")
        } else {
            let difference = words.difference(&difference(wanted, recipe.predicted));
            words.with("out-of-reach", [("difference", difference.into())])
        };
        let both = div().flex().flex_wrap().gap_4();
        column()
            .gap_3()
            .child(
                both.child(sample(recipe.predicted, "predicted"))
                    .child(sample(wanted, "wanted")),
            )
            .child(look::text(reason))
            .child(self.paints(recipe))
    }

    fn paints(&self, recipe: &Recipe) -> Div {
        let lines = recipe.ingredients.iter();
        let lines = lines.map(|i| look::paint_line(&self.words, &i.paint, Some(i.drops)));
        column().gap_4().children(lines)
    }
}

/// Only a paint that is not owned helps, and the user did not choose a recipe instead.
fn waits_for_paint(step: &PlanStep) -> bool {
    step.result.advice == Advice::Buy && step.recipe_from == RecipeFrom::Tool
}

/// The paints that a step is painted with.
fn paints_of(step: &PlanStep) -> impl Iterator<Item = &ResolvedPaint> {
    let recipe = step.result.recommended.iter();
    let as_it_is = match &step.result.target.wanted {
        Wanted::Paint(paint) => Some(paint),
        Wanted::Colour(_) => None,
    };
    let mixed = recipe.flat_map(|r| r.ingredients.iter().map(|i| &i.paint));
    mixed.chain(as_it_is)
}
