//! What the user does with a 3D model: opening, turning, and taking pictures of it.

use std::{cell::Cell, path::PathBuf, rc::Rc, sync::Arc};

use gpui_kit::{
    App, Bounds, ClickEvent, Context, Corners, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, PathPromptOptions, Pixels, Point, RenderImage, ScrollEvent,
    Window, canvas, div, prelude::*, px,
};
use image::RgbImage;
use paint_core::{
    edit::ProjectEdit,
    message::ModelProblem,
    model::{Drawn, Side, View},
    plan::{DrawnInput, PictureKind},
    stl::Model,
};

use crate::{
    Desk, Shown,
    drawing::{above, fitted, size_of},
    look::{self, elements::work_picture},
    on_screen,
    state::{
        LARGER, OpenProblem, OpenedModel, Place, STEP, Stage, TakeBack, TakeProblem, Taking,
        label_of,
    },
    work::{Ask, Change, ModelAsk, PictureSize, ProjectChange},
};

/// The model that is turned.
pub const MODEL: &str = "model";
/// Sides with a button, in the order of the keys from 1.
pub(crate) const SIDES: [Side; 5] = [Side::Front, Side::Back, Side::Left, Side::Right, Side::Top];

/// The model on screen.
#[derive(Default)]
pub(crate) struct Turning {
    pub image: Option<Arc<RenderImage>>,
    /// Where it was drawn last.
    place: Rc<Cell<Bounds<Pixels>>>,
    /// Where the mouse turned it last.
    dragged: Option<Point<Pixels>>,
}

/// What is read as a model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ModelFiles {
    Folder,
    Files,
}

fn is_same(stored: &paint_core::projects::Stored, drawn: &Drawn) -> Option<String> {
    let mut pictures = stored.project.pictures.iter();
    let same = pictures.find(|p| p.id == drawn.picture.id)?;
    // Taking it again repairs lost files.
    let is_whole = stored.open_picture(same).is_ok() && stored.open_shape(same).is_ok();
    (is_whole && same.model.as_ref() == Some(&drawn.view)).then(|| same.label.clone())
}

impl Desk {
    /// Width of the model as it is drawn now. It is smaller while the model turns.
    pub fn model_width(&self) -> Option<i32> {
        let image = self.turning.image.as_ref()?;
        Some(image.size(0).width.into())
    }

    /// Shows the model of the open project, or asks for one.
    pub fn open_model(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        if self.state.place == Place::Create && !self.has_project_name(window, cx) {
            return;
        }
        if let Some((folder, files)) = self.state.open_model() {
            self.read_model(folder, files, cx);
        }
        self.shown_changed(window, cx);
        look::focus_of(&MODEL.into(), cx).focus(window, cx);
    }

    pub fn read_model(
        &mut self,
        folder: PathBuf,
        files: Option<Vec<String>>,
        cx: &mut Context<Self>,
    ) {
        let number = self.state.next_number();
        if let Some(model) = &mut self.state.model {
            model.number = number;
            model.stage = Stage::Reading(0, 0);
            self.model_files = Some((folder.clone(), files.clone()));
            self.work.model(ModelAsk::Open {
                number,
                folder,
                files,
            });
            cx.notify();
        }
    }

    /// Shows the folders or the files of the computer.
    pub(crate) fn choose_model(
        &mut self,
        what: ModelFiles,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_folder = what == ModelFiles::Folder;
        let prompt = if is_folder {
            "choose-folder"
        } else {
            "choose-stl"
        };
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: !is_folder,
            directories: is_folder,
            multiple: !is_folder,
            prompt: Some(self.words.get(prompt).into()),
        });
        cx.spawn_in(window, async move |desk, cx| {
            // Cancelled if the window was closed in the meantime.
            let Ok(chosen) = chosen.await else { return };
            // Fails only if the desk is gone.
            let _ = desk.update_in(cx, |desk, _, cx| match chosen {
                Ok(Some(paths)) if is_folder => {
                    if let Some(folder) = paths.into_iter().next() {
                        desk.read_model(folder, None, cx);
                    }
                }
                Ok(Some(paths)) => {
                    let folder = paths.first().and_then(|p| p.parent()).map(Into::into);
                    let names = paths.iter().filter_map(|p| p.file_name());
                    let names = names.map(|n| n.to_string_lossy().into_owned()).collect();
                    if let Some(folder) = folder {
                        desk.read_model(folder, Some(names), cx);
                    }
                }
                Ok(None) => {}
                Err(error) => {
                    if let Some(model) = &mut desk.state.model {
                        let problem = OpenProblem::NoDialog(error.to_string());
                        model.stage = Stage::Empty(Some(problem));
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub(crate) fn cancel_model(&mut self, cx: &mut Context<Self>) {
        if let Some(model) = &mut self.state.model {
            model.number = 0;
            model.stage = Stage::Empty(None);
            self.work.model(ModelAsk::Close);
            cx.notify();
        }
    }

    pub(crate) fn other_model(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(model) = &mut self.state.model {
            model.choose_other();
            self.work.model(ModelAsk::Close);
            look::focus_of(&"choose-folder".into(), cx).focus(window, cx);
            cx.notify();
        }
    }

    pub(crate) fn model_progress(&mut self, number: u64, read: usize, of: usize) {
        if let Some(model) = self.state.model.as_mut().filter(|m| m.number == number)
            && matches!(model.stage, Stage::Reading(..))
        {
            model.stage = Stage::Reading(read, of);
        }
    }

    pub(crate) fn model_opened(
        &mut self,
        number: u64,
        opened: Result<Arc<Model>, ModelProblem>,
        cx: &mut Context<Self>,
    ) {
        let Some(model) = self.state.model.as_mut().filter(|m| m.number == number) else {
            return;
        };
        match opened {
            Ok(own) => {
                let (folder, files) = self.model_files.take().unwrap_or_default();
                model.read(folder, files, own);
                self.change_view(cx, |_| {});
            }
            Err(problem) => {
                model.stage = Stage::Empty(Some(OpenProblem::Model(problem)));
            }
        }
    }

    pub(crate) fn model_drawn(
        &mut self,
        number: u64,
        view: View,
        picture: &RgbImage,
        is_sharp: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let own = self.state.model.as_mut().filter(|m| m.number == number);
        let Some(opened) = own.and_then(|m| m.opened_mut()) else {
            return;
        };
        opened.drawn = Some((view, is_sharp));
        let image = Some(Arc::new(on_screen(picture)));
        if let Some(old) = std::mem::replace(&mut self.turning.image, image) {
            cx.drop_image(old, Some(window));
        }
    }

    /// Forgets the model when its place is left.
    pub(crate) fn close_model(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(model) = self.state.model.take() else {
            return;
        };
        self.work.model(ModelAsk::Close);
        let turning = std::mem::take(&mut self.turning);
        if let Some(image) = turning.image {
            cx.drop_image(image, Some(window));
        }
        let newest = model.taken.last();
        if let Some(newest) =
            newest.filter(|_| matches!(self.state.place, Place::Outline | Place::Effect))
        {
            self.show_picture(&newest.id, cx);
        }
    }

    /// Looks at the model in another way.
    pub fn change_view(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut OpenedModel)) {
        if let Some(opened) = self.state.opened_model() {
            change(opened);
            opened.view.tidy();
            if opened.shown() > 0 {
                self.work.model(ModelAsk::Draw(opened.view.clone()));
            }
            cx.notify();
        }
    }

    /// Whether a picture is being taken, or the project that it has created is not read yet.
    pub(crate) fn is_taking_view(&self) -> bool {
        let model = self.state.model.as_ref();
        self.state.taking.is_some()
            || (model.is_some_and(|m| !m.is_new()) && self.stored().is_none())
    }

    /// Saves the view as a picture of the project. The first one of a new project creates it.
    pub fn take_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let is_busy = self.is_taking_view() || self.state.is_saving();
        let Some(model) = &mut self.state.model else {
            return;
        };
        let is_new = model.is_new();
        model.problem = None;
        let Some(view) = model.opened().filter(|o| o.shown() > 0 && !is_busy) else {
            return;
        };
        let view = view.view.clone();
        if is_new && !self.has_project_name(window, cx) {
            return self.go(Place::Create, window, cx);
        }
        let number = self.state.next_number();
        let folder = self.stored().filter(|_| !is_new).map(|s| s.folder());
        if is_new && let Some(create) = &mut self.state.create {
            create.saving = Some(number);
        }
        self.state.taking = Some(Taking {
            number,
            label: self.words.side(view.side()),
            id: String::new(),
            folder,
        });
        self.work.model(ModelAsk::Take(number, view));
    }

    /// The picture is drawn, and is saved now.
    pub(crate) fn view_taken(
        &mut self,
        number: u64,
        drawn: Drawn,
        small: &RgbImage,
        cx: &mut Context<Self>,
    ) {
        if !self.state.is_taking(number) {
            return;
        }
        let Some(mut taking) = self.state.taking.take() else {
            return;
        };
        taking.id.clone_from(&drawn.picture.id);
        let key = (taking.id.clone(), PictureSize::Small);
        let small = Shown::Ready(Arc::new(on_screen(small)));
        self.pictures.entry(key).or_insert(small);
        let picture = |label: &str| DrawnInput {
            label: label.to_owned(),
            kind: PictureKind::Reference,
            drawn: drawn.clone(),
        };
        if taking.folder.is_none() {
            let name = self.project_name.read(cx).value().trim().to_owned();
            if let Some(create) = &self.state.create {
                let labels = create.pictures.iter().map(|p| p.label.as_str());
                taking.label = label_of(&taking.label, labels);
                let mut new = create.project(&name);
                new.drawn.push(picture(&taking.label));
                self.work.ask(Ask::Create(number, new));
                self.state.taking = Some(taking);
            }
            return;
        }
        let stored = self.stored();
        let Some(stored) = stored.filter(|s| Some(s.folder()) == taking.folder) else {
            return;
        };
        if let Some(same) = is_same(&stored, &drawn) {
            return self.state.view_refused(TakeProblem::Same(same));
        }
        let labels = stored.project.pictures.iter().map(|p| p.label.as_str());
        taking.label = label_of(&taking.label, labels);
        let edit = ProjectEdit {
            add_drawn: vec![picture(&taking.label)],
            ..Default::default()
        };
        let change = ProjectChange {
            seen: stored,
            touches: Vec::new(),
            change: Change::Edit(Box::new(edit)),
        };
        if let Some(number) = self.change_project(change, cx) {
            taking.number = number;
            self.state.taking = Some(taking);
        }
    }

    /// Takes back the picture that was taken last.
    pub fn take_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.is_saving() || self.state.taking.is_some() {
            return;
        }
        let Some(how) = self.state.can_take_back() else {
            return;
        };
        let Some(number) = self.state.save(&[]) else {
            return;
        };
        match how {
            TakeBack::Project(stored) => self.work.ask(Ask::Delete(number, stored)),
            TakeBack::Change => {
                let last = self.state.open.as_ref().and_then(|o| o.to_undo()).cloned();
                self.work
                    .ask(Ask::Undo(number, last.expect("it was checked")));
            }
        }
        if let Some(model) = &mut self.state.model {
            model.taking_back = Some(number);
        }
        // The button that was pressed is gone.
        look::focus_of(&MODEL.into(), cx).focus(window, cx);
        cx.notify();
    }

    fn model_key(&mut self, key: &str, moves: bool, cx: &mut Context<Self>) -> bool {
        let by = match key {
            "left" => [-1.0, 0.0],
            "right" => [1.0, 0.0],
            "up" => [0.0, -1.0],
            "down" => [0.0, 1.0],
            "+" | "=" => {
                self.change_view(cx, |o| o.enlarge(LARGER, [0.5; 2]));
                return true;
            }
            "-" => {
                self.change_view(cx, |o| o.enlarge(1.0 / LARGER, [0.5; 2]));
                return true;
            }
            "0" => {
                self.change_view(cx, OpenedModel::fit);
                return true;
            }
            key => {
                let number = key.parse::<usize>().ok().and_then(|n| n.checked_sub(1));
                let Some(side) = number.and_then(|n| SIDES.get(n)) else {
                    return false;
                };
                self.change_view(cx, |o| o.show(*side));
                return true;
            }
        };
        self.change_view(cx, |opened| {
            if moves {
                opened.shift_step(by);
            } else {
                opened.turn(by.map(|v| v * STEP));
            }
        });
        true
    }

    fn drag_model(&mut self, to: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(from) = self.turning.dragged else {
            return;
        };
        let width = self.turning.place.get().size.width.max(px(1.0));
        let by = to - from;
        let turn = |by: Pixels| f64::from(by / width) * 360.0;
        self.turning.dragged = Some(to);
        self.change_view(cx, |opened| opened.turn([turn(by.x), turn(by.y)]));
    }

    /// The model, to be turned with the mouse and the keyboard.
    pub(crate) fn model_canvas(
        &self,
        label: String,
        image: Option<Arc<RenderImage>>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let place = self.turning.place.clone();
        let room = self.view.room.clone();
        let is_dragged = self.turning.dragged.is_some();
        let desk = cx.weak_entity();
        let picture = canvas(
            move |space, _, _| {
                let space = above(space, room.get());
                place.set(space);
                space
            },
            move |_, space, window, _| {
                if let Some(image) = image {
                    let bounds = fitted(space, size_of(&image));
                    // Fails only for a frame that does not exist.
                    let _ = window.paint_image(bounds, bounds, Corners::default(), image, 0, false);
                }
                if !is_dragged {
                    return;
                }
                // For the whole window, because the mouse may leave the picture.
                let own = desk.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx: &mut App| {
                    if phase.bubble() {
                        // Fails only if the desk is gone.
                        let _ = own.update(cx, |desk, cx| desk.drag_model(event.position, cx));
                    }
                });
                let own = desk.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx: &mut App| {
                    if phase.bubble() && event.button == MouseButton::Left {
                        let _ = own.update(cx, |desk, cx| {
                            desk.drag_model(event.position, cx);
                            desk.turning.dragged = None;
                            cx.notify();
                        });
                    }
                });
            },
        );
        let start = cx.listener(|desk, event: &MouseDownEvent, _, cx| {
            desk.turning.dragged = Some(event.position);
            cx.notify();
        });
        let wheel = cx.listener(|desk, event: &ScrollEvent, window, cx| {
            let by = event.delta.pixel_delta(window.line_height());
            let shown = desk.shown_model();
            let share = |by: Pixels, of: Pixels| f64::from(by / of.max(px(1.0)));
            if event.modifiers.control || event.modifiers.platform {
                let from = event.position - shown.origin;
                let at = [
                    share(from.x, shown.size.width).clamp(0.0, 1.0),
                    share(from.y, shown.size.height).clamp(0.0, 1.0),
                ];
                let by = f64::from(by.y.as_f32() / 200.0).exp();
                desk.change_view(cx, |opened| opened.enlarge(by, at));
            } else {
                let by = [
                    -share(by.x, shown.size.width),
                    -share(by.y, shown.size.height),
                ];
                desk.change_view(cx, |opened| opened.shift(by));
            }
            cx.stop_propagation();
        });
        work_picture(MODEL, label, cx)
            .cursor_grab()
            .child(div().size_full().child(picture.size_full()))
            .on_mouse_down(MouseButton::Left, start)
            .on_scroll(wheel)
            .on_key_down(cx.listener(|desk, event: &KeyDownEvent, _, cx| {
                let keys = &event.keystroke.modifiers;
                if keys.control || keys.platform || keys.alt {
                    return;
                }
                if desk.model_key(event.keystroke.key.as_str(), keys.shift, cx) {
                    cx.stop_propagation();
                }
            }))
            .on_click(cx.listener(|desk, event: &ClickEvent, window, cx| {
                if matches!(event, ClickEvent::Keyboard(_)) {
                    desk.take_view(window, cx);
                }
            }))
    }

    /// The part of its place that the picture of the model fills.
    fn shown_model(&self) -> Bounds<Pixels> {
        let space = self.turning.place.get();
        match &self.turning.image {
            Some(image) => fitted(space, size_of(image)),
            None => space,
        }
    }
}
