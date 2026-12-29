//! Looking after a project: its pictures, whether it is finished, deleting it, black and white.

use std::sync::Arc;

use gpui_kit::{Context, Focusable as _, Window, component::input::InputEvent};
use image::RgbImage;
use paint_core::{
    edit::{Did, PictureChange, ProjectEdit},
    message::PictureProblem,
    plan::PictureKind,
    project::ProjectPicture,
};

use crate::{
    Desk, Shown, look, on_screen,
    state::{Place, Shade, Text},
    work::{Ask, Change, GreyKey, ProjectChange, Touched},
};

pub(crate) const DELETE: &str = "delete-project";
pub(crate) const KEEP: &str = "keep-project";

pub(crate) fn rename_id(label: &str) -> String {
    format!("rename-{label}")
}

impl Desk {
    fn edit_project(&mut self, touched: Touched, edit: ProjectEdit, cx: &mut Context<Self>) {
        let Some(seen) = self.stored() else { return };
        self.change_project(
            ProjectChange {
                seen,
                touches: vec![touched],
                change: Change::Edit(Box::new(edit)),
            },
            cx,
        );
    }

    pub fn finish_project(&mut self, finished: bool, cx: &mut Context<Self>) {
        let edit = ProjectEdit {
            finished: Some(finished),
            ..Default::default()
        };
        self.edit_project(Touched::Finished, edit, cx);
    }

    /// To where this place was opened.
    pub fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(place) = self.state.back() {
            self.go(place, window, cx);
        }
    }

    // Pictures

    pub fn set_kind(
        &mut self,
        picture: &ProjectPicture,
        kind: PictureKind,
        cx: &mut Context<Self>,
    ) {
        if picture.kind == kind {
            return;
        }
        let edit = ProjectEdit {
            change_pictures: vec![PictureChange {
                label: picture.label.clone(),
                new_label: None,
                kind: Some(kind),
            }],
            ..Default::default()
        };
        self.edit_project(Touched::Picture(picture.id.clone()), edit, cx);
    }

    /// Removes a picture, unless areas are outlined in it.
    pub fn remove_picture(&mut self, picture: &ProjectPicture, cx: &mut Context<Self>) {
        let Some(stored) = self.stored() else { return };
        cx.notify();
        let areas = stored.project.areas_in(&picture.label);
        let is_free = areas.is_empty();
        self.state.keeping.refused = (!is_free).then(|| (picture.id.clone(), areas));
        if is_free {
            let edit = ProjectEdit {
                remove_pictures: vec![picture.label.clone()],
                ..Default::default()
            };
            self.edit_project(Touched::Picture(picture.id.clone()), edit, cx);
        }
    }

    /// Opens the field for the name of a picture. Another one that is still open is saved.
    pub fn rename_picture(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.state.picture_draft().map(|d| d.text.clone()) {
            self.save_text(&open, window, cx);
            if self
                .state
                .draft(&open)
                .is_some_and(|d| d.name_problem.is_some())
            {
                return;
            }
            self.state.close_text(&open);
        }
        self.start_draft(Text::Picture(id.to_owned()), window, cx);
        self.picture_name.focus_handle(cx).focus(window, cx);
        look::follow_focus();
        cx.notify();
    }

    pub(crate) fn picture_name_changed(
        &mut self,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(text) = self.state.picture_draft().map(|d| d.text.clone()) else {
            return;
        };
        match event {
            InputEvent::Change => {
                if let Some(draft) = self.state.draft_mut(&text) {
                    draft.name_problem = None;
                }
                cx.notify();
            }
            InputEvent::PressEnter { .. } => {
                self.save_text(&text, window, cx);
                self.picture_named(&text, window, cx);
            }
            _ => {}
        }
    }

    pub(crate) fn cancel_picture_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = self.state.picture_draft().map(|d| d.text.clone()) {
            self.state.close_text(&text);
            self.picture_named(&text, window, cx);
            cx.notify();
        }
    }

    /// The field for a name is gone, so the focus goes back to the button that opened it.
    pub(crate) fn picture_named(&self, text: &Text, window: &mut Window, cx: &mut Context<Self>) {
        let (Text::Picture(id), Some(stored)) = (text, self.stored()) else {
            return;
        };
        let mut pictures = stored.project.pictures.iter();
        if self.state.draft(text).is_none()
            && self.state.place == Place::Settings
            && let Some(picture) = pictures.find(|p| p.id == *id)
        {
            look::focus_of(&rename_id(&picture.label).into(), cx).focus(window, cx);
            look::follow_focus();
        }
    }

    /// What had the focus is gone after a name was saved or a picture removed.
    pub(crate) fn pictures_changed(
        &self,
        renamed: Option<&Text>,
        did: &[Did],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(text) = renamed {
            self.picture_named(text, window, cx);
        }
        let is_removed = did.iter().any(|d| matches!(d, Did::PictureRemoved(_)));
        if is_removed && self.state.place == Place::Settings {
            look::focus_of(&"undo".into(), cx).focus(window, cx);
            look::follow_focus();
        }
    }

    // Deleting

    /// Deletes the open project. Asks first.
    pub fn delete_project(&mut self, is_sure: bool, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let Some(stored) = self.stored() else { return };
        if !is_sure {
            self.state.keeping.asks_delete = true;
            look::focus_of(&KEEP.into(), cx).focus(window, cx);
            look::follow_focus();
        } else if !self.state.is_saving()
            && let Some(number) = self.state.save(&[])
        {
            self.work.ask(Ask::Delete(number, stored));
        }
    }

    pub fn keep_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.keeping.asks_delete = false;
        look::focus_of(&DELETE.into(), cx).focus(window, cx);
        look::follow_focus();
        cx.notify();
    }

    // Black and white

    /// Shows the picture in this way, or in colour if it is shown so already.
    pub fn choose_shade(&mut self, shade: Shade, cx: &mut Context<Self>) {
        self.state.shade = if self.state.shade == shade {
            Shade::Colour
        } else {
            shade
        };
        self.ask_pictures();
        cx.notify();
    }

    /// The picture to show in black and white.
    fn grey_picture(&self) -> Option<&ProjectPicture> {
        if self.state.shade == Shade::Colour {
            return None;
        }
        match self.state.place {
            Place::Project => self.state.open.as_ref()?.picture(),
            // Colours are pointed at in a picture that shows them.
            Place::Outline if self.state.outlining()?.choosing.is_none() => self.outline_picture(),
            _ => None,
        }
    }

    pub(crate) fn grey_key(&self) -> Option<GreyKey> {
        let picture = self.grey_picture()?;
        let loaded = self.state.open.as_ref()?.loaded.as_ref()?;
        let mut planned = Vec::new();
        if self.state.shade == Shade::Planned {
            let plans = &loaded.view.plan.areas;
            for area in &loaded.stored.project.areas {
                let is_here = area.input.picture.as_ref() == Some(&picture.label);
                let plan = plans.iter().find(|a| a.name == area.name());
                if let Some(colour) = plan.and_then(|p| p.base_colour()).filter(|_| is_here) {
                    planned.push((colour, area.input.outlines.clone()));
                }
            }
        }
        Some(GreyKey {
            picture: picture.id.clone(),
            planned,
        })
    }

    pub(crate) fn ask_grey(&mut self) {
        let Some(key) = self.grey_key() else { return };
        if self.grey_asked.as_ref() == Some(&key) {
            return;
        }
        if let (Some(stored), Some(picture)) = (self.stored(), self.grey_picture()) {
            self.work.ask_grey(&stored, picture, key.clone());
            self.grey_asked = Some(key);
        }
    }

    pub(crate) fn grey_drawn(
        &mut self,
        key: GreyKey,
        picture: Result<RgbImage, PictureProblem>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.grey_asked.as_ref() != Some(&key) {
            return;
        }
        let shown = match picture {
            Ok(picture) => Shown::Ready(Arc::new(on_screen(&picture))),
            Err(problem) => Shown::Failed(problem),
        };
        if let Some((_, Shown::Ready(old))) = self.grey.replace((key, shown)) {
            cx.drop_image(old, Some(window));
        }
    }

    /// What is shown in place of the picture in colour. `Some(None)` while it is drawn.
    pub(crate) fn shown_grey(&self) -> Option<Option<&Shown>> {
        let key = self.grey_key()?;
        let own = self.grey.as_ref().filter(|(drawn, _)| *drawn == key);
        Some(own.map(|(_, shown)| shown))
    }

    pub(crate) fn is_drawing_grey(&self) -> bool {
        matches!(self.shown_grey(), Some(None))
    }
}
