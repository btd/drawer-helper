//! An effect: brushed onto the pictures, with its amount, colours and what the areas are made of.

use gpui_kit::{AnyElement, Context, Div, Role, Window, div, prelude::*};
use paint_core::{
    effects::{Effect, HowMuch, Made, Material},
    plan::{AreaPlan, PlanStep, Step},
    project::{Owner, StepAt},
};

use super::{
    beside, buttons, column, group,
    outline::{Chooser, Hand},
    row, warning,
};
use crate::{
    Desk,
    brushing::{ADD_EFFECT, effect_id},
    drawing::Tools,
    icons::IconName,
    look::{
        colours::{self, Picture, Room, card, colour, colour_button, picture_card},
        elements::{
            Pressable, bare_button, button, choice, choices, heading, large, line, main_button,
            normal, note, panel_heading, quiet_button, scrolled_panel,
        },
        foundation::*,
    },
    state::{Brushing, Choosing},
    words::Told,
    work::Loaded,
};

impl Desk {
    pub(crate) fn effect_page(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(own) = self.state.brushing() else {
            return div().into_any_element();
        };
        let picture = group()
            .child(self.canvas(Hand::Brush(own), window, cx))
            .child(self.canvas_pictures(cx));
        let panel = match &own.choosing {
            None => self.effect_panel(own, cx),
            Some(choosing) => {
                let chooser = Chooser {
                    choosing,
                    mixing: own.mixing.as_ref(),
                    problem: own.problem.as_ref(),
                };
                self.colour_panel(chooser, window, cx)
            }
        };
        let panel = scrolled_panel("effect", &self.effect_panel, panel);
        beside(picture, panel, window).into_any_element()
    }

    /// For the brush of an effect or a highlight.
    pub(super) fn brush_tools(
        &self,
        erases: bool,
        can_undo: bool,
        cx: &mut Context<Self>,
    ) -> Tools {
        let words = &self.words;
        let tools = [("brush-on", false), ("erase", true)];
        let tools = tools.map(|(key, own)| {
            choice(key, words.get(key), own == erases, cx)
                .on_click(cx.listener(move |desk, _, _, cx| desk.erase(own, cx)))
        });
        let undo = can_undo.then(|| {
            quiet_button("undo-stroke", IconName::Undo2, words.get("undo"), cx)
                .on_click(cx.listener(|desk, _, _, cx| desk.undo_stroke(cx)))
        });
        Tools {
            choices: Some(choices(words.get("brush"), tools)),
            buttons: undo.into_iter().collect(),
        }
    }

    fn effect_panel(&self, own: &Brushing, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let open = self.state.open.as_ref();
        let last = open.and_then(|open| self.last_change(open, cx));
        let panel = column().gap(AROUND).children(last);
        let name = words.effect(own.effect);
        if own.saving.is_some() {
            let working = normal(words.get("working-out"));
            return panel.child(heading(name)).child(working);
        }
        let remove = own.opened.is_some().then(|| {
            button(
                "remove-effect",
                IconName::Trash,
                words.get("remove-effect"),
                cx,
            )
            .on_click(cx.listener(|desk, _, _, cx| desk.remove_effect(cx)))
        });
        let save = main_button("save-effect", IconName::Check, words.get("done"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.save_effect(window, cx)));
        let top = panel_heading(name, remove.into_iter().chain([save]).collect());
        panel
            .child(top)
            .children(self.brush_told(own))
            .children(self.shape_guessed().map(note))
            .children(self.outline_problem(own.problem.as_ref()))
            .child(self.amounts(own, cx))
            .child(self.effect_colours(own, cx))
            .child(self.made_of(own, cx))
            .children(self.no_paints(cx))
    }

    /// How to begin, and later where nothing came of it.
    fn brush_told(&self, own: &Brushing) -> Option<Div> {
        let words = &self.words;
        if own.is_empty() {
            return Some(column().child(note(words.get("effect-how"))));
        }
        let skipped = own.planned.iter().flat_map(|p| &p.lies.skipped);
        let skipped = skipped.map(|(area, why)| {
            let why = words.unsuited(*why);
            let args = [("area", area.as_str().into()), ("why", why.into())];
            words.with("effect-skipped-area", args)
        });
        let skipped: Vec<_> = skipped.collect();
        let args = [("areas", words.list(&skipped).into())];
        (!skipped.is_empty()).then(|| column().child(note(words.with("effect-skipped", args))))
    }

    /// Pictures that are not of a model tell nothing about the shape.
    fn shape_guessed(&self) -> Option<String> {
        let picture = self.outline_picture()?;
        picture
            .model
            .is_none()
            .then(|| self.words.get("highlight-guessed"))
    }

    fn amounts(&self, own: &Brushing, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let key = |how_much| match how_much {
            HowMuch::Little => "a-little",
            HowMuch::Some => "some",
            HowMuch::Lot => "a-lot",
        };
        let texts = HowMuch::ALL.map(|own| (words.get(key(own)).into(), None));
        let room = Room {
            texts: texts.into(),
            has_button: false,
        };
        let cards = HowMuch::ALL.map(|how_much| {
            let key = key(how_much);
            let picture = self.effect_picture(own.effect, Some(how_much));
            let is_chosen = own.how_much == how_much;
            picture_card(key, words.get(key), None, picture, is_chosen, &room, cx)
                .role(Role::RadioButton)
                .on_click(cx.listener(move |desk, _, _, cx| desk.choose_amount(how_much, cx)))
        });
        group()
            .child(normal(words.get("how-much")))
            .child(div().flex().flex_wrap().gap(INSIDE).children(cards))
    }

    fn effect_picture(&self, effect: Effect, how_much: Option<HowMuch>) -> Picture {
        match self.effects.of(effect, how_much) {
            None => Picture::Waiting,
            Some(None) => Picture::Icon(IconName::Droplets),
            Some(Some(image)) => Picture::Shown(image.clone()),
        }
    }

    fn effect_colours(&self, own: &Brushing, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let page = group().child(normal(words.get("area-colour")));
        if let Some(reason) = &own.not_planned {
            let told = Told {
                text: words.get("effect-not-planned"),
                detail: Some(reason.clone()),
            };
            return page.child(warning(told, vec![]));
        }
        let Some(planned) = &own.planned else {
            let key = if own.is_planning() {
                "working-out"
            } else {
                "glaze-colour-later"
            };
            return page.child(note(words.get(key)));
        };
        let hardly = planned.lies.hardly_differs && !own.is_empty();
        let steps = &planned.plan.steps;
        let is_only = steps.len() == 1;
        let shown = steps.iter().map(|step| {
            let at = StepAt {
                of: Owner::Effect(own.effect),
                step: step.step,
            };
            let is_open = own.step == Some(step.step);
            let name = (!is_only).then(|| heading(words.step(step.step)));
            group()
                .children(name)
                .child(self.painted_with(&at, step, is_only, cx))
                .children(is_open.then(|| self.ways_to_colour(step.step, own, cx)))
        });
        let shown: Vec<_> = shown.collect();
        page.child(column().gap(AROUND).children(shown))
            .children(own.is_planning().then(|| note(words.get("working-out"))))
            .children(hardly.then(|| normal(words.get("hardly-differs"))))
    }

    fn ways_to_colour(&self, step: Step, own: &Brushing, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let way =
            |id: &'static str, icon, cx: &mut Context<Self>| button(id, icon, words.get(id), cx);
        let paint =
            way("colour-from-paint", IconName::Palette, cx).on_click(cx.listener(
                |desk, _, window, cx| desk.choose_colour(Some(Choosing::Paint), window, cx),
            ));
        // Bare metal is a metallic paint, which has no mixes.
        let is_mixed = step != Step::Metal;
        let mix = is_mixed.then(|| {
            way("colour-from-mix", IconName::Plus, cx).on_click(cx.listener(
                |desk, _, window, cx| desk.choose_colour(Some(Choosing::Mix), window, cx),
            ))
        });
        let shown = own.picture.clone();
        let point = is_mixed.then(|| {
            way("colour-from-picture", IconName::Pipette, cx).on_click(cx.listener(
                move |desk, _, window, cx| {
                    let start = desk.colour_picture(Some(&shown)).unwrap_or_default();
                    desk.choose_colour(Some(Choosing::Point(start)), window, cx);
                },
            ))
        });
        buttons().child(paint).children(mix).children(point)
    }

    /// The areas of the shown picture and their materials.
    fn made_of(&self, own: &Brushing, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let stored = self.stored();
        let here = stored.as_ref().zip(self.outline_picture());
        let areas = here.map(|(stored, picture)| stored.project.areas_in(&picture.label));
        let areas = areas.unwrap_or_default().into_iter();
        let areas = areas.filter_map(|area| {
            let plan = self.plan_of(&area)?;
            let said = own.material(&stored.as_ref()?.project, &area);
            Some(self.made_of_area(own, plan, said, cx))
        });
        let areas: Vec<_> = areas.collect();
        group().child(normal(words.get("made-of"))).children(areas)
    }

    fn made_of_area(
        &self,
        own: &Brushing,
        plan: &AreaPlan,
        said: Option<Material>,
        cx: &mut Context<Self>,
    ) -> Div {
        let words = &self.words;
        let area = plan.name.clone();
        let made = Made::of(said, plan);
        let material = words.material(made.of);
        let unsuited = own.effect.unsuited(made);
        let about = match unsuited {
            Some(why) => words.with("not-here", [("why", words.unsuited(why).into())]),
            None => material,
        };
        let is_open = own.area.as_deref() == Some(area.as_str());
        let name = match unsuited {
            Some(_) => note(area.clone()).into_any_element(),
            None => normal(area.clone()).into_any_element(),
        };
        let square = colour(words, plan.base_colour(), COLOUR_SMALL, Surface::Control);
        let content = row()
            .gap(INSIDE)
            .child(square)
            .child(div().flex_1().min_w_0().child(name))
            .child(note(about.clone()));
        let id = format!("made-of-{area}");
        let opened = area.clone();
        let card = card(id, format!("{}. {about}", plan.name), is_open, content, cx)
            .on_click(cx.listener(move |desk, _, _, cx| desk.open_material(&opened, cx)));
        let choice_of = |material: Option<Material>, cx: &mut Context<Self>| {
            let key = material.map_or("not-said", Material::name);
            let area = area.clone();
            let is_chosen = said == material;
            choice(
                format!("material-{key}"),
                words.material(material),
                is_chosen,
                cx,
            )
            .on_click(cx.listener(move |desk, _, _, cx| desk.say_material(&area, material, cx)))
        };
        let all = is_open.then(|| {
            let all = Material::ALL.into_iter().map(Some).chain([None]);
            let all: Vec<_> = all.map(|m| choice_of(m, cx)).collect();
            choices(words.get("made-of"), all)
        });
        group().child(card).children(all)
    }

    // On the page of the project

    /// Whether there is anything that an effect could be put on.
    fn can_have_effects(&self, loaded: &Loaded) -> bool {
        let areas = loaded.stored.project.areas.iter();
        let mut outlined = areas.filter(|a| !a.input.outlines.is_empty());
        outlined.any(|a| {
            let plan = self.plan_of(a.name());
            plan.and_then(AreaPlan::base_colour).is_some()
        })
    }

    /// The effects of the project in a list, and the button for another one.
    pub(super) fn effect_list(&self, cx: &mut Context<Self>) -> Option<Div> {
        let words = &self.words;
        let loaded = self.state.open.as_ref()?.loaded.as_ref()?;
        let own = &loaded.view.plan.effects;
        if own.is_empty() && !self.can_have_effects(loaded) {
            return None;
        }
        let rows = own.iter().map(|plan| {
            let effect = plan.effect;
            let shown = plan.steps.first().and_then(|s| s.planned_colour);
            colours::row(
                words,
                effect_id(effect),
                shown,
                words.effect(effect),
                false,
                cx,
            )
            .on_click(cx.listener(move |desk, _, window, cx| desk.open_effect(effect, window, cx)))
        });
        let rows: Vec<_> = rows.collect();
        let add = (!self.effects_to_add().is_empty()).then(|| {
            let add = button(ADD_EFFECT, IconName::Plus, words.get("add-effect"), cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.choose_effect(true, window, cx)));
            row().child(add)
        });
        Some(
            group()
                .child(line())
                .child(heading(words.get("effects")))
                .children(rows)
                .children(add),
        )
    }

    /// The effects that can be added, in small pictures.
    pub(super) fn effect_cards(&self, cx: &mut Context<Self>) -> Option<Div> {
        if !self.state.adds_effect {
            return None;
        }
        let words = &self.words;
        let all = self.effects_to_add();
        let told = |effect| {
            let about = if self.effects.suits(effect) == Some(false) {
                "nothing-suits"
            } else {
                match effect {
                    Effect::Glaze => "suits-glaze",
                    Effect::Chips => "suits-chips",
                    Effect::Rust => "suits-rust",
                    Effect::Mud => "suits-mud",
                    Effect::Blood => "suits-blood",
                }
            };
            (words.effect(effect).into(), Some(words.get(about).into()))
        };
        let room = Room {
            texts: all.iter().map(|effect| told(*effect)).collect(),
            has_button: false,
        };
        let cards = all.into_iter().map(|effect| {
            let (name, about) = told(effect);
            let picture = self.effect_picture(effect, None);
            let id = format!("add-{}", effect.name());
            picture_card(id, name, about, picture, false, &room, cx).on_click(
                cx.listener(move |desk, _, window, cx| desk.open_effect(effect, window, cx)),
            )
        });
        let cards: Vec<Pressable> = cards.collect();
        let cancel = button("cancel-effect", IconName::X, words.get("cancel"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.choose_effect(false, window, cx)));
        Some(
            group()
                .child(heading(words.get("add-effect")))
                .child(div().flex().flex_wrap().gap(INSIDE).children(cards))
                .child(row().child(cancel))
                .child(line()),
        )
    }

    /// The recipes of all effects.
    pub(super) fn effect_recipes(&self, loaded: &Loaded, cx: &mut Context<Self>) -> Vec<Div> {
        let words = &self.words;
        let effects = loaded.view.plan.effects.iter().map(|plan| {
            let effect = plan.effect;
            let label = format!("{}. {}", words.effect(effect), words.get("edit"));
            let id = format!("edit-{}", effect_id(effect));
            let edit = bare_button(id, IconName::Pencil, label, cx).on_click(
                cx.listener(move |desk, _, window, cx| desk.open_effect(effect, window, cx)),
            );
            let name = large(words.effect(effect)).flex_1();
            let title = row().gap(GROUP).child(name).child(edit);
            let steps = plan.steps.iter().map(|step: &PlanStep| {
                let of = Owner::Effect(effect);
                let at = StepAt {
                    of,
                    step: step.step,
                };
                let how = words.how_effect(effect, step.step, plan.has_gloss);
                self.step(loaded, &at, step, how, plan.steps.len() == 1, cx)
            });
            let steps: Vec<_> = steps.collect();
            column()
                .gap(AROUND)
                .child(line())
                .child(title)
                .children(steps)
        });
        effects.collect()
    }

    /// Whether the effects are in the pictures, for the bar.
    pub(super) fn clean_choices(&self, cx: &mut Context<Self>) -> Option<Div> {
        let loaded = self.state.open.as_ref()?.loaded.as_ref()?;
        if loaded.view.plan.effects.is_empty() {
            return None;
        }
        let words = &self.words;
        let all = [("with-effects", false), ("clean", true)];
        let all = all.map(|(key, is_clean)| {
            choice(key, words.get(key), self.state.is_clean == is_clean, cx)
                .on_click(cx.listener(move |desk, _, _, cx| desk.show_clean(is_clean, cx)))
        });
        Some(div().child(choices(words.get("effects"), all)))
    }

    /// Whether the other colour of an effect's step is being chosen.
    pub(super) fn is_open_colour(&self, at: &StepAt) -> bool {
        let own = self.state.brushing();
        own.is_some_and(|o| at.of == Owner::Effect(o.effect) && o.step == Some(at.step))
    }

    pub(super) fn square_of_step(
        &self,
        at: &StepAt,
        label: String,
        colours: AnyElement,
        cx: &mut Context<Self>,
    ) -> Pressable {
        let id = match &at.of {
            Owner::Area(_) => format!("step-{}", at.step.name().replace('_', "-")),
            Owner::Effect(effect) => format!("{}-{}", effect_id(*effect), at.step.name()),
        };
        let is_brushing = self.state.brushing().is_some();
        let at = at.clone();
        colour_button(id, label, self.is_open_colour(&at), colours, cx).on_click(cx.listener(
            move |desk, _, window, cx| {
                if is_brushing {
                    desk.open_effect_step(at.step, cx);
                } else {
                    desk.open_step(at.clone(), window, cx);
                }
            },
        ))
    }
}
