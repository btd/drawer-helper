//! Areas, one picture, and the recipes of one area.

use std::{cell::Cell, rc::Rc, sync::Arc};

use gpui_kit::{
    AnyElement, Bounds, ClickEvent, Context, Corners, Div, KeyDownEvent, MouseButton, Pixels,
    RenderImage, Role, SharedString, TestSupportExt as _, Window, canvas, div, prelude::*, px,
    size,
};
use paint_core::{
    advice::Wanted,
    plan::{AreaPlan, PlanStep, Size, Step},
    project::{ProjectArea, ProjectPicture, ShelfChange},
    render::overview_columns,
};

use super::{column, row, told, warning};
use crate::{
    Desk, Shown,
    correcting::NOTE_BUTTON,
    drawing::{fitted, paint_outline},
    icons::IconName,
    look::{self, grey},
    outlining::Files,
    state::{Open, Shade, Text, paints_of, waits_for_paint},
    words::Told,
    work::{Loaded, PictureSize},
};

const WIDE: f32 = 1100.0;
pub(super) const NARROW: f32 = 700.0;
const AREAS: f32 = 220.0;
const RECIPES: f32 = 420.0;
/// Height of the picture when it is above or below something.
const PICTURE: f32 = 420.0;
/// Least height of a row of pictures in the overview.
const OVERVIEW_ROW: f32 = 200.0;
const BAND_WIDTH: f32 = 170.0;

fn area_id(index: usize) -> SharedString {
    format!("area-{index}").into()
}

fn more_id(step: Step) -> &'static str {
    match step {
        Step::Shadow => "step-shadow",
        Step::Base => "step-base",
        Step::Highlight => "step-highlight",
    }
}

fn in_the_middle(content: impl IntoElement) -> Div {
    row_in_the_middle().flex_1().min_h_0().child(content)
}

fn row_in_the_middle() -> Div {
    div().flex().w_full().items_center().justify_center()
}

impl Desk {
    pub(crate) fn project_page(
        &self,
        width: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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
        let recipes = self.recipes(open, loaded, window, cx);
        let page = div().flex_1().min_h_0().flex();
        if width >= WIDE {
            let recipes = look::scroller("recipes", &self.recipes, recipes)
                .flex_none()
                .w(px(RECIPES))
                .h_full()
                .bg(grey(look::PANEL))
                .border_l_1()
                .border_color(grey(look::LINE));
            let picture = self.picture_part(open, true, cx).flex_1().h_full();
            return page
                .child(areas)
                .child(picture)
                .child(recipes)
                .into_any_element();
        }
        let picture = self.picture_part(open, false, cx).flex_none();
        let picture = if open.is_overview() {
            picture
        } else {
            picture.h(px(PICTURE))
        };
        let both = column().child(recipes.flex_none()).child(picture);
        let below = look::scroller("recipes", &self.recipes, both).flex_1();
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
        let areas = open.areas().iter().enumerate();
        let buttons = areas.map(|(index, area)| {
            let is_current = index == chosen;
            let colour = self.plan_of(area.name()).and_then(AreaPlan::base_colour);
            look::control(area_id(index), area.name().to_owned(), cx)
                .aria_selected(is_current)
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
                .child(look::spot(colour))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(look::TITLE_TEXT))
                        .line_height(px(look::TITLE_TEXT + 6.0))
                        .child(area.name().to_owned()),
                )
                .on_mouse_down(MouseButton::Right, {
                    let area = area.name().to_owned();
                    cx.listener(move |desk, event, window, cx| {
                        desk.area_menu(area.clone(), event, window, cx);
                    })
                })
                .on_click(cx.listener(move |desk, _, window, cx| {
                    desk.choose_area(index, window, cx);
                }))
        });
        let buttons: Vec<_> = buttons.collect();
        let add = look::main_button("add-area", IconName::Brush, self.words.get("add-area"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.outline(None, window, cx)));
        let how = look::dim(self.words.get("add-area-how"));
        let list = div()
            .flex()
            .gap_1()
            .p_2()
            .child(row().child(add))
            .child(div().w_full().px_1().pb_2().child(how))
            .children(buttons);
        let list = if is_narrow {
            list.flex_wrap()
        } else {
            list.flex_col()
        };
        look::scroller("areas-inside", &self.area_list, list)
            .id("areas")
            .role(Role::List)
            .aria_label(self.words.get("areas"))
            .test_support()
            .flex_none()
            .border_color(grey(look::LINE))
            .map(|d| {
                if is_narrow {
                    d.max_h(px(170.0)).border_b_1()
                } else {
                    d.w(px(AREAS)).h_full().border_r_1()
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
                look::focus_of(&area_id(next), cx).focus(window, cx);
                look::follow_focus();
            }))
    }

    // Picture

    fn picture_part(&self, open: &Open, is_wide: bool, cx: &mut Context<Self>) -> Div {
        let is_overview = open.is_overview();
        let shown = open.picture().filter(|_| !is_overview);
        let label = shown.map(|p| p.label.as_str());
        let buttons = open.pictures().iter().map(|picture| {
            let is_current = Some(picture.label.as_str()) == label;
            let own = picture.label.clone();
            look::choice(
                format!("picture-{}", picture.label),
                own.clone(),
                is_current,
                cx,
            )
            .on_click(cx.listener(move |desk, _, window, cx| {
                desk.pick_picture(&own, window, cx);
            }))
        });
        let all = (!open.areas().is_empty()).then(|| {
            look::choice("overview", self.words.get("overview"), is_overview, cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.pick_overview(window, cx)))
                .into_any_element()
        });
        let buttons = buttons.map(IntoElement::into_any_element);
        let buttons: Vec<_> = all.into_iter().chain(buttons).collect();
        let picture = if is_overview {
            self.overview(open, is_wide, cx)
        } else if let Some(shown) = shown {
            let outlined = open.area().filter(|_| open.is_outlined());
            self.shown_picture("picture".into(), shown, outlined, cx)
        } else {
            in_the_middle(look::dim(self.words.get("no-picture")))
        };
        let add = look::icon_button(
            "add-picture",
            IconName::Plus,
            self.words.get("add-picture"),
            cx,
        )
        .on_click(cx.listener(|desk, _, window, cx| desk.choose_files(Files::Open, window, cx)));
        let buttons = row()
            .flex_none()
            .w_full()
            .flex_wrap()
            .justify_center()
            .gap_2()
            .children((!buttons.is_empty()).then(|| {
                look::named_choices(self.words.get("picture-choice"), buttons).justify_center()
            }))
            .child(add);
        column()
            .items_center()
            .gap_3()
            .p_4()
            .child(picture)
            .child(buttons)
            .children(self.picture_told())
            .child(self.shades(cx))
    }

    /// Why no picture was added, or that one is being read.
    pub(super) fn picture_told(&self) -> Option<Div> {
        if !self.previewing.is_empty() {
            return Some(column().child(look::dim(self.words.get("loading"))));
        }
        let problem = self.state.keeping.file_problem.as_ref()?;
        Some(warning(told(self.file_told(problem))))
    }

    /// Painted or not, in colour or in black and white.
    pub(super) fn shades(&self, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let open = self.state.open.as_ref();
        let has_areas = open.is_some_and(|o| !o.areas().is_empty());
        let shades = [
            ("painted-picture", Shade::Painted),
            ("original-picture", Shade::Original),
            ("grey-picture", Shade::Grey),
            ("grey-plan", Shade::Planned),
        ];
        let shades = shades.into_iter();
        let shades = shades.filter(|(_, s)| has_areas || *s != Shade::Planned);
        let buttons = shades.map(|(key, shade)| {
            look::choice(key, words.get(key), self.state.shade == shade, cx)
                .on_click(cx.listener(move |desk, _, _, cx| desk.choose_shade(shade, cx)))
        });
        let buttons: Vec<_> = buttons.collect();
        let is_planned = self.state.shade == Shade::Planned;
        let loaded = open.and_then(|o| o.loaded.as_ref()).filter(|_| is_planned);
        let alike = loaded.into_iter().flat_map(|l| &l.view.plan.alike);
        let alike = alike.map(|names| {
            let names: Vec<_> = names.iter().map(String::clone).collect();
            look::text(words.with("areas-alike", [("areas", words.list(&names).into())]))
                .max_w_full()
        });
        column()
            .flex_none()
            .w_full()
            .items_center()
            .gap_2()
            .child(look::named_choices(words.get("shade"), buttons).justify_center())
            .children(alike)
    }

    /// The colours of all areas together: the pictures they are in, and shadow, base and highlight of
    /// each.
    fn overview(&self, open: &Open, is_wide: bool, cx: &mut Context<Self>) -> Div {
        let pictures = open.overview_pictures();
        let columns = overview_columns(pictures.len());
        let columns = if is_wide { columns } else { columns.min(2) };
        let rows = pictures.chunks(columns).map(|row| {
            let cells = (0..columns).map(|n| {
                let cell = div().flex().flex_col().flex_1().min_w_0().gap_1();
                cell.children(row.get(n).map(|picture| {
                    let id = format!("overview-{}", picture.label);
                    self.shown_picture(id.into(), picture, None, cx)
                }))
                .children(row.get(n).map(|picture| {
                    let name = look::dim(picture.label.clone());
                    row_in_the_middle().child(name)
                }))
            });
            let cells: Vec<_> = cells.collect();
            div()
                .flex()
                .flex_1()
                .min_h(px(OVERVIEW_ROW))
                .gap_3()
                .children(cells)
        });
        let rows: Vec<_> = rows.collect();
        let bands = self.bands(open, cx);
        let all = column().min_h_full().gap_3().children(rows).child(bands);
        if is_wide {
            look::scroller("overview-inside", &self.overview, all)
                .flex_1()
                .w_full()
        } else {
            div().w_full().child(all)
        }
    }

    /// The colours of each area. Pressing them shows its recipes.
    fn bands(&self, open: &Open, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let chosen = open.chosen();
        let is_grey = matches!(self.state.shade, Shade::Grey | Shade::Planned);
        let areas = open.areas().iter().enumerate().map(|(index, area)| {
            let tones = self.plan_of(area.name()).and_then(AreaPlan::tones);
            let tones = tones.map(|t| if is_grey { t.grey() } else { t });
            let is_current = index == chosen;
            look::control(format!("band-{index}"), area.name().to_owned(), cx)
                .aria_selected(is_current)
                .when(is_current, |d| d.bg(grey(look::RAISED)))
                .flex()
                .flex_col()
                .gap_1()
                .p_2()
                .w(px(BAND_WIDTH))
                .child(look::band(&self.words, tones.as_ref()))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .children(is_current.then(look::current_bar))
                        .child(div().min_w_0().child(area.name().to_owned())),
                )
                .on_click(cx.listener(move |desk, _, window, cx| {
                    desk.choose_area(index, window, cx);
                }))
        });
        let areas: Vec<_> = areas.collect();
        let label = self
            .words
            .with("overview-of", [("project", self.open_name().into())]);
        div()
            .id("bands")
            .role(Role::List)
            .aria_label(label)
            .flex()
            .flex_none()
            .flex_wrap()
            .justify_center()
            .gap_2()
            .children(areas)
    }

    /// A picture in the chosen view, or why it cannot be shown.
    fn shown_picture(
        &self,
        id: SharedString,
        shown: &ProjectPicture,
        outlined: Option<&ProjectArea>,
        cx: &mut Context<Self>,
    ) -> Div {
        let key = (shown.id.clone(), PictureSize::Large);
        let plain = || self.pictures.get(&key);
        match self.shown_drawn(shown).unwrap_or_else(plain) {
            Some(Shown::Ready(image)) => self.picture(id, &shown.label, outlined, image, cx),
            Some(Shown::Failed(problem)) => {
                let Told { text, detail } = self.words.picture_problem(problem);
                let text = format!("{} {text}", self.words.get("picture-failed"));
                in_the_middle(told(Told { text, detail }).p_4())
            }
            _ => in_the_middle(look::dim(self.words.get("loading"))),
        }
    }

    /// Pressing a place in it chooses the area there.
    fn picture(
        &self,
        id: SharedString,
        shown: &str,
        area: Option<&ProjectArea>,
        image: &Arc<RenderImage>,
        cx: &mut Context<Self>,
    ) -> Div {
        let label = match area {
            Some(area) => {
                let args = [("picture", shown.into()), ("area", area.name().into())];
                self.words.with("area-picture", args)
            }
            None => self.words.with("picture", [("picture", shown.into())]),
        };
        // In the overview its name is right below it.
        let is_named = self.state.open.as_ref().is_some_and(Open::is_overview);
        let shown = shown.to_owned();
        let outlines = area.map(|a| a.input.outlines.clone()).unwrap_or_default();
        let image = image.clone();
        let own = image.size(0);
        let own = size(px(own.width.0 as f32), px(own.height.0 as f32));
        let place = Rc::new(Cell::new(Bounds::default()));
        let drawn = place.clone();
        let drawing = canvas(
            move |space, _, _| {
                let mut bounds = fitted(space, own);
                if is_named {
                    bounds.origin.y = space.bottom() - bounds.size.height;
                }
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
                .id(id)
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
                    if let Some(area) = open.and_then(|o| o.area_at(&shown, x, y)) {
                        desk.choose_area(area, window, cx);
                    }
                })),
        )
    }

    // Recipes

    fn recipes(
        &self,
        open: &Open,
        loaded: &Loaded,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let plan = &loaded.view.plan;
        let about = |note: &str| self.words.with("project-note", [("note", note.into())]);
        let project_note = loaded.view.note.as_deref().map(about).map(look::dim);
        let list = column()
            .gap_4()
            .p_4()
            .children(self.last_change(open, cx))
            .children(self.offers(open, cx));
        let Some(area) = plan.areas.get(open.chosen()) else {
            return list.children(project_note);
        };
        let several = open.area().is_some_and(|a| a.several_colours);
        let several = several.then(|| warning(look::text(self.words.get("several-colours"))));
        let missing = self.missing_steps(open, area).map(look::dim);
        let is_only = area.steps.len() == 1;
        let steps = area.steps.iter().enumerate().map(|(index, step)| {
            self.step(loaded, area, step, is_only, cx)
                .when(index > 0, |d| d.border_t_1().border_color(grey(look::LINE)))
        });
        let steps: Vec<_> = steps.collect();
        let name = area.name.clone();
        let edit = look::icon_button(
            "edit-area",
            IconName::Pencil,
            self.words.get("edit-area"),
            cx,
        )
        .on_click(cx.listener(move |desk, _, window, cx| desk.outline(Some(&name), window, cx)));
        let title = row().gap_3().child(look::big(area.name.clone()).flex_1());
        list.child(title.child(edit))
            .children(self.area_note(area, window, cx))
            .children(self.no_paints(cx))
            .children(several)
            .children(steps)
            .children(missing)
            .children(self.area_buttons(area, cx))
            .children(project_note)
    }

    /// The note of the area, or the field to change it.
    fn area_note(&self, area: &AreaPlan, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        let words = &self.words;
        let text = Text::AreaNote(area.name.clone());
        let Some(draft) = self.state.draft(&text) else {
            let note = words.with("note", [("note", area.note.as_deref()?.into())]);
            let change = self.note_button("change-note", area, cx);
            return Some(row().gap_3().child(look::text(note).flex_1()).child(change));
        };
        let label = words.get("note-title");
        let field = look::text_field("area-note", label.clone(), &self.area_note, window, cx);
        let save = look::icon_button("save-area-note", IconName::Save, words.get("save"), cx)
            .on_click(cx.listener(move |desk, _, window, cx| desk.save_text(&text, window, cx)));
        let cancel = look::button("cancel-note", words.get("cancel"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.cancel_note(window, cx)));
        Some(
            column()
                .gap_1()
                .child(look::text(label))
                .child(field)
                .children(self.draft_problem(draft))
                .child(row().gap_2().child(save).child(cancel)),
        )
    }

    fn note_button(
        &self,
        key: &str,
        area: &AreaPlan,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let name = area.name.clone();
        look::icon_button(NOTE_BUTTON, IconName::Pencil, self.words.get(key), cx)
            .on_click(cx.listener(move |desk, _, window, cx| desk.write_note(&name, window, cx)))
    }

    fn area_buttons(&self, area: &AreaPlan, cx: &mut Context<Self>) -> Option<Div> {
        let is_open = self.state.draft(&Text::AreaNote(area.name.clone()));
        let has_note = is_open.is_some() || area.note.is_some();
        let note = (!has_note).then(|| self.note_button("add-note", area, cx));
        note.map(|note| row().pt_3().child(note))
    }

    /// Which steps the area does not have, and why. Nothing if the user chose its steps.
    fn missing_steps(&self, open: &Open, area: &AreaPlan) -> Option<String> {
        let is_chosen = open.area()?.input.steps.is_some();
        let is_special =
            |s: &PlanStep| matches!(&s.result.target.wanted, Wanted::Paint(p) if !p.mixable);
        if is_chosen || area.steps.iter().any(is_special) {
            return None;
        }
        let words = &self.words;
        let has = |step: Step| area.steps.iter().any(|s| s.step == step);
        let missing = Step::ALL.into_iter().filter(|s| !has(*s));
        let missing: Vec<_> = missing.map(|s| words.step(s)).collect();
        let args = [("steps", words.list(&missing).into())];
        match area.size {
            _ if missing.is_empty() => None,
            Size::Small => Some(words.with("steps-small", args)),
            Size::Normal => Some(words.with("steps-alike", args)),
        }
    }

    /// What the app changed last, until someone else changes the project.
    pub(super) fn last_change(&self, open: &Open, cx: &mut Context<Self>) -> Option<Div> {
        let last = open.last()?;
        let text = if last.undone {
            self.words.get("taken-back")
        } else {
            self.words.changes(&last.did)
        };
        let undo = open.to_undo().map(|_| {
            look::icon_button("undo", IconName::Undo2, self.words.get("undo"), cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.undo_change(window, cx)))
        });
        Some(
            row()
                .gap_3()
                .child(look::text(text).flex_1())
                .children(undo),
        )
    }

    fn step(
        &self,
        loaded: &Loaded,
        area: &AreaPlan,
        step: &PlanStep,
        is_only: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let words = &self.words;
        let optional = step.optional.then(|| look::mark(words.get("optional")));
        let title = row()
            .gap_3()
            .pb_2()
            .when(!is_only, |d| {
                d.child(look::big(words.step(step.step)).flex_1())
            })
            .children(optional);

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
        let alternatives = look::dim(words.count("alternatives", alternatives));

        column()
            .gap_3()
            .pt_3()
            .child(title)
            .child(self.how(&area.name, step, is_only, cx))
            .children(changes)
            .child(alternatives)
    }

    /// The colour of a step, and what it is painted with. The colour leads to other ones.
    fn how(&self, area: &str, step: &PlanStep, is_only: bool, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let result = &step.result;
        let (name, own) = (area.to_owned(), step.step);
        let label = words.get("other-recipes");
        let label = if is_only {
            label
        } else {
            format!("{}. {label}", words.step(own))
        };
        let more = |colour| {
            look::control(more_id(own), label, cx)
                .flex_none()
                .self_start()
                .child(look::sample(words, colour, look::SAMPLE_BIG))
                .on_click(cx.listener(move |desk, _, window, cx| {
                    desk.open_step(&name, own, window, cx);
                }))
        };
        let beside = |sample, paints: Div| {
            let both = div().flex().items_start().gap_3();
            both.child(sample).child(paints.flex_1())
        };
        if let Wanted::Paint(paint) = &result.target.wanted {
            let line = look::paint_line(words, paint, None);
            let as_it_is = look::dim(words.get("use-as-it-is"));
            let about = column().gap_3().child(line).child(as_it_is);
            return beside(more(step.planned_colour), about);
        }
        let helpful = result.suggested.as_ref().filter(|_| waits_for_paint(step));
        if let (Some(suggested), None) = (helpful, &result.recommended) {
            let line = look::paint_line(words, &suggested.paint, None);
            let to_buy = look::text(words.get("to-buy"));
            let about = column().gap_3().child(to_buy).child(line);
            return beside(more(suggested.paint.lab()), about);
        }
        let Some(recipe) = &result.recommended else {
            let none = column().child(look::text(words.get("no-recipe")));
            return beside(more(step.planned_colour), none);
        };
        let Some((wanted, reason)) = self.not_reached(step, recipe) else {
            return beside(more(step.planned_colour), look::paints(words, recipe));
        };
        let titled = |sample: AnyElement, key| {
            let title = look::dim(words.get(key));
            column().gap_1().child(sample).child(title)
        };
        let wanted = look::sample(words, Some(wanted), look::SAMPLE_BIG);
        let wanted = div().p(px(3.0)).child(wanted).into_any_element();
        let mix = more(Some(recipe.predicted)).into_any_element();
        let both = div().flex().flex_wrap().gap_3();
        column()
            .gap_3()
            .child(
                both.child(titled(mix, "predicted"))
                    .child(titled(wanted, "wanted")),
            )
            .child(look::text(reason))
            .child(look::paints(words, recipe))
            .children(self.helpful(step))
    }
}
