//! Looking after a project: its pictures, whether it is finished, deleting it, how it is shown.

use std::sync::Arc;

use gpui_kit::{Context, Focusable as _, Window, component::input::InputEvent};
use image::RgbImage;
use paint_core::{
    edit::{Did, PictureChange, ProjectEdit},
    highlights::wanted,
    message::PictureProblem,
    painting::Coat,
    plan::{AreaPlan, PictureKind, Tones},
    project::ProjectPicture,
    weathering::Layer,
};

use crate::{
    Desk, Shown, look, on_screen,
    state::{Choosing, Place, Shade, Text},
    work::{Ask, Change, DrawnKey, ProjectChange, Touched},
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

    // How the picture is shown

    pub fn choose_shade(&mut self, shade: Shade, cx: &mut Context<Self>) {
        self.state.shade = shade;
        self.ask_pictures();
        cx.notify();
    }

    /// The pictures that may be shown in another way than they are.
    fn drawn_pictures(&self) -> Vec<&ProjectPicture> {
        let open = self.state.open.as_ref();
        if self.state.place == Place::Project
            && let Some(open) = open.filter(|o| o.is_overview())
        {
            return open.overview_pictures();
        }
        self.drawn_picture().into_iter().collect()
    }

    fn drawn_picture(&self) -> Option<&ProjectPicture> {
        match self.state.place {
            Place::Project => self.state.open.as_ref()?.picture(),
            // Colours are pointed at in a picture that shows them.
            Place::Outline => {
                let own = self.state.outlining()?;
                self.outline_picture().filter(|_| !own.is_pointing())
            }
            Place::Effect => {
                let own = self.state.brushing()?;
                self.outline_picture().filter(|_| !own.is_pointing())
            }
            _ => None,
        }
    }

    pub(crate) fn plans(&self) -> &[AreaPlan] {
        let loaded = self.state.open.as_ref().and_then(|o| o.loaded.as_ref());
        loaded.map_or(&[], |l| l.view.plan.areas.as_slice())
    }

    pub(crate) fn plan_of(&self, area: &str) -> Option<&AreaPlan> {
        self.plans().iter().find(|p| p.name == area)
    }

    /// The areas in a picture with their colours, also while one of them is being painted.
    pub(crate) fn coats(&self, picture: &ProjectPicture) -> Vec<Coat> {
        let Some(stored) = self.stored() else {
            return Vec::new();
        };
        let (saved, _) = stored.project.coats(self.plans(), &picture.label);
        let own = self.state.outlining();
        let Some(own) = own.filter(|_| self.state.place == Place::Outline) else {
            return saved.into_iter().map(|(_, coat)| coat).collect();
        };
        let tones = self.own_tones(own);
        // Other areas with the same colour keep their own highlights.
        let known = self.known_tones(own);
        let alike_tones = |old: &Tones| {
            let steps: Vec<_> = old.all().map(|(step, _)| step).collect();
            known.map(|known| wanted(known, &steps).0)
        };
        let is_new = own.is_recoloured() || own.choosing == Some(Choosing::Mix);
        let area = own.opened.as_ref().map(|o| o.area.name());
        let alike = area.filter(|_| is_new && !own.is_only_here);
        let alike = alike.map(|a| self.state.alike(a)).unwrap_or_default();
        let mut coats = Vec::new();
        let mut own_outlines = own.outlines_in(&picture.id).cloned();
        let leave_out = own.left_out(&picture.id).cloned().unwrap_or_default();
        for (name, mut coat) in saved {
            if Some(name) != area {
                let is_alike = alike.iter().any(|a| a == name);
                let new = alike_tones(&coat.tones).filter(|_| is_alike);
                coat.tones = new.unwrap_or(coat.tones);
                coats.push(coat);
            } else if let Some(tones) = tones {
                coat.tones = tones;
                coat.outlines = own_outlines.take().unwrap_or(coat.outlines);
                coat.leave_out.clone_from(&leave_out);
                coats.push(coat);
            } else {
                own_outlines = None;
            }
        }
        let own = tones.zip(own_outlines.filter(|o| !o.is_empty()));
        coats.extend(own.map(|(tones, outlines)| Coat {
            leave_out,
            ..Coat::new(tones, &outlines)
        }));
        coats
    }

    /// The colours on the shown pictures, and where they are. The later ones are on top.
    pub fn painted(&self) -> Vec<Coat> {
        self.drawn_keys()
            .into_iter()
            .flat_map(|k| k.coats)
            .collect()
    }

    fn drawn_keys(&self) -> Vec<DrawnKey> {
        let pictures = self.drawn_pictures().into_iter();
        pictures.filter_map(|p| self.drawn_key(p)).collect()
    }

    /// An effect is always brushed on a painted picture.
    fn shade(&self) -> Shade {
        match (self.state.place, self.state.shade) {
            (Place::Effect, Shade::Grey | Shade::Planned) => Shade::Planned,
            (Place::Effect, _) => Shade::Painted,
            (_, shade) => shade,
        }
    }

    fn layers(&self, picture: &ProjectPicture) -> Vec<Layer> {
        let loaded = self.state.open.as_ref().and_then(|o| o.loaded.as_ref());
        match (self.state.place, self.state.brushing(), loaded) {
            (Place::Effect, Some(own), _) if own.picture == picture.id => own.layers.clone(),
            (Place::Project, _, Some(loaded)) if !self.state.is_clean => {
                let project = &loaded.stored.project;
                project.layers(&loaded.view.plan, &picture.label)
            }
            _ => Vec::new(),
        }
    }

    fn drawn_key(&self, picture: &ProjectPicture) -> Option<DrawnKey> {
        let shade = self.shade();
        let coats = match shade {
            Shade::Original => return None,
            Shade::Grey => Vec::new(),
            Shade::Painted | Shade::Planned => self.coats(picture),
        };
        let is_grey = shade != Shade::Painted;
        let layers = if coats.is_empty() {
            Vec::new()
        } else {
            self.layers(picture)
        };
        (is_grey || !coats.is_empty()).then(|| DrawnKey {
            picture: picture.id.clone(),
            is_grey,
            coats,
            layers,
            above: picture.above(),
        })
    }

    pub(crate) fn ask_drawn(&mut self) {
        let keys = self.drawn_keys();
        if keys.is_empty() || self.drawn_asked == keys {
            return;
        }
        let Some(stored) = self.stored() else { return };
        let is_drawn = |key: &DrawnKey| self.drawn.iter().any(|(drawn, _)| drawn == key);
        let asks = self.drawn_pictures().into_iter();
        let asks = asks.filter_map(|p| Some((p.clone(), self.drawn_key(p)?)));
        let asks: Vec<_> = asks.filter(|(_, key)| !is_drawn(key)).collect();
        self.work.ask_drawn(&stored, asks);
        self.drawn_asked = keys;
    }

    pub(crate) fn picture_drawn(
        &mut self,
        key: DrawnKey,
        picture: Result<RgbImage, PictureProblem>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.drawn_asked.contains(&key) {
            return;
        }
        let shown = match picture {
            Ok(picture) => Shown::Ready(Arc::new(on_screen(&picture))),
            Err(problem) => Shown::Failed(problem),
        };
        let asked = &self.drawn_asked;
        let is_over =
            |old: &DrawnKey| old.is_like(&key) || !asked.iter().any(|asked| old.is_like(asked));
        for (_, old) in self.drawn.extract_if(.., |(old, _)| is_over(old)) {
            if let Shown::Ready(old) = old {
                cx.drop_image(old, Some(window));
            }
        }
        self.drawn.push((key, shown));
    }

    /// What is shown in place of a picture as it is. `Some(None)` while its black and white copy is
    /// drawn for the first time. Until a new stroke is drawn, the one before stays.
    pub(crate) fn shown_drawn(&self, picture: &ProjectPicture) -> Option<Option<&Shown>> {
        let key = self.drawn_key(picture)?;
        let own = self.drawn.iter().find(|(old, _)| old.is_like(&key));
        let shown = own.map(|(_, shown)| shown);
        (key.is_grey || shown.is_some()).then_some(shown)
    }

    pub(crate) fn is_drawing(&self) -> bool {
        let is_drawn = |key: &DrawnKey| self.drawn.iter().any(|(drawn, _)| drawn == key);
        !self.drawn_keys().iter().all(is_drawn)
    }
}
