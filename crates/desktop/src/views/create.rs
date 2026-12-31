//! A new project: its name and its pictures.

use gpui_kit::{Context, Div, Window, div, prelude::*};

use super::{buttons, column, group, named, one_panel, row, warning};
use crate::{
    Desk,
    icons::IconName,
    look::{
        colours::thumbnail,
        elements::{button, button_shown_as, field, main_button, normal, note},
        foundation::*,
    },
    outlining::Files,
    state::{Create, FileProblem, NameProblem, NewPicture},
    words::Told,
};

impl Desk {
    pub(super) fn name_problem(&self, problem: NameProblem) -> Div {
        let words = &self.words;
        warning(
            match problem {
                NameProblem::Missing => words.get("name-missing"),
                NameProblem::TooLong(most) => words.with("name-long", [("most", most.into())]),
                NameProblem::Used => words.get("name-used"),
            },
            vec![],
        )
    }

    pub(super) fn file_told(&self, problem: &FileProblem) -> Told {
        let words = &self.words;
        match problem {
            FileProblem::Picture(problem) => words.picture_problem(problem),
            FileProblem::Same(name) => {
                let args = [("name", name.as_str().into())];
                words.with("picture-there", args).into()
            }
            FileProblem::NoDialog(detail) => Told {
                text: words.get("no-dialog"),
                detail: Some(detail.clone()),
            },
        }
    }

    pub(crate) fn create_page(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let Some(create) = &self.state.create else {
            return div();
        };
        let words = &self.words;
        let label = words.get("name");
        let field = field(
            "project-name",
            label.clone(),
            IconName::Pencil,
            &self.project_name,
            window,
            cx,
        );
        let name = group()
            .child(named(label, field))
            .children(create.name_problem.map(|p| self.name_problem(p)));
        let pictures = create.pictures.iter().enumerate();
        let pictures = pictures.map(|(index, p)| self.new_picture(index, p, cx));
        let pictures: Vec<_> = pictures.collect();
        let opening = (!self.previewing.is_empty()).then(|| note(words.get("loading")));
        let problem = create.file_problem.as_ref();
        let problem = problem.map(|p| warning(self.file_told(p), vec![]));
        let missing = create
            .needs_picture
            .then(|| warning(words.get("needs-picture"), vec![]));
        let add = button("add-picture", IconName::Plus, words.get("add-picture"), cx).on_click(
            cx.listener(|desk, _, window, cx| desk.choose_files(Files::Create, window, cx)),
        );
        let failed = create.failed.as_ref();
        let failed = failed.map(|e| warning(words.data_error(e), vec![]));
        let page = column()
            .gap(AROUND)
            .child(name)
            .child(
                group()
                    .child(normal(words.get("pictures-wanted")))
                    .child(div().flex().flex_wrap().gap(AROUND).children(pictures))
                    .children(opening)
                    .children(problem)
                    .children(missing)
                    .child(buttons().child(add).child(self.model_button(cx))),
            )
            .children(failed)
            .child(self.create_button(create, cx));
        one_panel("create", &self.create_page, page)
    }

    fn create_button(&self, create: &Create, cx: &mut Context<Self>) -> Div {
        if create.saving.is_some() {
            return row().child(note(self.words.get("creating")));
        }
        let button = main_button(
            "create-project",
            IconName::Check,
            self.words.get("create-project"),
            cx,
        )
        .on_click(cx.listener(|desk, _, window, cx| desk.create_project(window, cx)));
        row().child(button)
    }

    fn new_picture(&self, index: usize, picture: &NewPicture, cx: &mut Context<Self>) -> Div {
        let args = [("picture", picture.label.as_str().into())];
        let label = self.words.with("remove-picture", args);
        let shown = self.words.get("remove-place");
        let id = format!("remove-picture-{index}");
        let remove = button_shown_as(id, IconName::Trash, label, shown, cx).on_click(cx.listener(
            move |desk, _, _, cx| {
                if let Some(create) = &mut desk.state.create {
                    create.remove(index);
                }
                cx.notify();
            },
        ));
        group()
            .w(THUMBNAIL)
            .child(thumbnail(self.small_picture(&picture.id)))
            .child(normal(picture.label.clone()))
            .child(row().child(remove))
    }
}
