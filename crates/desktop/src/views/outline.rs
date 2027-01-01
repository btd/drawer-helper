//! An area is outlined in a picture, and gets its name and colour.

use gpui_kit::{AnyElement, Context, Div, SharedString, Window, div, prelude::*};
use paint_core::{
    advice::Wanted,
    colour::{Lab, delta_e},
    highlights::{Reason, Suggestion},
    outline::Mark,
    plan::{AreaPlan, Step},
    project::ProjectPicture,
    shows::Spread,
};

use super::{beside, buttons, column, group, in_the_middle, named, row, told, warning};
use crate::{
    CANVAS, Desk, Shown,
    drawing::{
        BRUSH, Brush, Drawing, EFFECT_BRUSH, Tools, paint_corners, paint_mark, paint_outline,
    },
    icons::IconName,
    look::{
        colours::{self, Picture, Room, colour, colour_button, tick_card, with_button},
        elements::{
            bar, button, card_button, choice, choices, field, heading, main_button, named_choices,
            normal, note, panel_heading, picture_panel, quiet_button, scrolled_panel,
        },
        foundation::*,
    },
    state::{AreaColour, Brushing, Choosing, Mixing, OutlineProblem, Outlining, SAME_COLOUR, Tool},
    words::Told,
    work::PictureSize,
};

/// What the mouse does in the picture.
#[derive(Clone, Copy)]
pub(super) enum Hand<'a> {
    /// Points at a colour.
    Point,
    Outline(&'a Outlining),
    Brush(&'a Brushing),
}

/// A colour that is being chosen for an area or an effect.
#[derive(Clone, Copy)]
pub(super) struct Chooser<'a> {
    pub choosing: &'a Choosing,
    pub mixing: Option<&'a Mixing>,
    pub problem: Option<&'a OutlineProblem>,
}

impl Desk {
    pub(crate) fn outline_page(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(own) = self.state.outlining() else {
            return div().into_any_element();
        };
        let shades = (!own.is_pointing()).then(|| self.named_shades(cx));
        let picture = group()
            .child(self.canvas(Hand::Outline(own), window, cx))
            .child(self.canvas_pictures(cx));
        let panel = match &own.choosing {
            None => self.outline_panel(own, window, cx),
            Some(choosing) => {
                let chooser = Chooser {
                    choosing,
                    mixing: own.mixing.as_ref(),
                    problem: own.problem.as_ref(),
                };
                self.colour_panel(chooser, window, cx)
            }
        };
        let panel = panel.children(shades);
        let panel = scrolled_panel("outlining", &self.outline_panel, panel);
        beside(picture, panel, window).into_any_element()
    }

    /// The shown picture.
    pub(super) fn canvas(&self, hand: Hand, window: &Window, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let hand = match hand {
            Hand::Outline(own) if own.is_pointing() => Hand::Point,
            Hand::Brush(own) if own.is_pointing() => Hand::Point,
            hand => hand,
        };
        let highlight = match hand {
            Hand::Outline(own) => self.brushed_highlight(own),
            _ => None,
        };
        let tools = match hand {
            Hand::Outline(own) if own.saving.is_none() && !own.wants_save => self.tools(own, cx),
            Hand::Brush(own) if own.saving.is_none() => {
                self.brush_tools(own.erases, own.can_undo(), cx)
            }
            _ => Tools::default(),
        };
        let room = &self.view.room;
        let instead = |content: AnyElement, tools: Tools| {
            let bar = tools
                .choices
                .map(|c| room.under(bar(Some(c), tools.buttons)));
            let space = picture_panel().flex_1().child(in_the_middle(content));
            space.children(bar)
        };
        let Some(picture) = self.outline_picture() else {
            let open = self.state.open.as_ref();
            let text = if open.is_some_and(|o| !o.pictures().is_empty()) {
                "only-model-pictures"
            } else {
                "no-picture-yet"
            };
            let text = note(words.get(text)).into_any_element();
            return instead(text, Tools::default());
        };
        let key = (picture.id.clone(), PictureSize::Large);
        let image = match self.shown_drawn(picture).unwrap_or(self.pictures.get(&key)) {
            Some(Shown::Ready(image)) => image.clone(),
            Some(Shown::Failed(problem)) => {
                let problem = told(words.picture_problem(problem));
                return instead(problem.p(AROUND).into_any_element(), tools);
            }
            _ => return instead(note(words.get("loading")).into_any_element(), tools),
        };
        let sheet = match hand {
            Hand::Outline(own) if own.picture == picture.id => own.sheet(),
            _ => None,
        };
        let outlines = sheet.map(|s| s.outlines.clone()).unwrap_or_default();
        let corners = sheet.map(|s| s.corners.clone()).unwrap_or_default();
        let marks: Vec<Mark> = match (hand, highlight) {
            (Hand::Brush(own), _) => self.strokes_to_come(own),
            (Hand::Outline(own), Some(step)) => self.strokes_over(own, step),
            _ => {
                let pending = sheet.map(|s| s.pending.as_slice()).unwrap_or_default();
                pending.iter().map(|(_, mark)| mark.clone()).collect()
            }
        };
        let args = [("picture", picture.label.as_str().into())];
        let (label, brush) = match hand {
            Hand::Point => ("canvas-point", None),
            Hand::Outline(own) if highlight.is_some() => {
                let brush = Brush {
                    width: BRUSH,
                    adds: !own.erases,
                    on_stroke: |desk, points, _, cx| desk.brush_over(&points, cx),
                };
                ("canvas-effect", Some(brush))
            }
            Hand::Outline(own) if own.tool == Tool::Draw => ("canvas-draw", None),
            Hand::Outline(own) => {
                let brush = Brush {
                    width: BRUSH,
                    adds: own.tool == Tool::Add,
                    on_stroke: |desk, points, _, cx| desk.mark_picture(points, cx),
                };
                ("canvas-brush", Some(brush))
            }
            Hand::Brush(own) => {
                let brush = Brush {
                    width: EFFECT_BRUSH,
                    adds: !own.erases,
                    on_stroke: |desk, points, _, cx| desk.brush_stroke(&points, cx),
                };
                ("canvas-effect", Some(brush))
            }
        };
        let label = words.with(label, args);
        let drawing = Drawing {
            id: CANVAS,
            label,
            image,
            overlay: Box::new(move |bounds, window| {
                for outline in &outlines {
                    paint_outline(outline, bounds, window);
                }
                for mark in &marks {
                    paint_mark(mark, bounds, window);
                }
                paint_corners(&corners, bounds, window);
            }),
            on_press: |desk, (at, press), window, cx| desk.press_canvas(at, press, window, cx),
            brush,
            on_key: Some(|desk, key, _, cx| {
                let own = desk.state.outlining();
                let is_over = own.is_some_and(|own| desk.brushed_highlight(own).is_some());
                if is_over || desk.state.brushing().is_some() {
                    match key.as_str() {
                        "b" => desk.erase(false, cx),
                        "e" => desk.erase(true, cx),
                        _ => {}
                    }
                    return;
                }
                let tool = match key.as_str() {
                    "a" => Tool::Add,
                    "t" => Tool::TakeAway,
                    "d" => Tool::Draw,
                    _ => return,
                };
                desk.choose_tool(tool, cx);
            }),
            tools,
        };
        self.drawing(drawing, window, cx).flex_1()
    }

    pub(super) fn canvas_pictures(&self, cx: &mut Context<Self>) -> Div {
        let shown = self.outline_picture().map(|p| p.id.as_str());
        let open = self.state.open.as_ref();
        let pictures = open.map(|o| o.pictures()).unwrap_or_default();
        let is_outlining = self.state.outlining().is_some_and(|o| !o.is_pointing());
        let is_brushing = self.state.brushing().is_some_and(|o| !o.is_pointing());
        let is_working = is_outlining || is_brushing;
        // A colour is not in a picture of a model.
        let offered = pictures.iter();
        let offered = offered.filter(|p| is_working || p.model.is_none());
        let previews = offered.map(|picture| {
            let id = picture.id.clone();
            self.preview_of(picture, shown, cx)
                .on_click(cx.listener(move |desk, _, _, cx| desk.show_picture(&id, cx)))
        });
        let previews: Vec<_> = previews.collect();
        let previews = self.previews(previews, cx).flex_1();
        let model = is_working.then(|| div().flex_none().child(self.model_button(cx)));
        row()
            .flex_none()
            .gap(AROUND)
            .child(previews)
            .children(model)
    }

    pub(super) fn outline_problem(&self, problem: Option<&OutlineProblem>) -> Option<Div> {
        let words = &self.words;
        let text: Told = match problem? {
            OutlineProblem::NothingOutlined => words.get("nothing-outlined").into(),
            OutlineProblem::NoColour => words.get("model-no-colour").into(),
            OutlineProblem::Data(error) => words.data_error(error),
            OutlineProblem::File(problem) => self.file_told(problem),
            OutlineProblem::Point(detail) => Told {
                text: words.get("colour-not-read"),
                detail: Some(detail.clone()),
            },
        };
        Some(warning(text, vec![]))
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
        let panel = column().gap(AROUND).children(last);
        if own.saving.is_some() || own.wants_save {
            let working = normal(words.get("working-out"));
            return panel.child(heading(title)).child(working);
        }
        let label = words.get("area-name-field");
        let field = field(
            "area-name",
            label.clone(),
            IconName::Pencil,
            &self.area_name,
            window,
            cx,
        );
        let name = group()
            .child(named(label, field))
            .children(own.name_problem.map(|p| self.name_problem(p)));
        let needs_colour = own.needs_colour(self.open_pictures());
        let save = (!needs_colour).then(|| {
            let save = words.get(if is_new { "show-recipes" } else { "save" });
            main_button("save-area", IconName::Save, save, cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.save_area(window, cx)))
        });
        let top = panel_heading(title, save.into_iter().collect());
        panel
            .child(top)
            .child(self.area_colour(own, cx))
            .child(self.tool_how(own))
            .children(self.outline_problem(own.problem.as_ref()))
            .child(self.highlight(own, cx))
            .child(name)
            .children(self.no_paints(cx))
            .children((!is_new).then(|| {
                let remove = button("remove-area", IconName::Trash, words.get("remove-area"), cx)
                    .on_click(cx.listener(|desk, _, _, cx| desk.remove_area(cx)));
                row().child(remove)
            }))
    }

    /// Whether the area gets a shadow and which highlights, chosen from small pictures of the area
    /// itself.
    fn highlight(&self, own: &Outlining, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let page = group().child(normal(words.get("shadow-and-highlight")));
        if own.used().is_none() {
            return page.child(note(words.get("highlight-outline-first")));
        }
        if own.needs_colour(self.open_pictures()) {
            return page.child(note(words.get("highlight-colour-first")));
        }
        let Some(suggestion) = &self.highlights.suggestion else {
            return page.child(note(words.get("measuring")));
        };
        let chosen = self.chosen_steps(own);
        let is_shown = |step: &Step| {
            let is_offered = match step {
                Step::Shadow => !suggestion.offered.is_empty(),
                _ => suggestion.offered.contains(step),
            };
            own.shows_all || is_offered || chosen.contains(step)
        };
        let shown: Vec<_> = Step::CHOICES.into_iter().filter(is_shown).collect();
        let line = match suggestion.reason {
            Reason::SpecialPaint if shown.is_empty() => "highlight-special",
            _ if shown.is_empty() => "highlight-small",
            _ if chosen.is_empty() => "highlight-one-colour",
            _ => "highlight-combine",
        };
        // A highlight of a paint whose colour is not known cannot be worked out.
        let has_more = shown.len() < Step::CHOICES.len() && self.highlights.has_colour;
        let more = has_more.then(|| {
            let key = if shown.is_empty() {
                "show-highlights"
            } else {
                "show-others"
            };
            let show = quiet_button("show-highlights", IconName::Plus, words.get(key), cx)
                .on_click(cx.listener(|desk, _, _, cx| desk.show_all_highlights(cx)));
            row().child(show)
        });
        let is_guessed = !own.is_in_model(self.open_pictures()) || own.lost_shape().is_some();
        let help = (!shown.is_empty()).then(|| {
            let guessed = is_guessed.then(|| note(words.get("highlight-guessed")));
            div()
                .child(note(words.get("highlight-help")))
                .children(guessed)
        });
        let texts = shown.iter().map(|step| {
            let is_on = chosen.contains(step);
            self.highlight_told(own, *step, is_on, suggestion)
        });
        let room = Room {
            texts: texts.collect(),
            has_button: shown.iter().any(|step| step.is_highlight()),
        };
        let cards = shown.iter().zip(&room.texts).map(|(step, told)| {
            let is_on = chosen.contains(step);
            self.highlight_card(*step, is_on, told.clone(), &room, cx)
        });
        let cards: Vec<_> = cards.collect();
        let how = self.brushed_highlight(own);
        let how = how.map(|_| note(words.get("highlight-brush-how")));
        page.child(note(words.get(line)))
            .children(
                (!cards.is_empty()).then(|| div().flex().flex_wrap().gap(INSIDE).children(cards)),
            )
            .children(how)
            .children(more)
            .children(help)
    }

    /// Its name, and what is to be known about it.
    fn highlight_told(
        &self,
        own: &Outlining,
        step: Step,
        is_on: bool,
        suggestion: &Suggestion,
    ) -> (SharedString, Option<SharedString>) {
        let words = &self.words;
        let title = match step {
            Step::Shadow => "step-shadow",
            Step::DryBrush => "dry-brush",
            Step::Edges => "edges",
            _ => "layers",
        };
        let about = match self.spread_of(own, step) {
            Spread::InPlaces if is_on => Some("highlight-in-places"),
            Spread::Nowhere if is_on => Some("highlight-nowhere"),
            _ if self.highlights.not_visible.contains(&step) => Some("highlight-not-visible"),
            _ => {
                let is_suggested = suggestion.steps().contains(&step);
                is_suggested.then_some("highlight-suggested")
            }
        };
        let about = about.map(|key| words.get(key).into());
        (words.get(title).into(), about)
    }

    fn highlight_card(
        &self,
        step: Step,
        is_on: bool,
        (title, about): (SharedString, Option<SharedString>),
        room: &Room,
        cx: &mut Context<Self>,
    ) -> Div {
        let words = &self.words;
        let (key, places) = match step {
            Step::Shadow => ("shadow", "shadow-places"),
            Step::DryBrush => ("dry-brush", "dry-brush-places"),
            Step::Edges => ("edges", "edges-places"),
            _ => ("layers", "layers-places"),
        };
        let mut pictures = Step::CHOICES.iter().zip(&self.highlights.pictures);
        let picture = pictures.find(|(own, _)| **own == step);
        let picture = picture.map_or(Picture::Waiting, |(_, p)| Picture::Shown(p.clone()));
        let brush = (is_on && step.is_highlight()).then(|| {
            card_button(places, IconName::Brush, words.get("only-in-places"), cx).on_click(
                cx.listener(move |desk, _, window, cx| {
                    desk.brush_highlight(Some(step), window, cx);
                }),
            )
        });
        let card = tick_card(key, title, about, picture, is_on, room, cx)
            .on_click(cx.listener(move |desk, _, _, cx| desk.switch_step(step, cx)));
        with_button(card, brush)
    }

    /// Without paints there are no recipes.
    pub(super) fn no_paints(&self, cx: &mut Context<Self>) -> Option<Div> {
        let is_read = matches!(self.state.shelf.paints, Some(Ok(_)));
        (is_read && !self.state.has_paints()).then(|| {
            let label = self.words.get("to-shelf");
            let to_shelf = quiet_button("to-shelf", IconName::Palette, label, cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.open_shelf(window, cx)));
            warning(self.words.get("empty-shelf-recipes"), vec![to_shelf])
        })
    }

    /// What the chosen tool does, and why it does not work in this picture.
    fn tool_how(&self, own: &Outlining) -> Div {
        let words = &self.words;
        let how = match own.tool {
            Tool::Add => "outline-how",
            Tool::TakeAway => "take-away-how",
            Tool::Draw => "draw-how",
        };
        let failed = own
            .lost_shape()
            .map(|p| warning(words.picture_problem(p), vec![]));
        let is_outlining = self.brushed_highlight(own).is_none();
        group()
            .children(is_outlining.then(|| note(words.get(how))))
            .children(failed)
    }

    fn tools(&self, own: &Outlining, cx: &mut Context<Self>) -> Tools {
        let words = &self.words;
        if self.brushed_highlight(own).is_some() {
            let mut tools = self.brush_tools(own.erases, own.can_undo_brush(), cx);
            let label = words.get("back-to-outline");
            tools.buttons.push(
                quiet_button("back-to-outline", IconName::Lasso, label, cx).on_click(
                    cx.listener(|desk, _, window, cx| desk.brush_highlight(None, window, cx)),
                ),
            );
            return tools;
        }
        let tools = [
            ("tool-add", Tool::Add),
            ("tool-take-away", Tool::TakeAway),
            ("tool-draw", Tool::Draw),
        ];
        let tools = tools.map(|(key, tool)| {
            choice(key, words.get(key), own.tool == tool, cx)
                .on_click(cx.listener(move |desk, _, _, cx| desk.choose_tool(tool, cx)))
        });
        let undo = own.sheet().is_some_and(|s| s.can_undo()).then(|| {
            quiet_button("undo-mark", IconName::Undo2, words.get("undo"), cx)
                .on_click(cx.listener(|desk, _, _, cx| desk.undo_mark(cx)))
        });
        let close = own.can_close().then(|| {
            quiet_button("close-shape", IconName::Check, words.get("close-shape"), cx)
                .on_click(cx.listener(|desk, _, _, cx| desk.close_shape(cx)))
        });
        Tools {
            choices: Some(choices(words.get("tool"), tools)),
            buttons: undo.into_iter().chain(close).collect(),
        }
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
            Wanted::Paint(paint) => Some(colours::paint(words, paint, None)),
            Wanted::Colour(_) => {
                let recipe = s.result.recommended.as_ref();
                recipe.map(|recipe| self.mixed(recipe))
            }
        });
        self.coloured(plan.and_then(AreaPlan::base_colour), paints)
    }

    fn coloured(&self, shown: Option<Lab>, about: Option<Div>) -> Div {
        let sample = colour(&self.words, shown, COLOUR_LARGE, Surface::Panel);
        let about = about.map(|about| about.flex_1());
        div().flex().gap(AROUND).child(sample).children(about)
    }

    fn area_colour(&self, own: &Outlining, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let pictures = self.open_pictures();
        let now = match &own.colour {
            AreaColour::Outlined if own.needs_colour(pictures) => {
                column().child(normal(words.get("choose-a-colour")))
            }
            AreaColour::Outlined => column().child(note(words.get("colour-outlined"))),
            AreaColour::Saved => {
                let area = own.opened.as_ref().map(|o| o.area.name());
                self.colour_of_plan(area.unwrap_or_default())
            }
            AreaColour::Same(area) => self.colour_of_plan(area),
            AreaColour::Point(point) => match point.colour {
                Some(colour) => self.coloured(Some(colour), None),
                None => column().child(note(words.get("measuring"))),
            },
            AreaColour::Paint(id) => match self.state.paint(id) {
                Some(paint) => self.coloured(paint.lab(), Some(colours::paint(words, paint, None))),
                None => column(),
            },
            AreaColour::Mix(parts, colour) => {
                let known = parts.iter();
                let known = known.filter_map(|p| Some((self.state.paint(&p.paint)?, p.drops)));
                let lines = known.map(|(paint, drops)| colours::paint(words, paint, Some(drops)));
                self.coloured(Some(*colour), Some(column().gap(AROUND).children(lines)))
            }
        };
        let shown = own.picture.clone();
        let way =
            |id: &'static str, icon, cx: &mut Context<Self>| button(id, icon, words.get(id), cx);
        let paint =
            way("colour-from-paint", IconName::Palette, cx).on_click(cx.listener(
                |desk, _, window, cx| desk.choose_colour(Some(Choosing::Paint), window, cx),
            ));
        let mix = way("colour-from-mix", IconName::Plus, cx).on_click(
            cx.listener(|desk, _, window, cx| desk.choose_colour(Some(Choosing::Mix), window, cx)),
        );
        let point = way("colour-from-picture", IconName::Pipette, cx).on_click(cx.listener(
            move |desk, _, window, cx| {
                let start = desk.colour_picture(Some(&shown)).unwrap_or_default();
                desk.choose_colour(Some(Choosing::Point(start)), window, cx);
            },
        ));
        let is_outlined = own.colour == AreaColour::Outlined || own.is_in_model(pictures);
        let outlined = (!is_outlined).then(|| {
            button(
                "colour-from-outline",
                IconName::Image,
                words.get("colour-from-outline"),
                cx,
            )
            .on_click(cx.listener(|desk, _, _, cx| desk.take_outlined_colour(cx)))
        });
        group()
            .child(normal(words.get("area-colour")))
            .child(now)
            .children(self.recoloured(own, cx))
            .children(self.used_colours(own, cx))
            .child(
                buttons()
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
            choice(key, label, own.is_only_here == is_only_here, cx).on_click(
                cx.listener(move |desk, _, _, cx| desk.recolour_only_here(is_only_here, cx)),
            )
        });
        let label = self.words.get("recolour");
        (count > 0).then(|| row().child(named_choices(label, choices)))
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
        let squares = used.iter().map(|(area, own_colour)| {
            let label = words.with("colour-of", [("area", (*area).into())]);
            let is_chosen = matches!(&own.colour, AreaColour::Same(own) if own == area);
            let area = (*area).to_owned();
            let shown = colour(words, Some(*own_colour), COLOUR_SMALL, Surface::Panel);
            colour_button(format!("colour-of-{area}"), label, is_chosen, shown, cx).on_click(
                cx.listener(move |desk, _, window, cx| {
                    desk.take_colour_of(&area, window, cx);
                }),
            )
        });
        let squares: Vec<_> = squares.collect();
        (!squares.is_empty()).then(|| {
            group()
                .child(note(words.get("used-colours")))
                .child(div().flex().flex_wrap().gap(GROUP).children(squares))
        })
    }

    /// The mix for the area or effect. Its colour is on the miniature at once.
    fn own_mixing(&self, mixing: Option<&Mixing>, window: &Window, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let panel = column().gap(AROUND);
        let Some(mixing) = mixing else {
            return panel;
        };
        let mix = self.mix_of(Some(mixing));
        let take = mix.as_ref().filter(|_| !mixing.is_choosing).map(|_| {
            main_button("use-mix", IconName::Check, words.get("use-mix"), cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.use_mix(window, cx)))
        });
        let has_own_cancel = mixing.is_choosing && !mixing.parts.is_empty();
        let cancel = (!has_own_cancel).then(|| {
            button("cancel", IconName::X, words.get("cancel"), cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.choose_colour(None, window, cx)))
        });
        let colour = mix
            .as_ref()
            .map(|m| self.mix_colours(Some(m.predicted), None));
        let buttons = buttons().children(take).children(cancel);
        panel
            .child(heading(words.get("colour-from-mix")))
            .children(colour)
            .child(buttons)
            .child(self.mix_parts(mixing, mix.as_ref(), window, cx))
    }

    pub(super) fn colour_panel(
        &self,
        own: Chooser,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let words = &self.words;
        let cancel = button("cancel", IconName::X, words.get("cancel"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.choose_colour(None, window, cx)));
        let panel = column().gap(AROUND);
        let problem = self.outline_problem(own.problem);
        match own.choosing {
            Choosing::Point(_) => panel
                .child(heading(words.get("point-title")))
                .children(
                    self.outline_picture()
                        .map(|_| normal(words.get("point-how"))),
                )
                .children(problem)
                .child(row().child(cancel)),
            Choosing::Paint => panel
                .child(heading(words.get("colour-from-paint")))
                .children(problem)
                .child(row().child(cancel))
                .child(self.paint_chooser(window, cx)),
            Choosing::Mix => self.own_mixing(own.mixing, window, cx),
        }
    }
}
