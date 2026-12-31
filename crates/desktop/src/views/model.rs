//! A 3D model to turn, its parts, and the pictures taken of it.

use gpui_kit::{AnyElement, Context, Div, Role, Window, div, prelude::*};
use paint_core::{colour::Colour, message::ModelProblem, model::ModelView, stl::Model};

use super::{buttons, column, group, in_the_middle, one_panel, row, split, warning};
use crate::{
    Desk,
    icons::IconName,
    look::{
        self,
        colours::{dot, thumbnail},
        elements::{
            bar, bare_button, button, button_shown_as, choice, choices, heading, main_button,
            normal, note, picture_panel, quiet_button, scrolled_panel, small, toggle,
        },
        foundation::*,
    },
    state::{LARGER, ModelPlace, OpenProblem, OpenedModel, STEP, Stage, TakeProblem},
    turning::{MODEL, ModelFiles, SIDES},
    words::Told,
};

impl Desk {
    pub(crate) fn model_page(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(model) = &self.state.model else {
            return div().into_any_element();
        };
        let page = match &model.stage {
            Stage::Empty(problem) => self.model_choice(problem.as_ref(), cx),
            Stage::Reading(read, of) => self.model_reading(*read, *of, cx),
            Stage::Open(opened) => {
                let shown = picture_panel()
                    .flex_1()
                    .child(self.model_shown(opened, cx))
                    .child(self.view.room.under(self.model_bar(opened, cx)));
                let picture = group()
                    .child(shown)
                    .child(self.model_takes(model, opened, cx));
                let panel = self.model_panel(model, opened, cx);
                let panel = scrolled_panel("model-panel", &self.model_panel, panel);
                return split(picture, panel, 0.62, window).into_any_element();
            }
        };
        one_panel("model-panel", &self.model_panel, page).into_any_element()
    }

    /// Asks for the folder or the files of a model.
    fn model_choice(&self, problem: Option<&OpenProblem>, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let below = match problem {
            Some(OpenProblem::Model(ModelProblem::NoStl { folder, below, .. })) => {
                let buttons = below.iter().map(|(name, count)| {
                    let args = [("name", name.as_str().into()), ("count", (*count).into())];
                    let path = std::path::Path::new(folder).join(name);
                    button(
                        format!("below-{name}"),
                        IconName::Folder,
                        words.with("folder-below", args),
                        cx,
                    )
                    .on_click(cx.listener(move |desk, _, _, cx| {
                        desk.read_model(path.clone(), None, cx);
                    }))
                });
                column().items_start().gap(GROUP).children(buttons)
            }
            _ => column(),
        };
        let problem = problem.map(|problem| {
            warning(
                match problem {
                    OpenProblem::Model(problem) => words.model_problem(problem),
                    OpenProblem::NoDialog(detail) => Told {
                        text: words.get("no-dialog"),
                        detail: Some(detail.clone()),
                    },
                },
                vec![],
            )
        });
        let button = |key: &'static str, icon: IconName, what: ModelFiles| {
            button(key, icon, words.get(key), cx).on_click(
                cx.listener(move |desk, _, window, cx| desk.choose_model(what, window, cx)),
            )
        };
        column()
            .children(problem)
            .child(below)
            .child(normal(words.get("model-how")))
            .child(
                buttons()
                    .child(button(
                        "choose-folder",
                        IconName::Folder,
                        ModelFiles::Folder,
                    ))
                    .child(button("choose-stl", IconName::File, ModelFiles::Files)),
            )
    }

    fn model_reading(&self, read: usize, of: usize, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let text = if of == 0 {
            words.get("loading")
        } else {
            let args = [("read", read.into()), ("of", of.into())];
            words.with("model-reading", args)
        };
        let cancel = button("cancel", IconName::X, words.get("cancel"), cx)
            .on_click(cx.listener(|desk, _, _, cx| desk.cancel_model(cx)));
        column().child(normal(text)).child(row().child(cancel))
    }

    fn model_shown(&self, opened: &OpenedModel, cx: &mut Context<Self>) -> AnyElement {
        let words = &self.words;
        if opened.shown() == 0 {
            let empty = in_the_middle(normal(words.get("all-hidden")));
            return empty.pb(self.view.room.get()).into_any_element();
        }
        let side = words.side(opened.view.side()).to_lowercase();
        let label = words.with("model-canvas", [("side", side.into())]);
        let image = self.turning.image.clone();
        self.model_canvas(label, image, cx).into_any_element()
    }

    /// The buttons that turn the model and make it larger.
    fn model_bar(&self, opened: &OpenedModel, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let sides = SIDES.map(|side| {
            let id = format!("side-{}", side.name());
            choice(id, words.side(side), opened.is_at(side), cx)
                .on_click(cx.listener(move |desk, _, _, cx| desk.change_view(cx, |o| o.show(side))))
        });
        let turns = [
            ("turn-left", IconName::ArrowLeft, [-STEP, 0.0]),
            ("turn-right", IconName::ArrowRight, [STEP, 0.0]),
            ("turn-up", IconName::ArrowUp, [0.0, -STEP]),
            ("turn-down", IconName::ArrowDown, [0.0, STEP]),
        ];
        let turns = turns.map(|(key, arrow, by)| {
            bare_button(key, arrow, words.get(key), cx)
                .on_click(cx.listener(move |desk, _, _, cx| desk.change_view(cx, |o| o.turn(by))))
        });
        let sizes = [
            ("smaller", IconName::ZoomOut, 1.0 / LARGER),
            ("larger", IconName::ZoomIn, LARGER),
        ];
        let sizes = sizes.map(|(key, icon, by)| {
            quiet_button(key, icon, words.get(key), cx).on_click(cx.listener(
                move |desk, _, _, cx| {
                    desk.change_view(cx, |o| o.enlarge(by, [0.5; 2]));
                },
            ))
        });
        let fit = (!opened.is_whole()).then(|| {
            quiet_button("fit", IconName::Maximize, words.get("fit"), cx).on_click(cx.listener(
                |desk, _, window, cx| {
                    desk.change_view(cx, OpenedModel::fit);
                    look::focus_of(&MODEL.into(), cx).focus(window, cx);
                },
            ))
        });
        let turns = turns.into_iter().chain(sizes).chain(fit).collect();
        bar(Some(choices(words.get("side"), sides)), turns)
    }

    fn model_takes(&self, model: &ModelPlace, opened: &OpenedModel, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let take = if self.is_taking_view() {
            Some(note(words.get("taking-picture")).into_any_element())
        } else {
            (opened.shown() > 0).then(|| {
                main_button(
                    "take-picture",
                    IconName::Camera,
                    words.get("take-picture"),
                    cx,
                )
                .on_click(cx.listener(|desk, _, window, cx| desk.take_view(window, cx)))
                .into_any_element()
            })
        };
        let done = (!model.taken.is_empty()).then(|| {
            button("model-done", IconName::Check, words.get("model-done"), cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.go_back(window, cx)))
        });
        row()
            .flex_none()
            .min_h(PRESS)
            .justify_center()
            .gap(GROUP)
            .children(take)
            .children(done)
    }

    fn model_panel(&self, model: &ModelPlace, opened: &OpenedModel, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let problem = model.problem.as_ref().map(|problem| {
            warning(
                match problem {
                    TakeProblem::Same(name) => {
                        let args = [("name", name.as_str().into())];
                        words.with("view-taken", args).into()
                    }
                    TakeProblem::Data(error) => words.data_error(error),
                },
                vec![],
            )
        });
        let printing = opened.model.for_printing;
        let printing = printing.then(|| note(words.get("for-printing")));
        let position = [
            button(
                "stand-upright",
                IconName::ArrowUp,
                words.get("stand-upright"),
                cx,
            )
            .on_click(cx.listener(|desk, _, _, cx| desk.change_view(cx, OpenedModel::stand_up)))
            .into_any_element(),
            button("is-front", IconName::Eye, words.get("is-front"), cx)
                .on_click(
                    cx.listener(|desk, _, _, cx| desk.change_view(cx, |o| o.view.set_front())),
                )
                .into_any_element(),
        ];
        let other = button(
            "other-files",
            IconName::Folder,
            words.get("other-files"),
            cx,
        )
        .on_click(cx.listener(|desk, _, window, cx| desk.other_model(window, cx)));
        column()
            .gap(AROUND)
            .children(problem)
            .children(self.taken_pictures(model, cx))
            .child(buttons().children(position))
            .children(printing)
            .children(self.unread_files(&opened.model))
            .child(self.model_parts(opened, cx))
            .child(
                group()
                    .child(small(opened.view.folder.display().to_string()))
                    .child(row().child(other)),
            )
    }

    /// The pictures taken since the model was opened, the newest first.
    fn taken_pictures(&self, model: &ModelPlace, cx: &mut Context<Self>) -> Option<Div> {
        let words = &self.words;
        let is_busy = self.state.is_saving() || self.state.taking.is_some();
        let can_undo = !is_busy && self.state.can_take_back().is_some();
        let newest = model.taken.len().checked_sub(1)?;
        let lines = model.taken.iter().enumerate().rev().map(|(index, taken)| {
            let undo = (index == newest && can_undo).then(|| {
                button("undo-picture", IconName::Undo2, words.get("undo"), cx)
                    .on_click(cx.listener(|desk, _, window, cx| desk.take_back(window, cx)))
            });
            row()
                .gap(INSIDE)
                .child(thumbnail(self.small_picture(&taken.id)))
                .child(normal(taken.label.clone()).flex_1())
                .children(undo)
        });
        let lines: Vec<_> = lines.collect();
        let title = heading(words.get("taken-pictures"));
        Some(group().child(title).children(lines))
    }

    fn unread_files(&self, model: &Model) -> Option<Div> {
        let words = &self.words;
        let lines = model.unread.iter().map(|unread| {
            let about = words.stl_problem(&unread.problem);
            let args = [("file", unread.file.as_str().into())];
            let about = Told {
                text: words.with("file-left-out", args),
                detail: Some(match about.detail {
                    Some(detail) => format!("{} {detail}", about.text),
                    None => about.text,
                }),
            };
            warning(about, vec![])
        });
        let lines: Vec<_> = lines.collect();
        (!lines.is_empty()).then(|| group().children(lines))
    }

    fn model_parts(&self, opened: &OpenedModel, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let parts = &opened.model.parts;
        let shown = opened.shown();
        let has_colours = opened.view.part_colours;
        let lines = parts.iter().enumerate().map(|(index, part)| {
            let is_shown = opened.is_shown(index);
            let colour = has_colours.then(|| {
                let colour = is_shown.then(|| Colour::Rgb(opened.colours[index].rgb).lab());
                dot(colour, Surface::Panel)
            });
            // The same words for every part, so screen readers get its name too.
            let button = |key: &'static str, icon: IconName, label: &'static str| {
                let args = [("part", part.name.as_str().into())];
                let id = format!("{key}-{}", part.name);
                button_shown_as(id, icon, words.with(label, args), words.get(key), cx)
            };
            let hide = if is_shown {
                (shown > 1).then(|| button("hide-part", IconName::EyeOff, "hide-named"))
            } else {
                Some(button("show-part", IconName::Eye, "show-named"))
            };
            let hide = hide.map(|hide| {
                let next = if is_shown { "show-part" } else { "hide-part" };
                let next = format!("{next}-{}", part.name);
                hide.on_click(cx.listener(move |desk, _, window, cx| {
                    desk.change_view(cx, |o| o.hide(index, is_shown));
                    look::focus_of(&next.clone().into(), cx).focus(window, cx);
                }))
            });
            let is_only = is_shown && shown == 1;
            let only = (!is_only).then(|| {
                button("only-part", IconName::Focus, "only-named").on_click(cx.listener(
                    move |desk, _, window, cx| {
                        desk.change_view(cx, |o| o.only(index));
                        look::focus_of(&MODEL.into(), cx).focus(window, cx);
                    },
                ))
            });
            let name = if is_shown {
                normal(part.name.clone()).into_any_element()
            } else {
                note(part.name.clone()).into_any_element()
            };
            row()
                .gap(GROUP)
                .children(colour)
                .child(div().flex_1().min_w_0().child(name))
                .children(hide)
                .children(only)
        });
        let lines: Vec<_> = lines.collect();
        if parts.len() < 2 {
            return column();
        }
        let args = [("shown", shown.into()), ("total", parts.len().into())];
        let title = words.with("model-parts", args);
        let colours = toggle("part-colours", words.get("part-colours"), has_colours, cx).on_click(
            cx.listener(move |desk, _, _, cx| {
                desk.change_view(cx, |o| o.view.part_colours = !has_colours);
            }),
        );
        let all = (shown < parts.len()).then(|| {
            button("show-all", IconName::Eye, words.get("show-all"), cx)
                .on_click(cx.listener(|desk, _, _, cx| desk.change_view(cx, OpenedModel::show_all)))
        });
        group()
            .child(heading(title.clone()))
            .child(buttons().child(colours).children(all))
            .child(
                column()
                    .gap(TIGHT)
                    .id("parts")
                    .role(Role::List)
                    .aria_label(title)
                    .children(lines),
            )
    }

    /// Leads to the place where pictures of a model are taken.
    pub(super) fn model_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        button(
            "from-model",
            IconName::Box,
            self.words.get("from-model"),
            cx,
        )
        .on_click(cx.listener(|desk, _, window, cx| desk.open_model(window, cx)))
    }

    /// What a picture of a model shows.
    pub(super) fn about_view(&self, view: &ModelView) -> Div {
        let words = &self.words;
        let side = ("side", words.side(view.side()).to_lowercase().into());
        let hidden = view.hidden_parts().into_iter().map(str::to_owned);
        let hidden: Vec<_> = hidden.collect();
        let text = if hidden.is_empty() {
            words.with("shows-model", [side])
        } else {
            let parts = ("parts", words.list(&hidden).into());
            words.with("shows-model-without", [side, parts])
        };
        column()
            .child(normal(text))
            .child(small(view.folder.clone()))
    }
}
