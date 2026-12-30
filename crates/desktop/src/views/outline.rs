//! An area is outlined in a picture, and gets its name and colour.

use gpui_kit::{AnyElement, Context, Div, Window, div, prelude::*};
use paint_core::{
    advice::Wanted,
    colour::{Lab, delta_e},
    plan::{AreaPlan, Step, Surface},
    project::ProjectPicture,
};

use super::{beside, column, project::NARROW, row, told, warning};
use crate::{
    ADD_PICTURE, CANVAS, Desk, Shown,
    drawing::{Drawing, paint_corners, paint_mark, paint_outline},
    icons::IconName,
    look,
    outlining::Files,
    state::{AreaColour, Choosing, OutlineProblem, Outlining, SAME_COLOUR, Tool},
    words::Told,
    work::PictureSize,
};

impl Desk {
    pub(crate) fn outline_page(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(own) = self.state.outlining() else {
            return div().into_any_element();
        };
        // The picture needs the height of a narrow window.
        let is_narrow = f32::from(window.viewport_size().width) < NARROW;
        let shades = (!own.is_pointing()).then(|| self.shades(cx));
        let (beside_picture, in_panel) = if is_narrow {
            (None, shades.map(|s| s.px_4().pb_4()))
        } else {
            (shades, None)
        };
        let picture = column()
            .gap_3()
            .p_4()
            .child(self.canvas(Some(own), window, cx))
            .child(self.canvas_pictures(cx))
            .children(beside_picture);
        let panel = match &own.choosing {
            None => self.outline_panel(own, window, cx),
            Some(choosing) => self.colour_panel(own, choosing, window, cx),
        };
        let panel = panel.children(in_panel);
        let panel = look::scroller("outlining", &self.outline_panel, panel);
        beside(picture, panel, window).into_any_element()
    }

    /// The shown picture. Without an area, a colour is pointed at in it.
    pub(super) fn canvas(
        &self,
        own: Option<&Outlining>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let words = &self.words;
        let middle = |content: AnyElement| {
            let space = div().flex_1().min_h_0().w_full();
            space.flex().items_center().justify_center().child(content)
        };
        let Some(picture) = self.outline_picture() else {
            let open = self.state.open.as_ref();
            let text = if open.is_some_and(|o| !o.pictures().is_empty()) {
                "only-model-pictures"
            } else {
                "no-picture-yet"
            };
            return middle(look::dim(words.get(text)).into_any_element());
        };
        let key = (picture.id.clone(), PictureSize::Large);
        let image = match self.shown_drawn(picture).unwrap_or(self.pictures.get(&key)) {
            Some(Shown::Ready(image)) => image.clone(),
            Some(Shown::Failed(problem)) => {
                let problem = told(words.picture_problem(problem));
                return middle(problem.into_any_element());
            }
            _ => return middle(look::dim(words.get("loading")).into_any_element()),
        };
        let tool = own.filter(|o| !o.is_pointing()).map(|o| o.tool);
        let sheet = own.filter(|o| o.picture == picture.id);
        let sheet = sheet.and_then(Outlining::sheet);
        let outlines = sheet.map(|s| s.outlines.clone()).unwrap_or_default();
        let corners = sheet.map(|s| s.corners.clone()).unwrap_or_default();
        let pending = sheet.map(|s| s.pending.clone()).unwrap_or_default();
        let args = [("picture", picture.label.as_str().into())];
        let label = match tool {
            None => words.with("canvas-point", args),
            Some(Tool::Draw) => words.with("canvas-draw", args),
            Some(Tool::Add | Tool::TakeAway) => words.with("canvas-brush", args),
        };
        let brushes = tool.is_some_and(|t| t != Tool::Draw);
        let drawing = Drawing {
            id: CANVAS,
            label,
            image,
            overlay: Box::new(move |bounds, window| {
                for outline in &outlines {
                    paint_outline(outline, bounds, window);
                }
                for (_, mark) in &pending {
                    paint_mark(mark, bounds, window);
                }
                paint_corners(&corners, bounds, window);
            }),
            on_press: |desk, (at, press), window, cx| desk.press_canvas(at, press, window, cx),
            on_stroke: brushes.then_some((tool == Some(Tool::Add), |desk, points, _, cx| {
                desk.mark_picture(points, cx);
            })),
            on_key: Some(|desk, key, _, cx| {
                let tool = match key.as_str() {
                    "a" => Tool::Add,
                    "t" => Tool::TakeAway,
                    "d" => Tool::Draw,
                    _ => return,
                };
                desk.choose_tool(tool, cx);
            }),
        };
        self.drawing(drawing, window, cx).flex_1()
    }

    pub(super) fn canvas_pictures(&self, cx: &mut Context<Self>) -> Div {
        let shown = self.outline_picture().map(|p| p.id.as_str());
        let open = self.state.open.as_ref();
        let pictures = open.map(|o| o.pictures()).unwrap_or_default();
        let own = self.state.outlining();
        let is_outlining = own.is_some_and(|o| !o.is_pointing());
        // A colour is not in a picture of a model.
        let offered = pictures.iter();
        let offered = offered.filter(|p| is_outlining || p.model.is_none());
        let buttons = offered.map(|picture| {
            let id = picture.id.clone();
            let is_current = shown == Some(picture.id.as_str());
            let key = format!("picture-{}", picture.label);
            look::choice(key, picture.label.clone(), is_current, cx)
                .on_click(cx.listener(move |desk, _, _, cx| desk.show_picture(&id, cx)))
        });
        let buttons: Vec<_> = buttons.collect();
        let add = look::icon_button(
            ADD_PICTURE,
            IconName::Plus,
            self.words.get("add-picture"),
            cx,
        )
        .on_click(cx.listener(|desk, _, window, cx| desk.choose_files(Files::Open, window, cx)));
        row()
            .flex_none()
            .w_full()
            .flex_wrap()
            .justify_center()
            .gap_2()
            .children((!buttons.is_empty()).then(|| {
                look::named_choices(self.words.get("picture-choice"), buttons).justify_center()
            }))
            .child(add)
            .children(is_outlining.then(|| self.model_button(cx)))
    }

    fn outline_problem(&self, own: &Outlining) -> Option<Div> {
        let words = &self.words;
        let text: Told = match own.problem.as_ref()? {
            OutlineProblem::NothingOutlined => words.get("nothing-outlined").into(),
            OutlineProblem::NoColour => words.get("model-no-colour").into(),
            OutlineProblem::Data(error) => words.data_error(error),
            OutlineProblem::File(problem) => self.file_told(problem),
            OutlineProblem::Point(detail) => Told {
                text: words.get("colour-not-read"),
                detail: Some(detail.clone()),
            },
        };
        Some(warning(told(text)))
    }

    fn outline_panel(&self, own: &Outlining, window: &Window, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let is_new = own.opened.is_none();
        let title = match &own.opened {
            Some(opened) => opened.area.name().to_owned(),
            None => words.get("new-area"),
        };
        let open = self.state.open.as_ref();
        let last = open.and_then(|open| self.last_change(open, cx));
        let panel = column().gap_5().p_4().children(last);
        let title = look::title(title).flex_1();
        if own.saving.is_some() || own.wants_save {
            let working = look::text(words.get("working-out"));
            return panel.child(title).child(working);
        }
        let label = words.get("area-name-field");
        let field = look::field("area-name", label.clone(), &self.area_name, window, cx);
        let name = column()
            .gap_1()
            .child(look::text(label))
            .child(field)
            .children(own.name_problem.map(|p| self.name_problem(p)));
        let needs_colour = own.needs_colour(self.open_pictures());
        let save = (!needs_colour).then(|| {
            let save = words.get(if is_new { "show-recipes" } else { "save" });
            look::main_button("save-area", IconName::Save, save, cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.save_area(window, cx)))
        });
        let top = row().flex_wrap().gap_2().child(title).children(save);
        panel
            .child(top)
            .child(self.area_colour(own, cx))
            .child(self.tools(own, cx))
            .children(self.outline_problem(own))
            .child(name)
            .children((!is_new).then(|| self.surface(own, cx)))
            .children((!is_new && !self.is_special(own)).then(|| self.colours(own, cx)))
            .children(self.no_paints(cx))
            .children((!is_new).then(|| {
                let remove =
                    look::icon_button("remove-area", IconName::Trash, words.get("remove-area"), cx)
                        .on_click(cx.listener(|desk, _, _, cx| desk.remove_area(cx)));
                row().pt_4().child(remove)
            }))
    }

    fn surface(&self, own: &Outlining, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let choices = [("flat", Surface::Flat), ("textured", Surface::Textured)];
        let choices = choices.map(|(key, surface)| {
            let is_chosen = own.surface == Some(surface);
            look::choice(key, words.get(key), is_chosen, cx).on_click(cx.listener(
                move |desk, _, _, cx| {
                    desk.sketch(cx, |own| {
                        own.surface = (!is_chosen).then_some(surface);
                        None
                    });
                },
            ))
        });
        column()
            .gap_2()
            .child(look::text(words.get("surface")))
            .child(row().child(look::choices(words.get("surface"), choices)))
    }

    /// Whether the area is painted with one paint that cannot be mixed.
    fn is_special(&self, own: &Outlining) -> bool {
        match &own.colour {
            AreaColour::Paint(id) => self.state.paint(id).is_some_and(|p| !p.mixable),
            AreaColour::Saved => {
                let area = own.opened.as_ref().map(|o| o.area.name());
                let plan = area.and_then(|a| self.plan_of(a));
                let mut steps = plan.into_iter().flat_map(|a| &a.steps);
                steps.any(|s| matches!(&s.result.target.wanted, Wanted::Paint(p) if !p.mixable))
            }
            _ => false,
        }
    }

    /// How many colours the area is painted with.
    fn colours(&self, own: &Outlining, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let choices = [
            ("colours-auto", None),
            ("colours-one", Some(vec![Step::Base])),
            ("colours-three", Some(Step::ALL.to_vec())),
        ];
        let choices = choices.map(|(key, steps)| {
            look::choice(key, words.get(key), own.steps == steps, cx).on_click(cx.listener(
                move |desk, _, _, cx| {
                    desk.sketch(cx, |own| {
                        own.steps.clone_from(&steps);
                        None
                    });
                },
            ))
        });
        column()
            .gap_2()
            .child(look::text(words.get("colours")))
            .child(row().child(look::choices(words.get("colours"), choices)))
    }

    /// Without paints there are no recipes.
    pub(super) fn no_paints(&self, cx: &mut Context<Self>) -> Option<Div> {
        let is_read = matches!(self.state.shelf.paints, Some(Ok(_)));
        (is_read && !self.state.has_paints()).then(|| {
            let to_shelf = look::icon_button(
                "to-shelf",
                IconName::Palette,
                self.words.get("to-shelf"),
                cx,
            )
            .on_click(cx.listener(|desk, _, window, cx| desk.open_shelf(window, cx)));
            let text = look::text(self.words.get("empty-shelf-recipes"));
            warning(column().gap_2().child(text).child(row().child(to_shelf)))
        })
    }

    fn tools(&self, own: &Outlining, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let (how, tools) = (
            match own.tool {
                Tool::Add => "outline-how",
                Tool::TakeAway => "take-away-how",
                Tool::Draw => "draw-how",
            },
            [
                ("tool-add", Tool::Add),
                ("tool-take-away", Tool::TakeAway),
                ("tool-draw", Tool::Draw),
            ],
        );
        let tools = tools.map(|(key, tool)| {
            look::choice(key, words.get(key), own.tool == tool, cx)
                .on_click(cx.listener(move |desk, _, _, cx| desk.choose_tool(tool, cx)))
        });
        let sheet = own.sheet();
        let undo = sheet.is_some_and(|s| s.can_undo()).then(|| {
            look::icon_button("undo-mark", IconName::Undo2, words.get("undo"), cx)
                .on_click(cx.listener(|desk, _, _, cx| desk.undo_mark(cx)))
        });
        let close = own.can_close().then(|| {
            look::icon_button("close-shape", IconName::Check, words.get("close-shape"), cx)
                .on_click(cx.listener(|desk, _, _, cx| desk.close_shape(cx)))
        });
        let failed = sheet.and_then(|s| s.opened.as_ref()?.as_ref().err());
        let failed = failed.map(|p| warning(told(words.picture_problem(p))));
        column()
            .gap_3()
            .child(look::text(words.get(how)))
            .child(look::named_choices(words.get("tool"), tools))
            .child(row().flex_wrap().gap_2().children(undo).children(close))
            .children(failed)
    }

    fn open_pictures(&self) -> &[ProjectPicture] {
        let open = self.state.open.as_ref();
        open.map(|o| o.pictures()).unwrap_or_default()
    }

    /// What an area is painted with, and its colour.
    fn colour_of_plan(&self, area: &str) -> Div {
        let words = &self.words;
        let plan = self.plan_of(area);
        let mut steps = plan.into_iter().flat_map(|a| &a.steps);
        let base = steps.find(|s| s.step == Step::Base);
        let paints = base.and_then(|s| match &s.result.target.wanted {
            Wanted::Paint(paint) => Some(look::paint_line(words, paint, None)),
            Wanted::Colour(_) => {
                let recipe = s.result.recommended.as_ref();
                recipe.map(|recipe| look::paints(words, recipe))
            }
        });
        self.coloured(plan.and_then(AreaPlan::base_colour), paints)
    }

    fn coloured(&self, colour: Option<Lab>, about: Option<Div>) -> Div {
        let sample = look::sample(&self.words, colour, look::SAMPLE_BIG);
        let about = about.map(|about| about.flex_1());
        div().flex().gap_4().child(sample).children(about)
    }

    fn area_colour(&self, own: &Outlining, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let pictures = self.open_pictures();
        let now = match &own.colour {
            AreaColour::Outlined if own.needs_colour(pictures) => {
                column().child(look::text(words.get("choose-a-colour")))
            }
            AreaColour::Outlined => column().child(look::dim(words.get("colour-outlined"))),
            AreaColour::Saved => {
                let area = own.opened.as_ref().map(|o| o.area.name());
                self.colour_of_plan(area.unwrap_or_default())
            }
            AreaColour::Same(area) => self.colour_of_plan(area),
            AreaColour::Point(point) => match point.colour {
                Some(colour) => self.coloured(Some(colour), None),
                None => column().child(look::dim(words.get("measuring"))),
            },
            AreaColour::Paint(id) => match self.state.paint(id) {
                Some(paint) => {
                    self.coloured(paint.lab(), Some(look::paint_line(words, paint, None)))
                }
                None => column(),
            },
            AreaColour::Mix(parts, colour) => {
                let known = parts.iter();
                let known = known.filter_map(|p| Some((self.state.paint(&p.paint)?, p.drops)));
                let lines = known.map(|(paint, drops)| look::paint_line(words, paint, Some(drops)));
                self.coloured(Some(*colour), Some(column().gap_4().children(lines)))
            }
        };
        let shown = own.picture.clone();
        let button = |id: &'static str, icon, cx: &mut Context<Self>| {
            look::icon_button(id, icon, words.get(id), cx)
        };
        let paint =
            button("colour-from-paint", IconName::Palette, cx).on_click(cx.listener(
                |desk, _, window, cx| desk.choose_colour(Some(Choosing::Paint), window, cx),
            ));
        let mix = button("colour-from-mix", IconName::Plus, cx).on_click(
            cx.listener(|desk, _, window, cx| desk.choose_colour(Some(Choosing::Mix), window, cx)),
        );
        let point = button("colour-from-picture", IconName::Pipette, cx).on_click(cx.listener(
            move |desk, _, window, cx| {
                let start = desk.colour_picture(Some(&shown)).unwrap_or_default();
                desk.choose_colour(Some(Choosing::Point(start)), window, cx);
            },
        ));
        let is_outlined = own.colour == AreaColour::Outlined || own.is_in_model(pictures);
        let outlined = (!is_outlined).then(|| {
            look::icon_button(
                "colour-from-outline",
                IconName::Image,
                words.get("colour-from-outline"),
                cx,
            )
            .on_click(cx.listener(|desk, _, _, cx| desk.take_outlined_colour(cx)))
        });
        column()
            .gap_3()
            .child(look::text(words.get("area-colour")))
            .child(now)
            .children(self.recoloured(own, cx))
            .children(self.used_colours(own, cx))
            .child(
                row()
                    .flex_wrap()
                    .gap_2()
                    .child(paint)
                    .child(mix)
                    .child(point)
                    .children(outlined),
            )
    }

    /// Whether other areas with the same colour change too.
    fn recoloured(&self, own: &Outlining, cx: &mut Context<Self>) -> Option<Div> {
        let area = own.opened.as_ref().filter(|_| own.is_recoloured())?;
        let count = self.state.alike(area.area.name()).len();
        let choices = [("recolour-all", false), ("recolour-one", true)];
        let choices = choices.map(|(key, is_only_here)| {
            let label = self.words.count(key, count + 1);
            look::choice(key, label, own.is_only_here == is_only_here, cx).on_click(
                cx.listener(move |desk, _, _, cx| desk.recolour_only_here(is_only_here, cx)),
            )
        });
        let label = self.words.get("recolour");
        (count > 0).then(|| row().child(look::named_choices(label, choices)))
    }

    /// The colours of the project, to use one again.
    fn used_colours(&self, own: &Outlining, cx: &mut Context<Self>) -> Option<Div> {
        let mut used: Vec<(&str, Lab)> = Vec::new();
        for plan in self.plans() {
            if let Some(colour) = plan.base_colour()
                && used.iter().all(|(_, c)| delta_e(*c, colour) >= SAME_COLOUR)
            {
                used.push((&plan.name, colour));
            }
        }
        let words = &self.words;
        let squares = used.iter().map(|(area, colour)| {
            let label = words.with("colour-of", [("area", (*area).into())]);
            let is_chosen = matches!(&own.colour, AreaColour::Same(own) if own == area);
            let area = (*area).to_owned();
            look::control(format!("colour-of-{area}"), label, cx)
                .aria_selected(is_chosen)
                .flex_none()
                .child(look::sample(words, Some(*colour), look::SAMPLE_USED))
                .on_click(cx.listener(move |desk, _, window, cx| {
                    desk.take_colour_of(&area, window, cx);
                }))
        });
        let squares: Vec<_> = squares.collect();
        (!squares.is_empty()).then(|| {
            column()
                .gap_1()
                .child(look::dim(words.get("used-colours")))
                .child(div().flex().flex_wrap().gap_1().children(squares))
        })
    }

    /// The mix for the area. Its colour is on the miniature at once.
    fn area_mixing(&self, own: &Outlining, window: &Window, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let panel = column().gap_5().p_4();
        let Some(mixing) = &own.mixing else {
            return panel;
        };
        let mix = self.area_mix(own);
        let take = mix.as_ref().filter(|_| !mixing.is_choosing).map(|_| {
            look::main_button("use-mix", IconName::Check, words.get("use-mix"), cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.use_mix(window, cx)))
        });
        let has_own_cancel = mixing.is_choosing && !mixing.parts.is_empty();
        let cancel = (!has_own_cancel).then(|| {
            look::button("cancel", words.get("cancel"), cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.choose_colour(None, window, cx)))
        });
        let sample = mix.as_ref().map(|m| {
            column()
                .gap_1()
                .child(look::sample(words, Some(m.predicted), look::SAMPLE_BIG))
                .child(look::text(words.get("your-mix")))
        });
        let buttons = row().flex_wrap().gap_2().children(take).children(cancel);
        panel
            .child(look::title(words.get("colour-from-mix")))
            .children(sample)
            .child(buttons)
            .child(self.mix_parts(mixing, mix.as_ref(), window, cx).p_0())
    }

    fn colour_panel(
        &self,
        own: &Outlining,
        choosing: &Choosing,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let words = &self.words;
        let cancel = look::button("cancel", words.get("cancel"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.choose_colour(None, window, cx)));
        let panel = column().gap_5().p_4();
        let problem = self.outline_problem(own);
        match choosing {
            Choosing::Point(_) => panel
                .child(look::title(words.get("point-title")))
                .children(
                    self.outline_picture()
                        .map(|_| look::text(words.get("point-how"))),
                )
                .children(problem)
                .child(row().child(cancel)),
            Choosing::Paint => panel
                .child(look::title(words.get("colour-from-paint")))
                .children(problem)
                .child(row().child(cancel))
                .child(self.paint_chooser(window, cx)),
            Choosing::Mix => self.area_mixing(own, window, cx),
        }
    }
}
