//! Areas, one picture, and the recipes of one area.

use std::{cell::Cell, rc::Rc, sync::Arc};

use gpui_kit::{
    AnyElement, Bounds, ClickEvent, Context, Corners, Div, KeyDownEvent, MouseButton, Pixels,
    RenderImage, Role, SharedString, TestSupportExt as _, Window, canvas, div, prelude::*, px,
    size,
};
use paint_core::{
    advice::{Recipe, Wanted},
    plan::{AreaPlan, PlanStep},
    project::{ProjectArea, ProjectPicture, ShelfChange, StepAt},
    render::overview_columns,
};

use super::{buttons, column, done, group, in_the_middle, page, row, told, warning};
use crate::{
    ADD_PICTURE, Desk, FROM_MODEL, Shown,
    correcting::NOTE_BUTTON,
    drawing::{above, fitted, paint_outline},
    icons::IconName,
    look::{
        self,
        colours::{self, Picture, colour, preview, preview_row, tones},
        elements::{
            Pressable, bar, bare_button, button, choice, choices, heading, large, line,
            main_button, mark, named_choices, normal, note, picture_panel, quiet_button,
            scrolled_panel, small, tall_field,
        },
        foundation::*,
    },
    outlining::Files,
    state::{Open, Shade, Text, paints_of, waits_for_paint},
    words::Told,
    work::{Loaded, PictureSize},
};

fn area_id(index: usize) -> SharedString {
    format!("area-{index}").into()
}

impl Desk {
    pub(crate) fn project_page(
        &self,
        width: Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(open) = &self.state.open else {
            return div().into_any_element();
        };
        if let Some(error) = &open.error {
            let problem = told(self.words.data_error(error));
            return page().child(problem.p(AROUND)).into_any_element();
        }
        let Some(loaded) = &open.loaded else {
            let loading = note(self.words.get("loading"));
            return page().child(loading.p(AROUND)).into_any_element();
        };
        let areas = self.areas(open, width < MIDDLE, cx);
        let recipes = self.recipes(open, loaded, window, cx);
        if width >= WIDE {
            let recipes = scrolled_panel("recipes", &self.recipes, recipes)
                .flex_none()
                .w(SIDE_WIDE)
                .h_full();
            let picture = self.picture_part(open, true, cx).flex_1().h_full();
            return page()
                .child(areas)
                .child(picture)
                .child(recipes)
                .into_any_element();
        }
        let picture = self.picture_part(open, false, cx).flex_none();
        let is_narrow = width < MIDDLE;
        let effects = is_narrow.then(|| self.effect_list(cx)).flatten();
        let recipes = look::elements::panel()
            .flex_none()
            .child(recipes.children(effects));
        let both = column().gap(GROUP).child(recipes).child(picture);
        let below = look::scroller("recipes", &self.recipes, both).flex_1();
        page()
            .when(width < MIDDLE, |d| d.flex_col())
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
        let rows = areas.map(|(index, area)| {
            let own = self.plan_of(area.name()).and_then(AreaPlan::base_colour);
            let name = area.name().to_owned();
            colours::row(&self.words, area_id(index), own, name, index == chosen, cx)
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
        let rows: Vec<_> = rows.collect();
        let add = main_button("add-area", IconName::Plus, self.words.get("add-area"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.outline(None, window, cx)));
        let how = rows
            .is_empty()
            .then(|| note(self.words.get("add-area-how")));
        let rows = if is_narrow {
            div().flex().flex_wrap().gap(GROUP).children(rows)
        } else {
            column().gap(GROUP).children(rows)
        };
        let list = column()
            .child(row().child(add))
            .children(how)
            .child(rows)
            // Where the list is low, they stand below the recipes.
            .children((!is_narrow).then(|| self.effect_list(cx)).flatten());
        scrolled_panel("areas-inside", &self.area_list, list)
            .id("areas")
            .role(Role::List)
            .aria_label(self.words.get("areas"))
            .test_support()
            .flex_none()
            .map(|d| {
                if is_narrow {
                    d.max_h(CARD_PICTURE)
                } else {
                    d.w(SIDE_NARROW).h_full()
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
        let picture = if is_overview {
            self.overview(open, is_wide, cx)
        } else if let Some(shown) = shown {
            let outlined = open.area().filter(|_| open.is_outlined());
            self.shown_picture("picture".into(), shown, outlined, cx)
        } else {
            in_the_middle(note(self.words.get("no-picture")))
        };
        let views = choices(self.words.get("shade"), self.shades(cx));
        let picture = picture_panel()
            .map(|d| match (is_wide, is_overview) {
                (true, _) => d.flex_1(),
                (false, true) => d,
                (false, false) => d.h(PICTURE_LOW),
            })
            .child(picture)
            .child(
                self.view
                    .room
                    .under(bar(Some(views), vec![]).children(self.clean_choices(cx))),
            );
        let all = (!open.areas().is_empty()).then(|| {
            let picture = Picture::Icon(IconName::Layers);
            preview(
                "overview",
                self.words.get("overview"),
                picture,
                is_overview,
                cx,
            )
            .on_click(cx.listener(|desk, _, window, cx| desk.pick_overview(window, cx)))
        });
        let shown = shown.map(|p| p.id.as_str());
        let own = open.pictures().iter().map(|picture| {
            let label = picture.label.clone();
            self.preview_of(picture, shown, cx)
                .on_click(cx.listener(move |desk, _, window, cx| {
                    desk.pick_picture(&label, window, cx);
                }))
        });
        let previews: Vec<_> = all.into_iter().chain(own).collect();
        column()
            .gap(GROUP)
            .child(picture)
            .children(self.alike())
            .children(self.picture_told())
            .child(self.previews(previews, true, cx))
    }

    pub(super) fn preview_of(
        &self,
        picture: &ProjectPicture,
        shown: Option<&str>,
        cx: &mut Context<Self>,
    ) -> Pressable {
        let id = format!("picture-{}", picture.label);
        let is_current = shown == Some(picture.id.as_str());
        let small = self.small_picture(&picture.id);
        preview(id, picture.label.clone(), small, is_current, cx)
    }

    /// These previews, then those that add a picture from a file and, if it has a use here, from a
    /// 3D model.
    pub(super) fn previews(
        &self,
        mut previews: Vec<Pressable>,
        with_model: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let adding = |id, icon, cx: &mut Context<Self>| {
            preview(id, self.words.get(id), Picture::Icon(icon), false, cx)
        };
        previews.push(adding(ADD_PICTURE, IconName::Plus, cx).on_click(
            cx.listener(|desk, _, window, cx| desk.choose_files(Files::Open, window, cx)),
        ));
        if with_model {
            previews.push(
                adding(FROM_MODEL, IconName::Box, cx)
                    .on_click(cx.listener(|desk, _, window, cx| desk.open_model(window, cx))),
            );
        }
        preview_row(&self.previews, self.words.get("picture-choice"), previews)
    }

    /// Why no picture was added, or that one is being read.
    pub(super) fn picture_told(&self) -> Option<Div> {
        if !self.previewing.is_empty() {
            return Some(column().child(note(self.words.get("loading"))));
        }
        let problem = self.state.keeping.file_problem.as_ref()?;
        Some(warning(self.file_told(problem), vec![]))
    }

    /// Painted or not, in colour or in black and white.
    fn shades(&self, cx: &mut Context<Self>) -> Vec<Pressable> {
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
        let shades = shades.map(|(key, shade)| {
            choice(key, self.words.get(key), self.state.shade == shade, cx)
                .on_click(cx.listener(move |desk, _, _, cx| desk.choose_shade(shade, cx)))
        });
        shades.collect()
    }

    /// The views, where there is no room for them on the picture.
    pub(super) fn named_shades(&self, cx: &mut Context<Self>) -> Div {
        let shades = named_choices(self.words.get("shade"), self.shades(cx));
        group().child(shades).children(self.alike())
    }

    /// Which areas cannot be told apart in the plan in black and white.
    fn alike(&self) -> Option<Div> {
        let words = &self.words;
        let open = self.state.open.as_ref()?;
        let loaded = open.loaded.as_ref()?;
        let alike = &loaded.view.plan.alike;
        (self.state.shade == Shade::Planned && !alike.is_empty()).then(|| {
            column().gap(TIGHT).children(alike.iter().map(|names| {
                let names: Vec<_> = names.iter().map(String::clone).collect();
                let args = [("areas", words.list(&names).into())];
                normal(words.with("areas-alike", args))
            }))
        })
    }

    /// The colours of all areas together: the pictures they are in, and shadow, base and highlight of
    /// each.
    fn overview(&self, open: &Open, is_wide: bool, cx: &mut Context<Self>) -> Div {
        let pictures = open.overview_pictures();
        let columns = overview_columns(pictures.len());
        let columns = if is_wide { columns } else { columns.min(2) };
        let rows = pictures.chunks(columns).map(|line| {
            let cells = (0..columns).map(|n| {
                let cell = div().flex().flex_col().flex_1().min_w_0().gap(TIGHT);
                cell.children(line.get(n).map(|picture| {
                    let id = format!("overview-{}", picture.label);
                    self.shown_picture(id.into(), picture, None, cx)
                }))
                .children(line.get(n).map(|picture| {
                    let name = small(picture.label.clone());
                    row().w_full().justify_center().child(name)
                }))
            });
            let cells: Vec<_> = cells.collect();
            div()
                .flex()
                .flex_1()
                .min_h(CARD_PICTURE)
                .gap(INSIDE)
                .children(cells)
        });
        let rows: Vec<_> = rows.collect();
        let bands = self.bands(open, cx);
        let all = column()
            .min_h_full()
            .gap(AROUND)
            .p(AROUND)
            .children(rows)
            .child(bands)
            .child(div().flex_none().h(self.view.room.get()));
        if is_wide {
            look::scroller("overview-inside", &self.overview, all).flex_1()
        } else {
            all
        }
    }

    /// The colours of each area. Pressing them shows its recipes.
    fn bands(&self, open: &Open, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let chosen = open.chosen();
        let is_grey = matches!(self.state.shade, Shade::Grey | Shade::Planned);
        let areas = open.areas().iter().enumerate().map(|(index, area)| {
            let own = self.plan_of(area.name()).and_then(AreaPlan::tones);
            let own = own.map(|t| if is_grey { t.grey() } else { t });
            let content = column()
                .gap(GROUP)
                .child(tones(own.as_ref(), COLOUR_SMALL, Surface::Control))
                .child(div().child(area.name().to_owned()));
            let label = area.name().to_owned();
            colours::card(format!("band-{index}"), label, index == chosen, content, cx)
                .w(NAME)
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
            .gap(AROUND)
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
                in_the_middle(told(Told { text, detail }).p(AROUND))
            }
            _ => in_the_middle(note(self.words.get("loading"))),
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
        let room = self.view.room.clone();
        let drawing = canvas(
            move |space, _, _| {
                let space = if is_named {
                    space
                } else {
                    above(space, room.get())
                };
                let mut bounds = fitted(space, own);
                if is_named {
                    bounds.origin.y = space.bottom() - bounds.size.height;
                }
                drawn.set(bounds);
                bounds
            },
            move |_, bounds, window, _| {
                let corners = Corners::all(CORNER);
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
        let project_note = loaded.view.note.as_deref().map(about).map(note);
        let list = column()
            .gap(AROUND)
            .children(self.effect_cards(cx))
            .children(self.last_change(open, cx))
            .children(self.offers(open, cx));
        let Some(area) = plan.areas.get(open.chosen()) else {
            return list.children(project_note);
        };
        let several = open.area().is_some_and(|a| a.several_colours);
        let several = several.then(|| warning(self.words.get("several-colours"), vec![]));
        let missing = self.missing_steps(area).map(note);
        let is_only = area.steps.len() == 1;
        let steps = area.steps.iter().enumerate().map(|(index, step)| {
            column()
                .gap(AROUND)
                .when(index > 0, |d| d.child(line()))
                .child(self.area_step(loaded, area, step, is_only, cx))
        });
        let steps: Vec<_> = steps.collect();
        let name = area.name.clone();
        let edit = bare_button(
            "edit-area",
            IconName::Pencil,
            self.words.get("edit-area"),
            cx,
        )
        .on_click(cx.listener(move |desk, _, window, cx| desk.outline(Some(&name), window, cx)));
        let title = row().gap(GROUP).child(large(area.name.clone()).flex_1());
        list.child(title.child(edit))
            .children(self.area_note(area, window, cx))
            .children(self.no_paints(cx))
            .children(several)
            .children(steps)
            .children(missing)
            .children(self.area_buttons(area, cx))
            .children(self.effect_recipes(loaded, cx))
            .children(project_note)
    }

    /// The note of the area, or the field to change it.
    fn area_note(&self, area: &AreaPlan, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        let words = &self.words;
        let text = Text::AreaNote(area.name.clone());
        let Some(draft) = self.state.draft(&text) else {
            let note = words.with("note", [("note", area.note.as_deref()?.into())]);
            let change = self.note_button("change-note", area, cx);
            return Some(group().child(normal(note)).child(row().child(change)));
        };
        let label = words.get("note-title");
        let field = tall_field("area-note", label.clone(), &self.area_note, window, cx);
        let save = button("save-area-note", IconName::Save, words.get("save"), cx)
            .on_click(cx.listener(move |desk, _, window, cx| desk.save_text(&text, window, cx)));
        let cancel = button("cancel-note", IconName::X, words.get("cancel"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.cancel_note(window, cx)));
        Some(
            group()
                .child(super::named(label, field))
                .children(self.draft_problem(draft))
                .child(buttons().child(save).child(cancel)),
        )
    }

    fn note_button(
        &self,
        key: &str,
        area: &AreaPlan,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let name = area.name.clone();
        button(NOTE_BUTTON, IconName::Pencil, self.words.get(key), cx)
            .on_click(cx.listener(move |desk, _, window, cx| desk.write_note(&name, window, cx)))
    }

    fn area_buttons(&self, area: &AreaPlan, cx: &mut Context<Self>) -> Option<Div> {
        let is_open = self.state.draft(&Text::AreaNote(area.name.clone()));
        let has_note = is_open.is_some() || area.note.is_some();
        let note = (!has_note).then(|| self.note_button("add-note", area, cx));
        note.map(|note| row().child(note))
    }

    /// Which steps were left out, because they would not show.
    fn missing_steps(&self, area: &AreaPlan) -> Option<String> {
        let words = &self.words;
        let missing: Vec<_> = area.not_visible.iter().map(|s| words.step(*s)).collect();
        let args = [("steps", words.list(&missing).into())];
        (!missing.is_empty()).then(|| words.with("steps-not-visible", args))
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
            quiet_button("undo", IconName::Undo2, self.words.get("undo"), cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.undo_change(window, cx)))
        });
        Some(done(text, undo.into_iter().collect()))
    }

    fn area_step(
        &self,
        loaded: &Loaded,
        area: &AreaPlan,
        step: &PlanStep,
        is_only: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let is_first = area.steps.first().is_some_and(|s| s.step == step.step);
        let how = self.words.how(step.step, is_first);
        let at = StepAt::area(&area.name, step.step);
        self.step(loaded, &at, step, how, is_only, cx)
    }

    /// A step of an area or an effect.
    pub(super) fn step(
        &self,
        loaded: &Loaded,
        own_at: &StepAt,
        step: &PlanStep,
        how: String,
        is_only: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let words = &self.words;
        let optional = step.optional.then(|| mark(words.get("optional")));
        let title = row()
            .gap(GROUP)
            .when(!is_only, |d| {
                d.child(heading(words.step(step.step)).flex_1())
            })
            .children(optional);

        let changes = &loaded.view.shelf_changes;
        let own = changes.iter().filter(|(at, _)| at == own_at);
        let is_used = |change: &ShelfChange| match change {
            ShelfChange::PaintBought(paint) => paints_of(step).any(|p| p.label() == paint.label()),
            _ => false,
        };
        let changes = own.map(|(_, change)| normal(words.shelf_change(change, is_used(change))));
        let alternatives = step.result.alternatives.len();
        let alternatives = small(words.count("alternatives", alternatives));

        column()
            .gap(INSIDE)
            .child(title)
            .child(note(how))
            .child(self.painted_with(own_at, step, is_only, cx))
            .children(changes)
            .child(alternatives)
    }

    /// The colour of a step, and what it is painted with. The colour leads to other ones.
    pub(super) fn painted_with(
        &self,
        at: &StepAt,
        step: &PlanStep,
        is_only: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let words = &self.words;
        let result = &step.result;
        let label = words.get("other-recipes");
        let label = if is_only {
            label
        } else {
            format!("{}. {label}", words.step(at.step))
        };
        let more = |colours: AnyElement| {
            self.square_of_step(at, label, colours, cx)
                .w(COLOUR_LARGE + (RING + RING_GAP + RING) * 2.0)
        };
        let one = |shown| colour(words, shown, COLOUR_LARGE, Surface::Panel).into_any_element();
        let beside = |colours, paints: Div| {
            let both = div().flex().items_start().gap(AROUND);
            both.child(more(colours)).child(paints.flex_1())
        };
        if let Wanted::Paint(paint) = &result.target.wanted {
            let about = group()
                .child(colours::paint(words, paint, None))
                .child(note(words.get("use-as-it-is")));
            return beside(one(step.planned_colour), about);
        }
        let helpful = result.suggested.as_ref().filter(|_| waits_for_paint(step));
        if let (Some(suggested), None) = (helpful, &result.recommended) {
            let about = group()
                .child(normal(words.get("to-buy")))
                .child(colours::paint(words, &suggested.paint, None));
            return beside(one(suggested.paint.lab()), about);
        }
        let Some(recipe) = &result.recommended else {
            let none = column().child(normal(words.get("no-recipe")));
            return beside(one(step.planned_colour), none);
        };
        let not_reached = self.not_reached(step, recipe);
        let (wanted, reason) = not_reached.unzip();
        let wanted = wanted.or(step.planned_colour);
        let shown = self.compared(recipe.predicted, wanted, Surface::Panel);
        let shown = shown.into_any_element();
        let mixed = beside(shown, self.mixed(recipe));
        group()
            .child(mixed)
            .children(reason.map(normal))
            .children(self.helpful(step))
    }

    /// What a mix is made of.
    pub(super) fn mixed(&self, recipe: &Recipe) -> Div {
        let lines = recipe.ingredients.iter();
        let lines = lines.map(|i| colours::paint(&self.words, &i.paint, Some(i.drops)));
        column().gap(AROUND).children(lines)
    }
}
