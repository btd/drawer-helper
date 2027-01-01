//! What the user does while starting a project and outlining an area.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use gpui_kit::{Context, Focusable as _, PathPromptOptions, Window};
use paint_core::{
    edit::{Did, ProjectEdit},
    message::PictureProblem,
    mix::Mix,
    plan::{PictureInput, PictureKind, RecipeFrom, Step},
    project::ProjectPicture,
    projects::Stored,
};

use crate::{
    Desk, Shown,
    choosing::ADD_TO_MIX,
    drawing::{BRUSH, CORNER, Press},
    look, on_screen,
    state::{
        AreaColour, Around, Choosing, ColourProblem, Create, FileProblem, Mixing, NameProblem,
        OutlineProblem, Outlining, Part, Place, Ready, RefineProblem, StepProblem, TakeProblem,
        Tool, Unfit, label_of, parts_of,
    },
    work::{Ask, Change, Outcome, PaintId, PictureSize, Preview, ProjectChange, Sketch},
};

/// The picture that is outlined in.
pub const CANVAS: &str = "canvas";
pub(crate) const ADD_PICTURE: &str = "add-picture";
pub(crate) const FROM_MODEL: &str = "from-model";

/// What files are chosen for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Files {
    /// Colours are measured in it.
    Photo,
    /// Any colour is pointed at in it.
    Colour,
    /// A new project.
    Create,
    /// The open project, where a colour or an area is chosen in its pictures.
    Open,
}

fn file_name(file: &Path) -> String {
    let name = file.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

impl Desk {
    /// Shows the files of the computer.
    pub(crate) fn choose_files(
        &mut self,
        files: Files,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let prompt = match files {
            Files::Photo => "choose-photo",
            Files::Colour => "choose-picture",
            Files::Create | Files::Open => "add-picture",
        };
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: files == Files::Create,
            prompt: Some(self.words.get(prompt).into()),
        });
        cx.spawn_in(window, async move |desk, cx| {
            // Cancelled if the window was closed in the meantime.
            let Ok(chosen) = chosen.await else { return };
            // Fails only if the desk is gone.
            let _ = desk.update_in(cx, |desk, _, cx| {
                match chosen {
                    Ok(paths) => {
                        for path in paths.into_iter().flatten() {
                            desk.take_file(files, path, cx);
                        }
                    }
                    Err(error) => desk.no_dialog(files, error.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn no_dialog(&mut self, files: Files, detail: String) {
        match files {
            Files::Photo => {
                if let Some(refine) = &mut self.state.refine {
                    refine.problem = Some(RefineProblem::NoDialog(detail));
                }
            }
            Files::Colour | Files::Create | Files::Open => {
                self.file_problem(files, Some(FileProblem::NoDialog(detail)));
            }
        }
    }

    /// Uses a file of the computer.
    pub fn take_picture(&mut self, file: PathBuf, cx: &mut Context<Self>) {
        let files = match self.state.place {
            Place::Create => Files::Create,
            Place::Colour => Files::Colour,
            _ => Files::Open,
        };
        self.take_file(files, file, cx);
    }

    pub(crate) fn take_file(&mut self, files: Files, file: PathBuf, cx: &mut Context<Self>) {
        if files == Files::Photo {
            return self.open_photo(file, cx);
        }
        self.file_problem(files, None);
        if files == Files::Colour {
            self.opening = Some(file_name(&file));
            self.work.ask(Ask::OpenColour(file));
        } else {
            self.previewing.push_back(files);
            self.work.ask(Ask::Preview(file));
        }
        cx.notify();
    }

    pub(crate) fn file_problem(&mut self, files: Files, problem: Option<FileProblem>) {
        if files == Files::Colour {
            if let Some(any) = &mut self.state.any {
                any.problem = problem.map(ColourProblem::File);
            }
        } else if files == Files::Create {
            if let Some(create) = &mut self.state.create {
                create.file_problem = problem;
            }
        } else if let Some(step) = &mut self.state.step {
            step.problem = problem.map(StepProblem::File);
        } else if let Some(own) = self.state.outlining_mut() {
            own.problem = problem.map(OutlineProblem::File);
        } else if let Some(own) = self.state.brushing_mut() {
            own.problem = problem.map(OutlineProblem::File);
        } else {
            self.state.keeping.file_problem = problem;
        }
    }

    pub(crate) fn previewed(
        &mut self,
        preview: Result<Preview, PictureProblem>,
        cx: &mut Context<Self>,
    ) {
        let Some(files) = self.previewing.pop_front() else {
            return;
        };
        let preview = match preview {
            Ok(preview) => preview,
            Err(problem) => return self.file_problem(files, Some(FileProblem::Picture(problem))),
        };
        if files == Files::Create {
            let shown = Shown::Ready(Arc::new(on_screen(&preview.small)));
            let key = (preview.id.clone(), PictureSize::Small);
            self.pictures.entry(key).or_insert(shown);
            if let Some(create) = &mut self.state.create {
                create.add(preview.file, preview.id);
            }
            return;
        }
        let Some(stored) = self.stored() else { return };
        let pictures = &stored.project.pictures;
        // A copy that is damaged or missing is replaced by it.
        let large = self.pictures.get(&(preview.id.clone(), PictureSize::Large));
        let is_lost = matches!(large, Some(Shown::Failed(_)));
        if let Some(same) = pictures.iter().find(|p| p.id == preview.id && !is_lost) {
            let problem = FileProblem::Same(same.label.clone());
            self.show_picture(&preview.id, cx);
            return self.file_problem(files, Some(problem));
        }
        let name = file_name(&preview.file);
        let labels = pictures.iter().map(|p| p.label.as_str());
        let picture = PictureInput {
            label: label_of(&name, labels),
            file: Some(preview.file),
            model: None,
            kind: PictureKind::Reference,
        };
        let edit = ProjectEdit {
            add_pictures: vec![picture],
            ..Default::default()
        };
        let change = ProjectChange {
            seen: stored,
            touches: Vec::new(),
            change: Change::Edit(Box::new(edit)),
        };
        self.adding = self.change_project(change, cx);
    }

    /// Shows a picture that this change has added.
    pub(crate) fn picture_added(&mut self, number: u64, did: &[Did], cx: &mut Context<Self>) {
        if self.adding != Some(number) {
            return;
        }
        self.adding = None;
        let added = did.iter().find_map(|did| match did {
            Did::PictureAdded { label, .. } => Some(label),
            Did::SamePicture(same) => Some(&same.kept_as),
            _ => None,
        });
        let Some((stored, label)) = self.stored().zip(added) else {
            return;
        };
        let mut pictures = stored.project.pictures.iter();
        if let Some(picture) = pictures.find(|p| p.label == *label) {
            self.show_picture(&picture.id, cx);
        }
    }

    // New project

    pub fn start_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.create.is_none() {
            self.state.create = Some(Create::default());
            self.project_name
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
        self.go(Place::Create, window, cx);
        if self.state.place == Place::Create {
            self.project_name.focus_handle(cx).focus(window, cx);
        }
    }

    pub fn name_project(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let name = name.to_owned();
        self.project_name
            .update(cx, |input, cx| input.set_value(name, window, cx));
        self.project_name_changed(cx);
    }

    pub(crate) fn project_name_changed(&mut self, cx: &mut Context<Self>) {
        if let Some(create) = &mut self.state.create {
            create.name_problem = None;
            cx.notify();
        }
    }

    /// Whether the new project has a name that can be used. If not, it is asked for.
    pub(crate) fn has_project_name(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let name = self.project_name.read(cx).value();
        let problem = NameProblem::of(&name, self.state.project_names());
        if let Some(create) = &mut self.state.create {
            create.name_problem = problem;
        }
        if problem.is_some() {
            self.project_name.focus_handle(cx).focus(window, cx);
        }
        problem.is_none()
    }

    pub fn create_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.project_name.read(cx).value();
        let names: Vec<_> = self.state.project_names().map(str::to_owned).collect();
        let Some(create) = &mut self.state.create else {
            return;
        };
        let names = names.iter().map(String::as_str);
        if let Some(new) = create.ready(&name, names) {
            let number = self.state.next_number();
            if let Some(create) = &mut self.state.create {
                create.saving = Some(number);
            }
            self.work.ask(Ask::Create(number, new));
        } else if create.name_problem.is_some() {
            self.project_name.focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    pub(crate) fn project_created(
        &mut self,
        number: u64,
        outcome: Outcome<Arc<Stored>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.state.is_taking(number) && self.state.model.is_some() {
            if let Some(create) = &mut self.state.create {
                create.saving = None;
            }
            match outcome {
                Ok(stored) => {
                    let entered = self.state.create.take();
                    self.open_folder(&stored.folder(), window, cx);
                    self.state.model_created(entered, &stored);
                }
                Err(error) => self.state.view_refused(TakeProblem::Data(error)),
            }
            return;
        }
        if self.state.is_taking(number) {
            self.state.taking = None;
        }
        if let Some(stored) = self.state.created(number, outcome)
            && self.state.place == Place::Create
        {
            self.open_project(&stored.folder(), window, cx);
        }
    }

    // Outlining

    pub(crate) fn stored(&self) -> Option<Arc<Stored>> {
        let open = self.state.open.as_ref()?;
        open.loaded.as_ref().map(|l| l.stored.clone())
    }

    /// Outlines a new area, or this one.
    pub fn outline(&mut self, area: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        self.finish_note(window, cx);
        self.state.outline(area);
        self.outline_opened(window, cx);
        self.shown_changed(window, cx);
    }

    pub(crate) fn outline_opened(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(own) = self.state.outlining() else {
            return;
        };
        let (name, picture) = (own.name.clone(), own.picture.clone());
        self.area_name
            .update(cx, |input, cx| input.set_value(name, window, cx));
        self.outline_panel.set_offset(Default::default());
        self.show_picture(&picture, cx);
        look::focus_of(&CANVAS.into(), cx).focus(window, cx);
    }

    /// The picture that is shown while outlining, or while pointing at a colour.
    pub(crate) fn outline_picture(&self) -> Option<&ProjectPicture> {
        let id = if let Some(step) = &self.state.step {
            match step.choosing.as_ref()? {
                Choosing::Point(id) => id,
                Choosing::Paint | Choosing::Mix => return None,
            }
        } else {
            let outlined = self.state.outlining().map(|o| (&o.choosing, &o.picture));
            let brushed = || self.state.brushing().map(|o| (&o.choosing, &o.picture));
            match outlined.or_else(brushed)? {
                (Some(Choosing::Point(id)), _) => id,
                (_, picture) => picture,
            }
        };
        let open = self.state.open.as_ref()?;
        open.pictures().iter().find(|p| p.id == *id)
    }

    /// The picture to start pointing at a colour in: this one, unless it is of a model. `None` if
    /// there are only pictures of models.
    pub(crate) fn colour_picture(&self, wanted: Option<&str>) -> Option<String> {
        let pictures = self.state.open.as_ref()?.pictures();
        let mut coloured = pictures.iter().filter(|p| p.model.is_none());
        let first = coloured.clone().next()?;
        let wanted = coloured.find(|p| Some(p.id.as_str()) == wanted);
        Some(wanted.unwrap_or(first).id.clone())
    }

    /// The picture, or the button that adds one if there is none to point in.
    pub(crate) fn focus_pointing(&self, window: &mut Window, cx: &mut Context<Self>) {
        let target = match self.outline_picture() {
            Some(_) => CANVAS,
            None => ADD_PICTURE,
        };
        look::focus_of(&target.into(), cx).focus(window, cx);
    }

    /// Outlines in this picture, or points at a colour in it.
    pub fn show_picture(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(stored) = self.stored() else { return };
        if let Some(step) = &mut self.state.step {
            if let Some(Choosing::Point(shown)) = &mut step.choosing {
                id.clone_into(shown);
                self.view.reset();
                self.ask_pictures();
                cx.notify();
            }
            return;
        }
        if let Some(own) = self.state.brushing_mut() {
            if let Some(Choosing::Point(shown)) = &mut own.choosing {
                id.clone_into(shown);
            } else {
                id.clone_into(&mut own.picture);
            }
            self.view.reset();
            self.ask_pictures();
            cx.notify();
            return;
        }
        let Some(own) = self.state.outlining_mut() else {
            let picture = stored.project.pictures.iter().find(|p| p.id == id);
            if let Some((open, picture)) = self.state.open.as_mut().zip(picture) {
                open.pick_picture(&picture.label);
            }
            self.ask_pictures();
            cx.notify();
            return;
        };
        self.view.reset();
        if let Some(Choosing::Point(shown)) = &mut own.choosing {
            id.clone_into(shown);
        } else if let Some(picture) = stored.project.pictures.iter().find(|p| p.id == id)
            && let Some(ask) = own.show(&stored, picture)
        {
            self.work.sketch(ask);
        }
        self.ask_pictures();
        cx.notify();
    }

    pub(crate) fn sketch(
        &mut self,
        cx: &mut Context<Self>,
        act: impl FnOnce(&mut Outlining) -> Option<Sketch>,
    ) {
        if let Some(own) = self.state.outlining_mut().filter(|o| o.saving.is_none()) {
            if let Some(ask) = act(own) {
                self.work.sketch(ask);
            }
            cx.notify();
        }
    }

    pub(crate) fn mark_picture(&mut self, points: Vec<[f64; 2]>, cx: &mut Context<Self>) {
        let radius = self.view.radius(BRUSH);
        self.sketch(cx, |own| own.mark(points, radius));
    }

    /// A press on a place of the picture, as fractions of its sides.
    pub fn press_canvas(
        &mut self,
        at: [f64; 2],
        press: Press,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.state.step.is_some() {
            return self.point_step_at(at, cx);
        }
        if self.state.place == Place::Effect {
            return self.press_effect(at, window, cx);
        }
        let Some(own) = self.state.outlining() else {
            return;
        };
        if let Some(Choosing::Point(_)) = own.choosing {
            return self.point_at(at, window, cx);
        }
        if self.brushed_highlight(own).is_some() {
            return self.brush_over(&[at], cx);
        }
        if own.tool != Tool::Draw {
            return self.mark_picture(vec![at], cx);
        }
        let first = own.sheet().and_then(|s| s.corners.first());
        let is_first = first.is_some_and(|f| self.view.distance(*f, at) < CORNER);
        let closes = press == Press::Enter || (is_first && own.can_close());
        self.sketch(cx, |own| {
            if closes {
                return own.close_shape();
            }
            own.corner(at);
            None
        });
    }

    pub(crate) fn close_shape(&mut self, cx: &mut Context<Self>) {
        self.sketch(cx, Outlining::close_shape);
    }

    pub fn choose_tool(&mut self, tool: Tool, cx: &mut Context<Self>) {
        self.sketch(cx, |own| {
            own.tool = tool;
            None
        });
    }

    pub(crate) fn undo_mark(&mut self, cx: &mut Context<Self>) {
        self.sketch(cx, Outlining::undo);
    }

    pub(crate) fn area_name_changed(&mut self, cx: &mut Context<Self>) {
        let name = self.area_name.read(cx).value().to_string();
        if let Some(own) = self.state.outlining_mut()
            && own.name != name
        {
            own.name = name;
            own.name_problem = None;
            cx.notify();
        }
    }

    pub fn name_area(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let name = name.to_owned();
        self.area_name
            .update(cx, |input, cx| input.set_value(name, window, cx));
        self.area_name_changed(cx);
    }

    // The colour of the area

    pub fn choose_colour(
        &mut self,
        choosing: Option<Choosing>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.state.place == Place::Effect {
            return self.choose_effect_colour(choosing, window, cx);
        }
        let Some(own) = self.state.outlining_mut() else {
            return;
        };
        own.problem = None;
        own.choosing = choosing;
        own.mixing = None;
        match own.choosing {
            Some(Choosing::Paint) => self.ask_paint(window, cx),
            Some(Choosing::Mix) => {
                let mixing = self.start_of_mix();
                let is_choosing = mixing.is_choosing;
                if let Some(own) = self.state.outlining_mut() {
                    own.mixing = Some(mixing);
                }
                if is_choosing {
                    self.ask_paint(window, cx);
                } else {
                    look::focus_of(&ADD_TO_MIX.into(), cx).focus(window, cx);
                }
            }
            Some(Choosing::Point(_)) | None => {
                self.view.reset();
                self.focus_pointing(window, cx);
            }
        }
        self.outline_panel.set_offset(Default::default());
        self.ask_pictures();
        cx.notify();
    }

    /// An own mix starts from what the area is painted with now.
    fn start_of_mix(&self) -> Mixing {
        let Some(own) = self.state.outlining() else {
            return Mixing::new(Vec::new());
        };
        let of_area = |area: &str| {
            let base = self
                .plan_of(area)?
                .steps
                .iter()
                .find(|s| s.step == Step::Base)?;
            Some(Mixing::from(&base.result))
        };
        let mixing = match &own.colour {
            AreaColour::Mix(parts, _) => Some(Mixing::new(parts.clone())),
            AreaColour::Same(area) => of_area(area),
            AreaColour::Paint(paint) => {
                let known = self.state.paint(paint);
                let is_fit = known.is_some_and(|p| Unfit::of(p).is_none());
                let part = Part {
                    paint: paint.clone(),
                    drops: 1,
                };
                is_fit.then(|| Mixing::new(vec![part]))
            }
            AreaColour::Saved => own.opened.as_ref().and_then(|o| of_area(o.area.name())),
            AreaColour::Outlined | AreaColour::Point(_) => None,
        };
        mixing.unwrap_or_else(|| Mixing::new(Vec::new()))
    }

    /// The colour of the mix that is put together for the area.
    pub(crate) fn area_mix(&self, own: &Outlining) -> Option<Mix> {
        self.mix_of(own.mixing.as_ref())
    }

    pub(crate) fn mix_of(&self, mixing: Option<&Mixing>) -> Option<Mix> {
        let Some(Ok(paints)) = &self.state.shelf.paints else {
            return None;
        };
        mixing?.result(paints, None)
    }

    pub(crate) fn take_area_mix(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let own = self.state.outlining();
        let predicted = own.and_then(|o| self.area_mix(o)).map(|m| m.predicted);
        let own = self.state.outlining_mut();
        if own.is_some_and(|o| o.take_mix(predicted)) {
            self.colour_taken(window, cx);
        }
    }

    /// The picture shows the new colour, and the user can go on with the brush.
    fn colour_taken(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.outline_panel.set_offset(Default::default());
        look::focus_of(&CANVAS.into(), cx).focus(window, cx);
        self.ask_pictures();
        cx.notify();
    }

    /// The same colour as another area.
    pub fn take_colour_of(&mut self, area: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(own) = self.state.outlining_mut() {
            own.take_same(area);
            self.colour_taken(window, cx);
        }
    }

    /// Whether other areas with the same colour keep it when this one gets another.
    pub fn recolour_only_here(&mut self, is_only_here: bool, cx: &mut Context<Self>) {
        if let Some(own) = self.state.outlining_mut() {
            own.is_only_here = is_only_here;
            self.ask_pictures();
            cx.notify();
        }
    }

    fn point_at(&mut self, at: [f64; 2], window: &mut Window, cx: &mut Context<Self>) {
        let stored = self.stored();
        let picture = self.outline_picture().cloned();
        if let (Some(stored), Some(picture), Some(own)) =
            (stored, picture, self.state.outlining_mut())
        {
            let ask = own.point(&stored, &picture, at);
            self.work.sketch(ask);
            self.view.reset();
            look::focus_of(&CANVAS.into(), cx).focus(window, cx);
            cx.notify();
        }
    }

    pub(crate) fn take_area_paint(
        &mut self,
        paint: PaintId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_mixable = self.state.paint(&paint).is_none_or(|p| p.mixable);
        if let Some(own) = self.state.outlining_mut() {
            own.take_paint(paint, is_mixable);
            self.colour_taken(window, cx);
        }
    }

    pub(crate) fn take_outlined_colour(&mut self, cx: &mut Context<Self>) {
        if let Some(own) = self.state.outlining_mut() {
            own.take_outlined();
            self.ask_pictures();
            cx.notify();
        }
    }

    // Saving and leaving

    fn around(&self) -> Around {
        let Some(own) = self.state.outlining() else {
            return Around::default();
        };
        let paint_name = |paint| self.state.paint(paint).map(|p| p.name.clone());
        let (name, recipes) = match &own.colour {
            AreaColour::Paint(paint) => (paint_name(paint), Vec::new()),
            AreaColour::Mix(parts, _) => (None, vec![(Step::Base, parts.clone())]),
            AreaColour::Same(area) => {
                let steps = self.plan_of(area).into_iter().flat_map(|p| &p.steps);
                let chosen = steps.filter(|s| s.recipe_from != RecipeFrom::Tool);
                let recipes = chosen.filter_map(|s| {
                    let recipe = s.result.recommended.as_ref()?;
                    Some((s.step, parts_of(recipe)))
                });
                (Some(area.clone()), recipes.collect())
            }
            _ => (None, Vec::new()),
        };
        let area = own.opened.as_ref().map(|o| o.area.name());
        Around {
            name: name.unwrap_or_else(|| self.words.get("area-name")),
            recipes,
            alike: area.map(|a| self.state.alike(a)).unwrap_or_default(),
        }
    }

    /// Saves the area, as soon as its last mark is worked out.
    pub fn save_area(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let Some(stored) = self.stored() else { return };
        let around = self.around();
        let Some(own) = self.state.outlining_mut() else {
            return;
        };
        own.wants_save = own.is_waiting() && own.saving.is_none();
        if own.wants_save {
            return;
        }
        match own.ready(&stored, &around) {
            Ready::No => {
                if own.name_problem.is_some() {
                    self.area_name.focus_handle(cx).focus(window, cx);
                    look::follow_focus();
                }
            }
            Ready::Unchanged => self.go(Place::Project, window, cx),
            Ready::Save(change) => {
                let number = self.change_project(*change, cx);
                if let Some(own) = self.state.outlining_mut() {
                    own.saving = number;
                }
            }
        }
    }

    /// Saves if only an answer was missing for it.
    pub(crate) fn go_on_saving(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let own = self.state.outlining();
        if own.is_some_and(|o| o.wants_save && !o.is_waiting()) {
            self.save_area(window, cx);
        }
    }

    pub(crate) fn close_outlining(&mut self) {
        if let Some(id) = self.state.leave_outlining() {
            self.work.sketch(Sketch::Close(id));
        }
    }

    /// Escape: closes the choice of a colour, puts the brush for a highlight away, or leads back.
    pub(crate) fn leave_outline(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let own = self.state.outlining();
        let mixing = own.and_then(|o| o.mixing.as_ref());
        if mixing.is_some_and(|m| m.is_choosing && !m.parts.is_empty()) {
            self.keep_mix(window, cx);
        } else if own.is_some_and(|o| o.choosing.is_some()) {
            self.choose_colour(None, window, cx);
        } else if own.is_some_and(|o| self.brushed_highlight(o).is_some()) {
            self.brush_highlight(None, window, cx);
        } else if let Some(back) = self.state.back() {
            self.go(back, window, cx);
        }
    }
}
