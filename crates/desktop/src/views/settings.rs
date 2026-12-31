//! Name, note, pictures and areas of the open project, and deleting it.

use gpui_kit::{Context, Div, Role, Window, div, prelude::*};
use paint_core::{
    plan::PictureKind,
    project::{Project, ProjectArea, ProjectPicture},
};

use super::{buttons, column, group, named, one_panel, row, warning};
use crate::{
    Desk, Shown,
    icons::IconName,
    keeping::{DELETE, KEEP, rename_id},
    look::{
        colours::thumbnail,
        elements::{
            button, button_shown_as, choice, field, heading, name, named_choices, normal, note,
            quiet_button, tall_field, toggle,
        },
        foundation::*,
    },
    outlining::Files,
    state::{Draft, Text},
    work::PictureSize,
};

impl Desk {
    pub(crate) fn settings_page(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let Some(open) = &self.state.open else {
            return div();
        };
        let Some(stored) = self.stored() else {
            return div();
        };
        let words = &self.words;
        let label = words.get("name");
        let field = field(
            "new-name",
            label.clone(),
            IconName::Pencil,
            &self.new_name,
            window,
            cx,
        );
        let name = self.draft_part(Text::Name, "save-name", label, field, cx);
        let label = words.get("note-title");
        let field = tall_field("new-note", label.clone(), &self.project_note, window, cx);
        let note = self.draft_part(Text::Note, "save-note", label, field, cx);
        let areas = open.areas();
        let order = (areas.len() > 1).then(|| self.order(areas, cx));
        let page = column()
            .gap(APART)
            .children(self.last_change(open, cx))
            .child(name)
            .child(note)
            .child(self.project_pictures(&stored.project, window, cx))
            .children(order)
            .child(self.files(&stored.folder(), cx))
            .child(self.ending(&stored.project, cx));
        one_panel("settings", &self.settings, page)
    }

    /// A text with its own button to save it, as soon as it is changed.
    fn draft_part(
        &self,
        text: Text,
        id: &'static str,
        label: String,
        field: Div,
        cx: &mut Context<Self>,
    ) -> Div {
        let draft = self.state.draft(&text);
        let is_touched = draft.is_some_and(|d| self.is_touched(d, cx));
        let save = is_touched.then(|| {
            let save = button(id, IconName::Save, self.words.get("save"), cx).on_click(
                cx.listener(move |desk, _, window, cx| desk.save_text(&text, window, cx)),
            );
            row().child(save)
        });
        group()
            .child(named(label, field))
            .children(draft.and_then(|d| self.draft_problem(d)))
            .children(save)
    }

    pub(super) fn draft_problem(&self, draft: &Draft) -> Option<Div> {
        if let Some(problem) = draft.name_problem {
            return Some(self.name_problem(problem));
        }
        let problem = draft.problem.as_ref()?;
        Some(warning(self.words.data_error(problem), vec![]))
    }

    fn order(&self, areas: &[ProjectArea], cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let last = areas.len() - 1;
        let lines = areas.iter().enumerate().map(|(index, area)| {
            let button = |key: &'static str, icon: IconName, earlier: bool| {
                let name = area.name().to_owned();
                button(format!("{key}-{name}"), icon, words.get(key), cx).on_click(cx.listener(
                    move |desk, _, window, cx| desk.move_area(&name, earlier, window, cx),
                ))
            };
            row()
                .gap(GROUP)
                .child(normal(area.name().to_owned()).flex_1())
                .children((index > 0).then(|| button("earlier", IconName::ArrowUp, true)))
                .children((index < last).then(|| button("later", IconName::ArrowDown, false)))
        });
        let lines: Vec<_> = lines.collect();
        let label = words.get("areas");
        group()
            .child(heading(label.clone()))
            .child(note(words.get("order-how")))
            .child(
                column()
                    .gap(TIGHT)
                    .id("order")
                    .role(Role::List)
                    .aria_label(label)
                    .children(lines),
            )
    }

    fn project_pictures(&self, project: &Project, window: &Window, cx: &mut Context<Self>) -> Div {
        let pictures = project.pictures.iter();
        let pictures: Vec<_> = pictures.map(|p| self.own_picture(p, window, cx)).collect();
        let add = button(
            "add-picture",
            IconName::Plus,
            self.words.get("add-picture"),
            cx,
        )
        .on_click(cx.listener(|desk, _, window, cx| desk.choose_files(Files::Open, window, cx)));
        column()
            .gap(AROUND)
            .child(heading(self.words.get("pictures")))
            .children(pictures)
            .children(self.picture_told())
            .child(buttons().child(add).child(self.model_button(cx)))
    }

    fn own_picture(&self, own: &ProjectPicture, window: &Window, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let shown = self.pictures.get(&(own.id.clone(), PictureSize::Large));
        let problem = match shown {
            Some(Shown::Failed(problem)) => Some(warning(words.picture_problem(problem), vec![])),
            _ => None,
        };
        let kinds = [
            ("kind-reference", PictureKind::Reference),
            ("kind-own", PictureKind::OwnModel),
            ("kind-progress", PictureKind::Progress),
        ];
        let kinds = kinds.map(|(key, kind)| {
            let picture = own.clone();
            choice(
                format!("{key}-{}", own.label),
                words.get(key),
                own.kind == kind,
                cx,
            )
            .on_click(cx.listener(move |desk, _, _, cx| desk.set_kind(&picture, kind, cx)))
        });
        let refused = self.state.keeping.refused.as_ref();
        let refused = refused.filter(|(id, _)| *id == own.id).map(|(_, areas)| {
            let areas = words.list(areas).into();
            let args = [("picture", own.label.as_str().into()), ("areas", areas)];
            warning(words.with("picture-used", args), vec![])
        });
        let about = column()
            .flex_1()
            .gap(GROUP)
            .child(self.picture_title(own, window, cx))
            .children(own.model.as_ref().map(|m| self.about_view(m)))
            .children(problem)
            .child(named_choices(words.get("kind"), kinds))
            .children(refused);
        let both = div().flex().items_start().gap(AROUND);
        let frame = thumbnail(self.small_picture(&own.id));
        both.child(frame).child(about)
    }

    /// The name of a picture with what can be done with it, or the field to change it.
    fn picture_title(&self, own: &ProjectPicture, window: &Window, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let text = Text::Picture(own.id.clone());
        if let Some(draft) = self.state.draft(&text) {
            let label = words.get("name");
            let field = field(
                "picture-name",
                label.clone(),
                IconName::Pencil,
                &self.picture_name,
                window,
                cx,
            );
            let save = button("save-picture-name", IconName::Save, words.get("save"), cx).on_click(
                cx.listener(move |desk, _, window, cx| {
                    desk.save_text(&text, window, cx);
                    desk.picture_named(&text, window, cx);
                }),
            );
            let cancel = button("cancel-picture-name", IconName::X, words.get("cancel"), cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.cancel_picture_name(window, cx)));
            return group()
                .child(named(label, field))
                .children(self.draft_problem(draft))
                .child(row().gap(GROUP).child(save).child(cancel));
        }
        let args = || [("picture", own.label.as_str().into())];
        let id = own.id.clone();
        let rename = button_shown_as(
            rename_id(&own.label),
            IconName::Pencil,
            words.with("rename-picture", args()),
            words.get("rename"),
            cx,
        )
        .on_click(cx.listener(move |desk, _, window, cx| desk.rename_picture(&id, window, cx)));
        let picture = own.clone();
        let id = format!("remove-picture-{}", own.label);
        let label = words.with("remove-picture", args());
        let remove = button_shown_as(id, IconName::Trash, label, words.get("remove-place"), cx)
            .on_click(cx.listener(move |desk, _, _, cx| desk.remove_picture(&picture, cx)));
        column()
            .gap(TIGHT)
            .child(name(own.label.clone()))
            .child(buttons().child(rename).child(remove))
    }

    fn files(&self, folder: &str, cx: &mut Context<Self>) -> Div {
        let folder = folder.to_owned();
        let show = button(
            "show-in-folder",
            IconName::Folder,
            self.words.get("show-in-folder"),
            cx,
        )
        .on_click(cx.listener(move |desk, _, _, cx| desk.show_folder(&folder, cx)));
        row().child(show)
    }

    /// Finishing and deleting.
    fn ending(&self, project: &Project, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let is_finished = project.finished;
        let key = if is_finished {
            "is-finished"
        } else {
            "mark-finished"
        };
        let finish = toggle("finish-project", words.get(key), is_finished, cx)
            .on_click(cx.listener(move |desk, _, _, cx| desk.finish_project(!is_finished, cx)));
        let part = column()
            .gap(AROUND)
            .child(note(words.get("finished-how")))
            .child(row().child(finish));
        if !self.state.keeping.asks_delete {
            let delete = button(DELETE, IconName::Trash, words.get("delete-project"), cx).on_click(
                cx.listener(|desk, _, window, cx| desk.delete_project(false, window, cx)),
            );
            return part.child(row().child(delete));
        }
        let args = [
            ("project", project.name.as_str().into()),
            ("pictures", project.pictures.len().into()),
        ];
        let delete = quiet_button("delete-anyway", IconName::Trash, words.get("delete"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.delete_project(true, window, cx)));
        let keep = quiet_button(KEEP, IconName::X, words.get("keep-it"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.keep_project(window, cx)));
        part.child(warning(words.with("delete-asks", args), vec![delete, keep]))
    }
}
