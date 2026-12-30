//! Name, note, pictures and areas of the open project, and deleting it.

use gpui_kit::{Context, Div, ObjectFit, Role, Window, div, img, prelude::*, px};
use paint_core::{
    plan::PictureKind,
    project::{Project, ProjectArea, ProjectPicture},
};

use super::{column, row, told, warning};
use crate::{
    Desk, Shown,
    icons::IconName,
    keeping::{DELETE, KEEP, rename_id},
    look::{self, grey},
    outlining::Files,
    state::{Draft, Text},
    work::PictureSize,
};

/// More would make long lines of text.
const WIDTH: f32 = 640.0;
const PICTURE: f32 = 160.0;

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
        let field = look::field("new-name", label.clone(), &self.new_name, window, cx);
        let name = self.draft_part(Text::Name, "save-name", label, field, cx);
        let label = words.get("note-title");
        let field = look::text_field("new-note", label.clone(), &self.project_note, window, cx);
        let note = self.draft_part(Text::Note, "save-note", label, field, cx);
        let areas = open.areas();
        let order = (areas.len() > 1).then(|| self.order(areas, cx));
        let page = column()
            .gap_6()
            .p_6()
            .max_w(px(WIDTH))
            .children(self.last_change(open, cx))
            .child(name)
            .child(note)
            .child(self.project_pictures(&stored.project, window, cx))
            .children(order)
            .child(self.files(&stored.folder(), cx))
            .child(self.ending(&stored.project, cx));
        look::scroller("settings", &self.settings, page).flex_1()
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
            let save = look::icon_button(id, IconName::Save, self.words.get("save"), cx).on_click(
                cx.listener(move |desk, _, window, cx| desk.save_text(&text, window, cx)),
            );
            row().child(save)
        });
        column()
            .gap_1()
            .child(look::text(label))
            .child(field)
            .children(draft.and_then(|d| self.draft_problem(d)))
            .children(save)
    }

    pub(super) fn draft_problem(&self, draft: &Draft) -> Option<Div> {
        if let Some(problem) = draft.name_problem {
            return Some(self.name_problem(problem));
        }
        let problem = draft.problem.as_ref()?;
        Some(warning(told(self.words.data_error(problem))))
    }

    fn order(&self, areas: &[ProjectArea], cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let last = areas.len() - 1;
        let lines = areas.iter().enumerate().map(|(index, area)| {
            let button = |key: &'static str, icon: IconName, earlier: bool| {
                let name = area.name().to_owned();
                look::icon_button(format!("{key}-{name}"), icon, words.get(key), cx).on_click(
                    cx.listener(move |desk, _, window, cx| {
                        desk.move_area(&name, earlier, window, cx)
                    }),
                )
            };
            row()
                .gap_2()
                .py_1()
                .border_b_1()
                .border_color(grey(look::LINE))
                .child(look::text(area.name().to_owned()).flex_1())
                .children((index > 0).then(|| button("earlier", IconName::ArrowUp, true)))
                .children((index < last).then(|| button("later", IconName::ArrowDown, false)))
        });
        let lines: Vec<_> = lines.collect();
        let label = words.get("areas");
        column()
            .gap_2()
            .child(look::text(label.clone()))
            .child(look::dim(words.get("order-how")))
            .child(
                column()
                    .id("order")
                    .role(Role::List)
                    .aria_label(label)
                    .children(lines),
            )
    }

    fn project_pictures(&self, project: &Project, window: &Window, cx: &mut Context<Self>) -> Div {
        let pictures = project.pictures.iter();
        let pictures: Vec<_> = pictures.map(|p| self.own_picture(p, window, cx)).collect();
        let add = look::icon_button(
            "add-picture",
            IconName::Plus,
            self.words.get("add-picture"),
            cx,
        )
        .on_click(cx.listener(|desk, _, window, cx| desk.choose_files(Files::Open, window, cx)));
        column()
            .gap_4()
            .child(look::text(self.words.get("pictures")))
            .children(pictures)
            .children(self.picture_told())
            .child(
                row()
                    .flex_wrap()
                    .gap_2()
                    .child(add)
                    .child(self.model_button(cx)),
            )
    }

    fn own_picture(&self, own: &ProjectPicture, window: &Window, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let shown = self.pictures.get(&(own.id.clone(), PictureSize::Large));
        let picture = match shown {
            Some(Shown::Ready(image)) => Some(
                img(image.clone())
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            ),
            _ => None,
        };
        let problem = match shown {
            Some(Shown::Failed(problem)) => Some(warning(told(words.picture_problem(problem)))),
            _ => None,
        };
        let kinds = [
            ("kind-reference", PictureKind::Reference),
            ("kind-own", PictureKind::OwnModel),
            ("kind-progress", PictureKind::Progress),
        ];
        let kinds = kinds.map(|(key, kind)| {
            let picture = own.clone();
            look::choice(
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
            warning(look::text(words.with("picture-used", args)))
        });
        let about = column()
            .flex_1()
            .gap_2()
            .child(self.picture_title(own, window, cx))
            .children(own.model.as_ref().map(|m| self.about_view(m)))
            .children(problem)
            .child(look::named_choices(words.get("kind"), kinds))
            .children(refused);
        let frame = div()
            .flex_none()
            .size(px(PICTURE))
            .rounded(px(6.0))
            .overflow_hidden()
            .bg(grey(look::PANEL))
            .children(picture);
        let both = div().flex().items_start().gap_4();
        both.child(frame).child(about)
    }

    /// The name of a picture with what can be done with it, or the field to change it.
    fn picture_title(&self, own: &ProjectPicture, window: &Window, cx: &mut Context<Self>) -> Div {
        let words = &self.words;
        let text = Text::Picture(own.id.clone());
        if let Some(draft) = self.state.draft(&text) {
            let label = words.get("name");
            let field = look::field(
                "picture-name",
                label.clone(),
                &self.picture_name,
                window,
                cx,
            );
            let save =
                look::icon_button("save-picture-name", IconName::Save, words.get("save"), cx)
                    .on_click(cx.listener(move |desk, _, window, cx| {
                        desk.save_text(&text, window, cx);
                        desk.picture_named(&text, window, cx);
                    }));
            let cancel = look::button("cancel-picture-name", words.get("cancel"), cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.cancel_picture_name(window, cx)));
            return column()
                .gap_1()
                .child(look::text(label))
                .child(field)
                .children(self.draft_problem(draft))
                .child(row().gap_2().child(save).child(cancel));
        }
        let args = || [("picture", own.label.as_str().into())];
        let id = own.id.clone();
        let rename = look::control(
            rename_id(&own.label),
            words.with("rename-picture", args()),
            cx,
        )
        .flex()
        .child(look::icon_face(IconName::Pencil, words.get("rename")))
        .on_click(cx.listener(move |desk, _, window, cx| desk.rename_picture(&id, window, cx)));
        let picture = own.clone();
        let id = format!("remove-picture-{}", own.label);
        let remove = look::control(id, words.with("remove-picture", args()), cx)
            .flex()
            .child(look::icon_face(IconName::Trash, words.get("remove-place")))
            .on_click(cx.listener(move |desk, _, _, cx| desk.remove_picture(&picture, cx)));
        column()
            .gap_1()
            .child(look::text(own.label.clone()))
            .child(row().flex_wrap().gap_2().child(rename).child(remove))
    }

    fn files(&self, folder: &str, cx: &mut Context<Self>) -> Div {
        let folder = folder.to_owned();
        let show = look::icon_button(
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
        let finish = look::toggle("finish-project", words.get(key), is_finished, cx)
            .on_click(cx.listener(move |desk, _, _, cx| desk.finish_project(!is_finished, cx)));
        let part = column()
            .gap_4()
            .child(look::dim(words.get("finished-how")))
            .child(row().child(finish));
        if !self.state.keeping.asks_delete {
            let delete =
                look::icon_button(DELETE, IconName::Trash, words.get("delete-project"), cx)
                    .on_click(
                        cx.listener(|desk, _, window, cx| desk.delete_project(false, window, cx)),
                    );
            return part.child(row().pt_4().child(delete));
        }
        let args = [
            ("project", project.name.as_str().into()),
            ("pictures", project.pictures.len().into()),
        ];
        let delete = look::icon_button("delete-anyway", IconName::Trash, words.get("delete"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.delete_project(true, window, cx)));
        let keep = look::button(KEEP, words.get("keep-it"), cx)
            .on_click(cx.listener(|desk, _, window, cx| desk.keep_project(window, cx)));
        part.child(warning(
            column()
                .gap_3()
                .child(look::text(words.with("delete-asks", args)))
                .child(row().gap_2().child(delete).child(keep)),
        ))
    }
}
