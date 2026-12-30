//! A new project: its name and its pictures.

use gpui_kit::{Context, Div, ObjectFit, Window, div, img, prelude::*, px};

use super::{column, row, told, warning};
use crate::{
    Desk, Shown,
    icons::IconName,
    look::{self, grey},
    outlining::Files,
    state::{Create, FileProblem, NameProblem, NewPicture},
    words::Told,
    work::PictureSize,
};

const PICTURE: f32 = 160.0;

impl Desk {
    pub(super) fn name_problem(&self, problem: NameProblem) -> Div {
        let words = &self.words;
        warning(look::text(match problem {
            NameProblem::Missing => words.get("name-missing"),
            NameProblem::TooLong(most) => words.with("name-long", [("most", most.into())]),
            NameProblem::Used => words.get("name-used"),
        }))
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
        let field = look::field(
            "project-name",
            label.clone(),
            &self.project_name,
            window,
            cx,
        );
        let name = column()
            .gap_1()
            .max_w(px(560.0))
            .child(look::text(label))
            .child(field)
            .children(create.name_problem.map(|p| self.name_problem(p)));
        let pictures = create.pictures.iter().enumerate();
        let pictures = pictures.map(|(index, p)| self.new_picture(index, p, cx));
        let pictures: Vec<_> = pictures.collect();
        let opening = (!self.previewing.is_empty()).then(|| look::dim(words.get("loading")));
        let problem = create.file_problem.as_ref();
        let problem = problem.map(|p| warning(told(self.file_told(p))));
        let missing = create
            .needs_picture
            .then(|| warning(look::text(words.get("needs-picture"))));
        let add = look::icon_button("add-picture", IconName::Plus, words.get("add-picture"), cx)
            .on_click(
                cx.listener(|desk, _, window, cx| desk.choose_files(Files::Create, window, cx)),
            );
        let failed = create.failed.as_ref();
        let failed = failed.map(|e| warning(told(words.data_error(e))));
        let page = column()
            .gap_5()
            .p_6()
            .child(name)
            .child(
                column()
                    .gap_3()
                    .child(look::text(words.get("pictures-wanted")))
                    .child(div().flex().flex_wrap().gap_4().children(pictures))
                    .children(opening)
                    .children(problem)
                    .children(missing)
                    .child(
                        row()
                            .flex_wrap()
                            .gap_2()
                            .child(add)
                            .child(self.model_button(cx)),
                    ),
            )
            .children(failed)
            .child(self.create_button(create, cx));
        look::scroller("create", &self.create_page, page).flex_1()
    }

    fn create_button(&self, create: &Create, cx: &mut Context<Self>) -> Div {
        if create.saving.is_some() {
            return row().child(look::dim(self.words.get("creating")));
        }
        let button = look::main_button(
            "create-project",
            IconName::Check,
            self.words.get("create-project"),
            cx,
        )
        .on_click(cx.listener(|desk, _, window, cx| desk.create_project(window, cx)));
        row().child(button)
    }

    fn new_picture(&self, index: usize, picture: &NewPicture, cx: &mut Context<Self>) -> Div {
        let shown = self.pictures.get(&(picture.id.clone(), PictureSize::Small));
        let small = match shown {
            Some(Shown::Ready(image)) => Some(
                img(image.clone())
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            ),
            _ => None,
        };
        let args = [("picture", picture.label.as_str().into())];
        let label = self.words.with("remove-picture", args);
        let remove = look::control(format!("remove-picture-{index}"), label, cx)
            .flex()
            .child(look::icon_face(
                IconName::Trash,
                self.words.get("remove-place"),
            ))
            .on_click(cx.listener(move |desk, _, _, cx| {
                if let Some(create) = &mut desk.state.create {
                    create.remove(index);
                }
                cx.notify();
            }));
        column()
            .gap_2()
            .w(px(PICTURE))
            .child(
                div()
                    .size(px(PICTURE))
                    .rounded(px(6.0))
                    .overflow_hidden()
                    .bg(grey(look::PANEL))
                    .children(small),
            )
            .child(look::text(picture.label.clone()))
            .child(row().child(remove))
    }
}
