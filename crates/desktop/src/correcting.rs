//! What the user changes in a saved project: marks, notes, the order of areas.

use gpui_kit::{Context, Focusable as _, Window};
use paint_core::{
    edit::ProjectEdit,
    plan::Step,
    project::{StepAt, StepRef},
    replan::Replan,
};

use crate::{
    Desk, look,
    state::{Draft, Place, Text},
    work::{Change, ProjectChange, Touched},
};

impl Desk {
    /// Marks one step of an area, or all of them.
    pub fn mark(&mut self, area: &str, step: Option<Step>, done: bool, cx: &mut Context<Self>) {
        let Some(seen) = self.stored() else { return };
        let mut areas = seen.project.areas.iter();
        let Some(own) = areas.find(|a| a.name() == area) else {
            return;
        };
        let steps = own.steps.iter().map(|s| s.step);
        let touches = steps.filter(|s| step.is_none_or(|own| own == *s)).map(|s| {
            Touched::Step(StepAt {
                area: area.to_owned(),
                step: s,
            })
        });
        let touches = touches.collect();
        let steps = vec![StepRef {
            area: area.to_owned(),
            step,
        }];
        let (done, not_done) = if done {
            (steps, vec![])
        } else {
            (vec![], steps)
        };
        let edit = ProjectEdit {
            done,
            not_done,
            ..Default::default()
        };
        self.change_project(
            ProjectChange {
                seen,
                touches,
                change: Change::Edit(Box::new(edit)),
            },
            cx,
        );
    }

    // Texts

    fn typed(&self, text: &Text, cx: &Context<Self>) -> String {
        match text {
            Text::Name => self.new_name.read(cx).value().to_string(),
            Text::Note => self.project_note.read(cx).value().to_string(),
            Text::AreaNote(_) => self.area_note.read(cx).value().to_string(),
            Text::Picture(_) => self.picture_name.read(cx).value().to_string(),
        }
    }

    fn show_text(&self, of: &Text, text: String, window: &mut Window, cx: &mut Context<Self>) {
        match of {
            Text::Name => self
                .new_name
                .update(cx, |input, cx| input.set_value(text, window, cx)),
            Text::Note => self
                .project_note
                .update(cx, |input, cx| input.set_value(text, window, cx)),
            Text::AreaNote(_) => self
                .area_note
                .update(cx, |input, cx| input.set_value(text, window, cx)),
            Text::Picture(_) => self
                .picture_name
                .update(cx, |input, cx| input.set_value(text, window, cx)),
        }
    }

    /// Whether the user changed this text and did not save it.
    pub(crate) fn is_touched(&self, draft: &Draft, cx: &Context<Self>) -> bool {
        draft.is_touched(&self.typed(&draft.text, cx))
    }

    pub(crate) fn start_draft(&mut self, text: Text, window: &mut Window, cx: &mut Context<Self>) {
        let Some(stored) = self.stored() else { return };
        self.show_text(&text, text.of(&stored.project), window, cx);
        self.state.drafts.push(Draft::new(text, &stored));
    }

    /// Texts that the user has not touched follow the project.
    pub(crate) fn follow_drafts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(stored) = self.stored() else { return };
        let typed = self.state.drafts.iter().map(|d| self.typed(&d.text, cx));
        let typed: Vec<_> = typed.collect();
        let mut new = Vec::new();
        for (draft, typed) in self.state.drafts.iter_mut().zip(typed) {
            if let Some(text) = draft.follow(&typed, &stored) {
                new.push((draft.text.clone(), text));
            }
        }
        for (of, text) in new {
            self.show_text(&of, text, window, cx);
        }
    }

    pub fn save_text(&mut self, text: &Text, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let Some(stored) = self.stored() else { return };
        let typed = self.typed(text, cx);
        let names: Vec<_> = match text {
            Text::Picture(id) => {
                let others = stored.project.pictures.iter().filter(|p| p.id != *id);
                others.map(|p| p.label.clone()).collect()
            }
            _ => {
                let own = &stored.project.name;
                let others = self.state.project_names().filter(|n| n != own);
                others.map(str::to_owned).collect()
            }
        };
        let Some(draft) = self.state.draft_mut(text) else {
            return;
        };
        let others = names.iter().map(String::as_str);
        if let Some(change) = draft.ready(&typed, &stored, others) {
            let number = self.change_project(change, cx);
            if let Some(draft) = self.state.draft_mut(text) {
                draft.saving = number;
            }
            // The button is gone as soon as it is saved.
            match text {
                Text::Name => self.new_name.focus_handle(cx).focus(window, cx),
                Text::Note => self.project_note.focus_handle(cx).focus(window, cx),
                Text::AreaNote(_) | Text::Picture(_) => {}
            }
        } else if draft.name_problem.is_some() {
            let field = match text {
                Text::Picture(_) => &self.picture_name,
                _ => &self.new_name,
            };
            field.focus_handle(cx).focus(window, cx);
        } else if text.is_opened() && draft.saving.is_none() {
            self.state.close_text(text);
        }
    }

    /// Opens the note of an area. Another one that is still open is saved.
    pub fn write_note(&mut self, area: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.finish_note(window, cx);
        self.start_draft(Text::AreaNote(area.to_owned()), window, cx);
        self.area_note.focus_handle(cx).focus(window, cx);
        look::follow_focus();
        cx.notify();
    }

    /// Saves the note that is being written, and closes it.
    pub(crate) fn finish_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = self.state.note_draft().map(|d| d.text.clone()) {
            self.save_text(&text, window, cx);
            self.state.close_note();
        }
    }

    /// Saves every text that is not saved yet, because its project is left.
    pub(crate) fn finish_texts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let texts = self.state.drafts.iter().map(|d| d.text.clone());
        for text in texts.collect::<Vec<_>>() {
            self.save_text(&text, window, cx);
        }
    }

    pub(crate) fn cancel_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.close_note();
        look::focus_of(&NOTE_BUTTON.into(), cx).focus(window, cx);
        look::follow_focus();
        cx.notify();
    }

    // Settings

    pub fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for text in [Text::Name, Text::Note] {
            if self.state.draft_mut(&text).is_none() {
                self.start_draft(text, window, cx);
            }
        }
        self.settings.set_offset(Default::default());
        self.go(Place::Settings, window, cx);
    }

    /// Moves an area to another place in the list.
    pub fn move_area(
        &mut self,
        name: &str,
        earlier: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(seen) = self.stored() else { return };
        let names = seen.project.areas.iter().map(|a| a.name().to_owned());
        let mut order: Vec<_> = names.collect();
        let Some(from) = order.iter().position(|n| n == name) else {
            return;
        };
        let to = if earlier {
            from.checked_sub(1)
        } else {
            Some(from + 1)
        };
        let Some(to) = to.filter(|to| *to < order.len()) else {
            return;
        };
        order.swap(from, to);
        // The pressed button is gone at the end of the list.
        if to == 0 || to + 1 == order.len() {
            let id = format!("{}-{name}", if earlier { "later" } else { "earlier" });
            look::focus_of(&id.into(), cx).focus(window, cx);
        }
        let plan = Replan {
            order,
            ..Default::default()
        };
        self.change_project(
            ProjectChange {
                seen,
                touches: vec![Touched::Order],
                change: Change::Plan(Box::new(plan)),
            },
            cx,
        );
    }

    // Removing an area

    /// Removes the area that is outlined. Asks first if something in it is done.
    pub fn remove_area(&mut self, is_sure: bool, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let Some(stored) = self.stored() else { return };
        let Some(own) = self.state.outlining_mut() else {
            return;
        };
        own.refresh(&stored);
        own.asks_removal = !is_sure && !own.done().is_empty();
        if own.asks_removal {
            self.outline_panel.set_offset(Default::default());
            look::focus_of(&KEEP_AREA.into(), cx).focus(window, cx);
        } else if own.saving.is_none()
            && let Some(change) = own.removal(is_sure)
        {
            let number = self.change_project(change, cx);
            if let Some(own) = self.state.outlining_mut() {
                own.saving = number;
            }
        }
    }

    pub fn keep_area(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(own) = self.state.outlining_mut() {
            own.asks_removal = false;
            look::focus_of(&REMOVE_AREA.into(), cx).focus(window, cx);
            look::follow_focus();
            cx.notify();
        }
    }
}

pub(crate) const NOTE_BUTTON: &str = "write-note";
pub(crate) const REMOVE_AREA: &str = "remove-area";
pub(crate) const KEEP_AREA: &str = "keep-area";
