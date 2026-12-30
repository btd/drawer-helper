//! An area is outlined in a picture, and gets its name and colour.

use gpui_kit::{AnyElement, Context, Div, Window, div, prelude::*};
use paint_core::{
    advice::Wanted,
    plan::{Step, Surface},
    project::ProjectPicture,
};

use super::{beside, column, row, told, warning};
use crate::{
    ADD_PICTURE, CANVAS, Desk, Shown,
    correcting::{KEEP_AREA, REMOVE_AREA},
    drawing::{Drawing, paint_corners, paint_mark, paint_outline},
    icons::IconName,
    look,
    outlining::Files,
    state::{AreaColour, Choosing, OutlineProblem, Outlining, Tool},
    words::Told,
    work::PictureSize,
};

impl Desk {
    pub(crate) fn outline_page(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(own) = self.state.outlining() else {
            return div().into_any_element();
        };
        let picture = column()
            .gap_3()
            .p_4()
            .child(self.canvas(Some(own), window, cx))
            .child(self.canvas_pictures(cx))
            .children(own.choosing.is_none().then(|| self.shades(cx)));
        let panel = match &own.choosing {
            None => self.outline_panel(own, window, cx),
            Some(choosing) => self.colour_panel(own, choosing, window, cx),
        };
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
        let image = match self.shown_grey().unwrap_or(self.pictures.get(&key)) {
            Some(Shown::Ready(image)) => image.clone(),
            Some(Shown::Failed(problem)) => {
                let problem = told(words.picture_problem(problem));
                return middle(problem.into_any_element());
            }
            _ => return middle(look::dim(words.get("loading")).into_any_element()),
        };
        let tool = own.filter(|o| o.choosing.is_none()).map(|o| o.tool);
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
        let is_outlining = own.is_some_and(|o| o.choosing.is_none());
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
        let panel = panel.child(look::title(title));
        if own.saving.is_some() || own.wants_save {
            return panel.child(look::text(words.get("working-out")));
        }
        if own.asks_removal {
            return panel.child(self.removal(own, cx));
        }
        let label = words.get("name");
        let field = look::field("area-name", label.clone(), &self.area_name, window, cx);
        let name = column()
            .gap_1()
            .child(look::text(label))
            .child(field)
            .children(own.name_problem.map(|p| self.name_problem(p)));
        let needs_colour = own.needs_colour(self.open_pictures());
        let save = if needs_colour {
            self.colour_needed(own, cx)
        } else {
            let save = words.get(if is_new { "show-recipes" } else { "save" });
            let save = look::main_button("save-area", save, cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.save_area(window, cx)));
            row().child(save)
        };
        panel
            .child(self.tools(own, cx))
            .children(self.outline_problem(own))
            .child(name)
            .children((!needs_colour).then(|| self.area_colour(own, cx)))
            .children((!is_new).then(|| self.surface(own, cx)))
            .children((!is_new && !self.is_special(own)).then(|| self.colours(own, cx)))
            .children(self.no_paints(cx))
            .child(save)
            .children((!is_new).then(|| {
                let remove =
                    look::icon_button(REMOVE_AREA, IconName::Trash, words.get("remove-area"), cx)
                        .on_click(
                            cx.listener(|desk, _, window, cx| desk.remove_area(false, window, cx)),
                        );
                row().pt_4().child(remove)
            }))
    }

    /// Asks before done steps are lost.
    fn removal(&self, own: &Outlining, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let area = own.opened.as_ref().map_or("", |o| o.area.name());
        let steps = own.done().into_iter().map(|s| words.step(s));
        let steps = words.list(&steps.collect::<Vec<_>>());
        let args = [("area", area.into()), ("steps", steps.into())];
        let remove = look::icon_button(
            "remove-anyway",
            IconName::Trash,
            words.get("remove-place"),
            cx,
        )
        .on_click(cx.listener(|desk, _, window, cx| desk.remove_area(true, window, cx)));
        let keep = look::button(KEEP_AREA, words.get("keep-it"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.keep_area(window, cx)));
        warning(
            column()
                .gap_3()
                .child(look::text(words.with("remove-area-asks", args)))
                .child(row().gap_2().child(remove).child(keep)),
        )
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
                let loaded = self.state.open.as_ref().and_then(|o| o.loaded.as_ref());
                let mut areas = loaded.into_iter().flat_map(|l| &l.view.plan.areas);
                let area = areas.find(|a| Some(a.name.as_str()) == area);
                let mut steps = area.into_iter().flat_map(|a| &a.steps);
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
            look::button("close-shape", words.get("close-shape"), cx)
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

    fn colour_buttons(
        &self,
        own: &Outlining,
        [picture, paint]: [String; 2],
        cx: &mut Context<Self>,
    ) -> [AnyElement; 2] {
        let shown = own.picture.clone();
        let picture = look::icon_button("colour-from-picture", IconName::Pipette, picture, cx)
            .on_click(cx.listener(move |desk, _, window, cx| {
                let start = desk.colour_picture(Some(&shown)).unwrap_or_default();
                desk.choose_colour(Some(Choosing::Point(start)), window, cx);
            }));
        let paint = look::icon_button("colour-from-paint", IconName::Palette, paint, cx).on_click(
            cx.listener(|desk, _, window, cx| {
                desk.choose_colour(Some(Choosing::Paint), window, cx);
            }),
        );
        [picture.into_any_element(), paint.into_any_element()]
    }

    /// Stands where the recipes are asked for, until there is a colour.
    fn colour_needed(&self, own: &Outlining, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let names = [words.get("from-other-picture"), words.get("from-a-paint")];
        let buttons = self.colour_buttons(own, names, cx);
        column()
            .gap_2()
            .child(look::text(words.get("choose-a-colour")))
            .child(row().flex_wrap().gap_2().children(buttons))
    }

    fn area_colour(&self, own: &Outlining, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let sample = |colour| look::sample(words, colour, look::SAMPLE_SMALL);
        let now = match &own.colour {
            AreaColour::Outlined => column().child(look::dim(words.get("colour-outlined"))),
            AreaColour::Saved => {
                let area = own.opened.as_ref().map(|o| o.area.name());
                let loaded = self.state.open.as_ref().and_then(|o| o.loaded.as_ref());
                let mut areas = loaded.into_iter().flat_map(|l| &l.view.plan.areas);
                let steps = areas.find(|a| Some(a.name.as_str()) == area);
                let mut steps = steps.into_iter().flat_map(|a| &a.steps);
                let base = steps.find(|s| s.step == Step::Base);
                column().child(sample(base.and_then(|s| s.original_colour)))
            }
            AreaColour::Point(point) => match point.colour {
                Some(colour) => column().child(sample(Some(colour))),
                None => column().child(look::dim(words.get("measuring"))),
            },
            AreaColour::Paint(id) => match self.state.paint(id) {
                Some(paint) => column().child(
                    div()
                        .flex()
                        .gap_3()
                        .child(sample(paint.lab()))
                        .child(look::paint_line(words, paint, None).flex_1()),
                ),
                None => column(),
            },
        };
        let [point, paint] = self.colour_buttons(
            own,
            [
                words.get("colour-from-picture"),
                words.get("colour-from-paint"),
            ],
            cx,
        );
        let is_in_model = own.is_in_model(self.open_pictures());
        let outlined = (own.colour != AreaColour::Outlined && !is_in_model).then(|| {
            look::button("colour-from-outline", words.get("colour-from-outline"), cx)
                .on_click(cx.listener(|desk, _, _, cx| desk.take_outlined_colour(cx)))
        });
        column()
            .gap_2()
            .child(look::text(words.get("area-colour")))
            .child(now)
            .child(
                row()
                    .flex_wrap()
                    .gap_2()
                    .child(point)
                    .child(paint)
                    .children(outlined),
            )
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
        }
    }
}
