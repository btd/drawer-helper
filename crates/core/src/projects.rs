//! Folders of saved projects: one readable JSON file and copies of the pictures in each. Knows
//! nothing about recipes.

use std::{
    cmp::Reverse,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    advice::{Ingredient, is_measured, predict},
    catalogue::{ColourUsed, ResolvedPaint},
    colour::{Lab, delta_e},
    file::DataFile,
    highlights::{Found, Suggestion, share_in},
    message::{PictureProblem, Problem},
    mixer::KubelkaMunk,
    model::Shape,
    photo::{Picture, sha256},
    plan::{Labelled, OfModel, Pictures, same_name},
    project::{
        Project, ProjectArea, ProjectPicture, SavedIngredient, SavedRecipe, Shelf, StepAt,
        check_name, group, today,
    },
    relief::Relief,
    replacements::Needed,
    swatches::{MixKey, Part, mix_key},
};

pub use crate::file::DataError;

const LONGEST_SLUG: usize = 40;

/// The label of a picture, and the picture if areas are measured in it.
pub type OpenedPicture = (String, Result<Option<Picture>, PictureProblem>);

/// A project as it was read.
#[derive(Clone, Debug)]
pub struct Stored {
    pub project: Project,
    /// Changes with every change of the file, also one by hand.
    pub revision: String,
    folder: PathBuf,
}

#[derive(Clone, Debug)]
pub struct Damaged {
    pub file: String,
    pub problem: String,
}

#[derive(Clone, Debug, Default)]
pub struct Listing {
    /// Unfinished projects first, then the last changed first.
    pub projects: Vec<Stored>,
    pub damaged: Vec<Damaged>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deleted {
    pub name: String,
    pub pictures: usize,
    /// Files that the program did not put there.
    pub left: Vec<String>,
}

/// What a project with the same name must allow before it is replaced.
#[derive(Clone, Debug)]
pub struct Replace {
    pub revision: String,
    pub lose_done: bool,
}

/// A paint with the steps it is for.
#[derive(Clone, Debug)]
pub struct ProjectWant {
    pub paint: ResolvedPaint,
    /// Name of the project and the step.
    pub needed_for: Vec<(String, StepAt)>,
}

/// A mix that open steps use, of paints that are all owned.
#[derive(Clone, Debug)]
pub struct ProjectMix {
    pub ingredients: Vec<Ingredient>,
    /// With what is known about the paints now.
    pub predicted: Lab,
    /// Exactly this mix was painted and measured.
    pub measured: bool,
    /// Delta E to the colour of the step that it fits best.
    pub distance: f64,
    /// Name of the project and the step.
    pub needed_for: Vec<(String, StepAt)>,
}

impl ProjectMix {
    fn of(recipe: &SavedRecipe, aim: Lab, shelf: &Shelf<'_>) -> Option<Self> {
        let part = |i: &SavedIngredient| {
            let (paint, drops) = (shelf.find(&i.paint), i.drops);
            (paint.owned && paint.mixable).then_some(Ingredient { paint, drops })
        };
        let parts = recipe.ingredients.iter().map(part);
        let ingredients: Vec<_> = parts.collect::<Option<_>>()?;
        let [first, others @ ..] = ingredients.as_slice() else {
            return None;
        };
        if others.is_empty() || !others.iter().all(|i| first.paint.mixes_with(&i.paint)) {
            return None;
        }
        let predicted = predict(&KubelkaMunk, &ingredients)?;
        Some(Self {
            measured: is_measured(&ingredients),
            distance: delta_e(predicted, aim),
            predicted,
            ingredients,
            needed_for: Vec::new(),
        })
    }

    /// The names of the projects, each once.
    pub fn projects(&self) -> Vec<&str> {
        names_of_projects(&self.needed_for)
    }

    /// The place of the one that is worth measuring first: the nearest that is not measured.
    pub fn proposed(mixes: &[Self]) -> Option<usize> {
        let open = mixes.iter().enumerate().filter(|(_, m)| !m.measured);
        let nearest = open.min_by(|(_, a), (_, b)| a.distance.total_cmp(&b.distance));
        nearest.map(|(at, _)| at)
    }
}

fn names_of_projects(steps: &[(String, StepAt)]) -> Vec<&str> {
    let mut names: Vec<_> = steps.iter().map(|(p, _)| p.as_str()).collect();
    names.dedup();
    names
}

impl ProjectWant {
    /// The names of the projects, each once.
    pub fn projects(&self) -> Vec<&str> {
        names_of_projects(&self.needed_for)
    }
}

#[derive(Clone, Debug, Default)]
pub struct ProjectShopping {
    pub needed: Vec<ProjectWant>,
    pub optional: Vec<ProjectWant>,
    /// How many projects were read.
    pub projects: usize,
    pub not_read: Vec<Damaged>,
}

/// An open step that needs a paint.
#[derive(Clone, Debug, PartialEq)]
pub struct NeedingStep {
    pub project: String,
    pub at: StepAt,
    pub wanted: Needed,
}

/// A project in the state that someone saw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub name: String,
    pub revision: String,
}

#[derive(Clone, Debug, Default)]
pub struct Needing {
    pub steps: Vec<NeedingStep>,
    /// The projects of the steps.
    pub projects: Vec<Seen>,
    pub not_read: Vec<Damaged>,
}

#[derive(Clone, Debug)]
pub struct ProjectStore {
    data_folder: PathBuf,
    folder: PathBuf,
}

/// Both states of a project whose last change was taken back.
#[derive(Clone, Debug)]
pub struct Undone {
    pub before: Stored,
    pub after: Stored,
}

const UNDO_VERSION: u64 = 1;

/// What `undo.json` holds.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LastChange {
    version: u64,
    /// Revision that the change led to.
    after: String,
    /// The complete former file.
    project: String,
}

fn revision(bytes: &[u8]) -> String {
    sha256(bytes)[..12].to_owned()
}

fn request(message: String) -> DataError {
    DataError::Request(Problem::Call(message))
}

impl Stored {
    fn at(folder: PathBuf, bytes: &[u8], project: Project) -> Self {
        Self {
            project,
            revision: revision(bytes),
            folder,
        }
    }

    /// Name of its folder. It stays when the project is renamed.
    pub fn folder(&self) -> String {
        let name = self.folder.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    }

    pub fn seen(&self) -> Seen {
        Seen {
            name: self.project.name.clone(),
            revision: self.revision.clone(),
        }
    }

    /// The file with the plan. The pictures are beside it.
    pub fn file(&self) -> PathBuf {
        self.folder.join("project.json")
    }

    pub fn check_revision(&self, revision: &str) -> Result<(), DataError> {
        if self.revision == revision.trim() {
            return Ok(());
        }
        Err(changed(&self.project.name))
    }

    fn picture_file(&self, picture: &ProjectPicture) -> PathBuf {
        self.folder.join("pictures").join(&picture.file)
    }

    /// Opens the copy of a picture. The error names the file and what is wrong.
    pub fn open_picture(&self, picture: &ProjectPicture) -> Result<Picture, PictureProblem> {
        let opened = Picture::open(&self.picture_file(picture));
        match opened {
            Ok(opened) if opened.id == picture.id => Ok(opened),
            Err(problem) => Err(self.check_copy(picture).err().unwrap_or(problem)),
            Ok(_) => Err(self.damaged(picture)),
        }
    }

    /// Width and height of a picture, without opening it.
    pub fn picture_size(&self, picture: &ProjectPicture) -> Option<(u32, u32)> {
        Picture::size_of(&self.picture_file(picture))
    }

    /// What is seen in a picture of a model. `None` for other pictures.
    pub fn open_shape(&self, picture: &ProjectPicture) -> Result<Option<Shape>, PictureProblem> {
        let Some((model, name)) = picture.model.as_ref().zip(picture.shape_file()) else {
            return Ok(None);
        };
        let path = self.folder.join("pictures").join(name);
        let file = path.display().to_string();
        let bytes = fs::read(&path).map_err(|e| PictureProblem::ShapeMissing {
            file: file.clone(),
            detail: Some(e.to_string()),
        })?;
        let shape = Some(&bytes).filter(|b| sha256(b) == model.shape);
        let shape = shape.and_then(|bytes| Shape::read(bytes).ok());
        let changed = PictureProblem::ShapeMissing { file, detail: None };
        shape.map(Some).ok_or(changed)
    }

    /// Where highlights lie in a picture of a model. `None` for other pictures, and if the shape
    /// cannot be read any more.
    pub fn relief(&self, picture: &ProjectPicture) -> Option<Relief> {
        let shape = self.open_shape(picture).ok()??;
        let zoom = picture.model.as_ref()?.zoom.unwrap_or(1.0);
        Some(Relief::of_shape(&shape, zoom))
    }

    /// Which highlights suit a saved area. `size` is that of its picture.
    pub fn suggestion(
        &self,
        area: &ProjectArea,
        picture: &ProjectPicture,
        size: (u32, u32),
        is_special: bool,
    ) -> Suggestion {
        let input = &area.input;
        let shape = self.open_shape(picture).ok().flatten();
        let zoom = picture.model.as_ref().and_then(|m| m.zoom).unwrap_or(1.0);
        let found = shape.and_then(|shape| Found::of(&shape, zoom, &input.outlines));
        let measured = || {
            let others = self.project.areas.iter();
            let others = others.filter(|a| a.name() != area.name());
            let others = others.filter(|a| a.input.picture.as_ref() == Some(&picture.label));
            let others: Vec<_> = others.map(|a| a.input.outlines.clone()).collect();
            share_in(size, &input.outlines, &others)
        };
        let share = input
            .share
            .or_else(|| measured().filter(|_| found.is_none()));
        Suggestion::of(is_special, share, input.surface, found)
    }

    fn damaged(&self, picture: &ProjectPicture) -> PictureProblem {
        PictureProblem::CopyChanged {
            file: self.picture_file(picture).display().to_string(),
        }
    }

    /// Checks a copy without decoding it.
    pub(crate) fn check_copy(&self, picture: &ProjectPicture) -> Result<(), PictureProblem> {
        let file = self.picture_file(picture);
        match fs::read(&file) {
            Ok(bytes) if sha256(&bytes) == picture.id => Ok(()),
            Ok(_) => Err(self.damaged(picture)),
            Err(e) => Err(PictureProblem::CopyMissing {
                file: file.display().to_string(),
                detail: e.to_string(),
            }),
        }
    }

    /// The pictures that areas are measured in, and whether the other copies are intact.
    pub fn open_pictures(&self) -> Vec<OpenedPicture> {
        let open = |picture: &ProjectPicture| {
            if self.project.is_used(picture) {
                return self.open_picture(picture).map(Some);
            }
            self.check_copy(picture).map(|()| None)
        };
        let pictures = self.project.pictures.iter();
        pictures.map(|p| (p.label.clone(), open(p))).collect()
    }

    /// The saved pictures in the form that planning takes. Only used ones are opened.
    pub fn pictures(&self, needed: impl Fn(&ProjectPicture) -> bool) -> Pictures {
        let labelled = |picture: &ProjectPicture| Labelled {
            label: picture.label.clone(),
            kind: picture.kind,
            id: picture.id.clone(),
            picture: if needed(picture) {
                self.open_picture(picture)
            } else {
                Err(PictureProblem::Skipped)
            },
            model: picture
                .model
                .clone()
                .map(|view| OfModel { view, shape: None }),
        };
        Pictures {
            list: self.project.pictures.iter().map(labelled).collect(),
            same: Vec::new(),
        }
    }
}

fn changed(name: &str) -> DataError {
    DataError::Request(Problem::ProjectChanged(name.to_owned()))
}

impl ProjectStore {
    pub fn new(data_folder: impl Into<PathBuf>) -> Self {
        let data_folder = data_folder.into();
        Self {
            folder: data_folder.join("projects"),
            data_folder,
        }
    }

    fn file(&self, folder: &Path) -> DataFile {
        DataFile::new(folder.join("project.json"), "state is").locked_in(&self.data_folder)
    }

    /// The state before the last change.
    fn undo_file(&self, folder: &Path) -> DataFile {
        DataFile::new(folder.join("undo.json"), "state is").locked_in(&self.data_folder)
    }

    fn read(&self, folder: PathBuf) -> Result<Option<Stored>, DataError> {
        let file = self.file(&folder);
        let Some(bytes) = file.read()? else {
            return Ok(None);
        };
        let project = Project::parse(&bytes).map_err(|problem| file.invalid(problem))?;
        Ok(Some(Stored::at(folder, &bytes, project)))
    }

    /// The project in a folder of the projects. `None` if there is none.
    pub fn open(&self, folder: &str) -> Result<Option<Stored>, DataError> {
        self.read(self.folder.join(folder))
    }

    pub fn list(&self) -> Result<Listing, DataError> {
        let failed = |source| DataError::Read {
            file: self.folder.display().to_string(),
            source,
        };
        let entries = match fs::read_dir(&self.folder) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Listing::default()),
            Err(e) => return Err(failed(e)),
        };
        let mut folders = Vec::new();
        for entry in entries {
            let path = entry.map_err(failed)?.path();
            if path.is_dir() {
                folders.push(path);
            }
        }
        folders.sort();
        let mut listing = Listing::default();
        for folder in folders {
            match self.read(folder.clone()) {
                Ok(Some(project)) => listing.projects.push(project),
                Ok(None) => {}
                Err(e) => listing.damaged.push(Damaged {
                    file: folder.join("project.json").display().to_string(),
                    problem: match e {
                        DataError::Invalid { problem, .. } => problem,
                        DataError::Read { source, .. } => source.to_string(),
                        other => other.to_string(),
                    },
                }),
            }
        }
        listing.projects.sort_by(|a, b| {
            let (a, b) = (&a.project, &b.project);
            let finished = a.finished.cmp(&b.finished);
            finished
                .then_with(|| b.changed.cmp(&a.changed))
                .then_with(|| a.name.cmp(&b.name))
        });
        Ok(listing)
    }

    /// Finds a project by its name, or by a part that only one name has.
    pub fn find(&self, name: &str) -> Result<Stored, DataError> {
        let mut listing = self.list()?;
        let index = listing.position(name).map_err(request)?;
        Ok(listing.projects.swap_remove(index))
    }

    /// Finds a project to change it.
    pub fn find_revision(&self, name: &str, revision: &str) -> Result<Stored, DataError> {
        let stored = self.find(name)?;
        stored.check_revision(revision)?;
        Ok(stored)
    }

    fn check_free(
        &self,
        listing: &Listing,
        name: &str,
        own: Option<&Path>,
    ) -> Result<(), DataError> {
        let mut others = listing.projects.iter();
        let Some(taken) =
            others.find(|p| same_name(&p.project.name, name) && Some(p.folder.as_path()) != own)
        else {
            return Ok(());
        };
        let progress = taken.project.progress();
        Err(request(format!(
            "there is already a project \"{}\" with {} of {} steps done. Nothing was saved. Choose another name. To replace a project with a new plan, use project_save with replace and its revision {}",
            taken.project.name, progress.done, progress.total, taken.revision
        )))
    }

    /// Fails early, before a plan is worked out, if the project could not be saved.
    pub fn check_new(&self, name: &str, replace: Option<&Replace>) -> Result<(), DataError> {
        self.place_for(name, replace).map(|_| ())
    }

    /// The project to replace, if there is one.
    fn place_for(
        &self,
        name: &str,
        replace: Option<&Replace>,
    ) -> Result<Option<Stored>, DataError> {
        check_name(name).map_err(request)?;
        let mut listing = self.list()?;
        let Some(replace) = replace else {
            self.check_free(&listing, name, None)?;
            return Ok(None);
        };
        let same = |p: &Stored| same_name(&p.project.name, name);
        let Some(index) = listing.projects.iter().position(same) else {
            return Err(request(format!(
                "there is no project \"{}\" to replace. Leave out replace to save a new one",
                name.trim()
            )));
        };
        let old = listing.projects.swap_remove(index);
        old.check_revision(&replace.revision)?;
        let done = old.project.done_steps();
        if !done.is_empty() && !replace.lose_done {
            return Err(request(lost(&done)));
        }
        Ok(Some(old))
    }

    /// Saves a new project, or replaces one completely.
    pub fn save_new(
        &self,
        mut project: Project,
        pictures: &Pictures,
        replace: Option<&Replace>,
    ) -> Result<Stored, DataError> {
        let _lock = self.file(&self.folder).lock()?;
        let old = self.place_for(&project.name, replace)?;
        let folder = match &old {
            Some(old) => {
                project.created.clone_from(&old.project.created);
                old.folder.clone()
            }
            None => self.new_folder(&project.name)?,
        };
        self.write(folder, project, pictures)
    }

    /// Saves a changed project, unless someone else changed it since `old` was read.
    pub fn save_change(
        &self,
        old: &Stored,
        mut project: Project,
        pictures: &Pictures,
    ) -> Result<Stored, DataError> {
        let _lock = self.file(&old.folder).lock()?;
        let now = self.read(old.folder.clone())?;
        now.ok_or_else(|| changed(&old.project.name))?
            .check_revision(&old.revision)?;
        if !same_name(&project.name, &old.project.name) {
            check_name(&project.name).map_err(request)?;
            self.check_free(&self.list()?, &project.name, Some(&old.folder))?;
        }
        project.touch();
        self.write(old.folder.clone(), project, pictures)
    }

    fn new_folder(&self, name: &str) -> Result<PathBuf, DataError> {
        let base = format!("{}-{}", slug(name), today());
        fs::create_dir_all(&self.folder).map_err(|e| self.file(&self.folder).failed(e))?;
        for number in 1.. {
            let end = if number == 1 {
                String::new()
            } else {
                format!("-{number}")
            };
            let folder = self.folder.join(format!("{base}{end}"));
            match fs::create_dir(&folder) {
                Ok(()) => return Ok(folder),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(self.file(&folder).failed(e)),
            }
        }
        unreachable!("the loop only ends with a result")
    }

    /// The caller holds the lock. The project changes when its file is replaced, so anything that
    /// goes wrong before leaves only copies that nothing uses.
    fn write(
        &self,
        folder: PathBuf,
        project: Project,
        pictures: &Pictures,
    ) -> Result<Stored, DataError> {
        let file = self.file(&folder);
        let is_new = !file.path().exists();
        let saved = self.write_files(&file, &folder, &project, pictures);
        if saved.is_err() && is_new {
            let _ = fs::remove_dir(folder.join("pictures"));
            let _ = fs::remove_dir(&folder);
        }
        let (json, former) = saved?;
        let stored = Stored::at(folder, json.as_bytes(), project);
        remove_unused(&stored, former.as_ref());
        Ok(stored)
    }

    fn write_files(
        &self,
        file: &DataFile,
        folder: &Path,
        project: &Project,
        pictures: &Pictures,
    ) -> Result<(String, Option<Project>), DataError> {
        let copies = folder.join("pictures");
        for own in &project.pictures {
            let opened = pictures.list.iter().find(|p| p.id == own.id);
            let Some(opened) = opened else { continue };
            if let Ok(picture) = &opened.picture {
                copy(&copies, &own.file, &picture.bytes).map_err(|e| file.failed(e))?;
            }
            let shape = opened.model.as_ref().and_then(|m| m.shape.as_ref());
            if let Some((shape, name)) = shape.zip(own.shape_file()) {
                copy(&copies, &name, shape).map_err(|e| file.failed(e))?;
            }
        }
        let json = project.to_json();
        let original = file.read()?;
        self.replace(folder, original.as_deref(), &json)?;
        let former = original.and_then(|bytes| Project::parse(&bytes).ok());
        Ok((json, former))
    }

    /// Writes the project after the state it replaces, so that the last change can be taken back.
    fn replace(&self, folder: &Path, original: Option<&[u8]>, new: &str) -> Result<(), DataError> {
        let file = self.file(folder);
        let Some(original) = original else {
            return file.save(None, new);
        };
        if original == new.as_bytes() {
            return Ok(());
        }
        let undo = self.undo_file(folder);
        let before = undo.read()?;
        let last = LastChange {
            version: UNDO_VERSION,
            after: revision(new.as_bytes()),
            project: String::from_utf8_lossy(original).into_owned(),
        };
        let last = serde_json::to_string_pretty(&last).expect("text is always valid JSON");
        undo.save(before.as_deref(), &last)?;
        file.save(Some(original), new).inspect_err(|_| {
            if let Some(before) = before.as_deref().and_then(|b| str::from_utf8(b).ok()) {
                let _ = undo.save(Some(last.as_bytes()), before);
            }
        })
    }

    /// Puts back the state before the last change. The change can be brought back the same way.
    pub fn undo(&self, name: &str, revision: &str) -> Result<Undone, DataError> {
        let _lock = self.file(&self.folder).lock()?;
        let before = self.find_revision(name, revision)?;
        let nothing = || DataError::Request(Problem::NothingToUndo(before.project.name.clone()));
        let last = self.undo_file(&before.folder).read()?;
        let last = last.and_then(|bytes| serde_json::from_slice::<LastChange>(&bytes).ok());
        let fits = |l: &LastChange| l.version == UNDO_VERSION && l.after == before.revision;
        let last = last.filter(fits).ok_or_else(nothing)?;
        let former = Project::parse(last.project.as_bytes()).map_err(|_| nothing())?;
        let listing = self.list()?;
        let mut others = listing
            .projects
            .iter()
            .filter(|p| p.folder != before.folder);
        if others.any(|p| same_name(&p.project.name, &former.name)) {
            return Err(DataError::Request(Problem::FormerNameUsed(former.name)));
        }
        let current = self.file(&before.folder).read()?;
        self.replace(&before.folder, current.as_deref(), &last.project)?;
        let after = Stored::at(before.folder.clone(), last.project.as_bytes(), former);
        remove_unused(&after, Some(&before.project));
        Ok(Undone { before, after })
    }

    pub fn delete(&self, name: &str, revision: &str) -> Result<Deleted, DataError> {
        let _lock = self.file(&self.folder).lock()?;
        let stored = self.find_revision(name, revision)?;
        let file = self.file(&stored.folder);
        fs::remove_file(file.path()).map_err(|e| file.failed(e))?;
        let _ = fs::remove_file(self.undo_file(&stored.folder).path());
        let copies = stored.folder.join("pictures");
        let count = stored.project.pictures.len();
        for name in files_in(&copies).into_iter().filter(|n| is_own(n)) {
            let _ = fs::remove_file(copies.join(name));
        }
        let _ = fs::remove_dir(&copies);
        let _ = fs::remove_dir(&stored.folder);
        let mut left = Vec::new();
        for folder in [&stored.folder, &copies] {
            let files = files_in(folder).into_iter().filter(|n| n != "pictures");
            left.extend(files.map(|n| folder.join(n).display().to_string()));
        }
        Ok(Deleted {
            name: stored.project.name,
            pictures: count,
            left,
        })
    }

    /// What to buy for the named projects, or for all unfinished ones.
    pub fn shopping(
        &self,
        names: &[String],
        paints: &[ResolvedPaint],
    ) -> Result<ProjectShopping, DataError> {
        let listing = self.list()?;
        let chosen = listing.chosen(names).map_err(request)?;
        let shelf = Shelf::new(paints);
        let wants = chosen.iter().flat_map(|index| {
            let project = &listing.projects[*index].project;
            let wants = project.to_buy(&shelf).into_iter();
            wants.map(|w| (w.paint, w.needed, (project.name.clone(), w.at)))
        });
        let [needed, optional] = group(wants).map(|paints| {
            let mut paints: Vec<_> = paints
                .into_iter()
                .map(|(paint, needed_for)| ProjectWant { paint, needed_for })
                .collect();
            paints.sort_by(|a, b| {
                (&a.paint.vendor, &a.paint.code).cmp(&(&b.paint.vendor, &b.paint.code))
            });
            paints
        });
        Ok(ProjectShopping {
            needed,
            optional,
            projects: chosen.len(),
            not_read: listing.damaged,
        })
    }

    /// The owned paints in the mixes of unfinished projects whose colour comes only from the
    /// catalogue, those in most steps first. Without the projects that cannot be read.
    pub fn worth_a_swatch(&self, paints: &[ResolvedPaint]) -> Result<Vec<ProjectWant>, DataError> {
        let listing = self.list()?;
        let mut all: Vec<ProjectWant> = Vec::new();
        for stored in listing.projects.iter().filter(|p| !p.project.finished) {
            for (at, recipe, _) in stored.project.open_mixes() {
                for used in recipe.ingredients.iter().map(|i| &i.paint) {
                    let step = (stored.project.name.clone(), at.clone());
                    let is_it = |p: &ResolvedPaint| p.is_same(&used.vendor, &used.code);
                    if let Some(known) = all.iter_mut().find(|w| is_it(&w.paint)) {
                        known.needed_for.push(step);
                        continue;
                    }
                    let is_worth = |p: &&ResolvedPaint| {
                        p.owned && p.mixable && p.colour_used == Some(ColourUsed::Chart)
                    };
                    let paint = paints.iter().find(|p| is_it(p)).filter(is_worth);
                    all.extend(paint.map(|paint| ProjectWant {
                        paint: paint.clone(),
                        needed_for: vec![step],
                    }));
                }
            }
        }
        let order = |w: &ProjectWant| (Reverse(w.needed_for.len()), w.paint.code.clone());
        all.sort_by_key(order);
        Ok(all)
    }

    /// The mixes of unfinished projects that can be painted now, in the order of the projects.
    /// Without the projects that cannot be read.
    pub fn mixes(&self, paints: &[ResolvedPaint]) -> Result<Vec<ProjectMix>, DataError> {
        let listing = self.list()?;
        let shelf = Shelf::new(paints);
        let mut all: Vec<(MixKey, ProjectMix)> = Vec::new();
        for stored in listing.projects.iter().filter(|p| !p.project.finished) {
            for (at, recipe, aim) in stored.project.open_mixes() {
                let Some(mix) = ProjectMix::of(recipe, aim, &shelf) else {
                    continue;
                };
                let step = (stored.project.name.clone(), at);
                let parts = recipe.ingredients.iter().map(|i| Part {
                    vendor: i.paint.vendor.clone(),
                    code: i.paint.code.clone(),
                    drops: i.drops,
                });
                let key = mix_key(&parts.collect::<Vec<_>>());
                if let Some((_, known)) = all.iter_mut().find(|(k, _)| *k == key) {
                    known.needed_for.push(step);
                    known.distance = known.distance.min(mix.distance);
                    continue;
                }
                let needed_for = vec![step];
                all.push((key, ProjectMix { needed_for, ..mix }));
            }
        }
        Ok(all.into_iter().map(|(_, mix)| mix).collect())
    }

    /// The open steps that need a paint in the named projects, or in all unfinished ones.
    pub fn needing(&self, names: &[String], paint: &ResolvedPaint) -> Result<Needing, DataError> {
        let listing = self.list()?;
        let mut needing = Needing::default();
        for index in listing.chosen(names).map_err(request)? {
            let stored = &listing.projects[index];
            let steps = stored.project.needing(paint);
            if steps.is_empty() {
                continue;
            }
            needing.projects.push(stored.seen());
            let name = &stored.project.name;
            let steps = steps.into_iter().map(|(at, wanted)| NeedingStep {
                project: name.clone(),
                at,
                wanted,
            });
            needing.steps.extend(steps);
        }
        needing.not_read = listing.damaged;
        Ok(needing)
    }
}

pub(crate) fn lost(done: &[StepAt]) -> String {
    let steps: Vec<_> = done.iter().map(ToString::to_string).collect();
    format!(
        "these done steps would be lost: {}. Nothing was changed. Ask the user, and give lose_done true if they agree",
        steps.join(", ")
    )
}

impl Listing {
    /// The named projects, or all unfinished ones.
    fn chosen(&self, names: &[String]) -> Result<Vec<usize>, String> {
        if names.is_empty() {
            let all = 0..self.projects.len();
            let open = all.filter(|i| !self.projects[*i].project.finished);
            return Ok(open.collect());
        }
        let mut chosen = Vec::new();
        for name in names {
            let index = self.position(name)?;
            if !chosen.contains(&index) {
                chosen.push(index);
            }
        }
        Ok(chosen)
    }

    fn position(&self, wanted: &str) -> Result<usize, String> {
        let names = || self.projects.iter().map(|p| p.project.name.as_str());
        if let Some(index) = names().position(|name| same_name(name, wanted)) {
            return Ok(index);
        }
        let part = wanted.trim().to_lowercase();
        let found: Vec<usize> = names()
            .enumerate()
            .filter(|(_, name)| !part.is_empty() && name.to_lowercase().contains(&part))
            .map(|(index, _)| index)
            .collect();
        let quoted = |names: Vec<&str>| {
            let quoted: Vec<_> = names.iter().map(|n| format!("\"{n}\"")).collect();
            quoted.join(", ")
        };
        let mut message = match found.as_slice() {
            [one] => return Ok(*one),
            [] if self.projects.is_empty() => {
                format!(
                    "there is no project \"{wanted}\", because none is saved yet. Save one with project_save"
                )
            }
            [] => format!(
                "there is no project \"{wanted}\". The projects are: {}",
                quoted(names().collect())
            ),
            several => format!(
                "\"{wanted}\" matches several projects: {}. Give the full name",
                quoted(
                    several
                        .iter()
                        .map(|i| self.projects[*i].project.name.as_str())
                        .collect()
                )
            ),
        };
        for damaged in &self.damaged {
            message += &format!(". {} cannot be read: {}", damaged.file, damaged.problem);
        }
        Err(message)
    }
}

/// Letters and digits of any alphabet, with "-" for everything else.
fn slug(name: &str) -> String {
    let words: Vec<String> = name
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect();
    let slug: String = words.join("-").chars().take(LONGEST_SLUG).collect();
    match slug.trim_matches('-') {
        "" => "project".into(),
        slug => slug.to_owned(),
    }
}

fn files_in(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut names: Vec<_> = entries
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Whether the program gave a file this name: a copy, the shape beside it, or an unfinished one.
fn is_own(name: &str) -> bool {
    let copy = name.split_once('.').is_some_and(|(id, end)| {
        let id = id.strip_suffix("-shape").unwrap_or(id);
        id.len() == 16
            && id.bytes().all(|b| b.is_ascii_hexdigit())
            && ["jpg", "png", "webp"].contains(&end)
    });
    copy || name.starts_with(".tmp")
}

fn copy(folder: &Path, name: &str, content: &[u8]) -> io::Result<()> {
    let path = folder.join(name);
    if fs::read(&path).is_ok_and(|bytes| bytes == content) {
        return Ok(());
    }
    fs::create_dir_all(folder)?;
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    file.write_all(content)?;
    file.as_file().sync_all()?;
    file.persist(&path)?;
    Ok(())
}

/// The project is saved already, so a copy that cannot be removed now is removed next time. Copies
/// of the former state stay, because the change can be taken back.
fn remove_unused(stored: &Stored, former: Option<&Project>) {
    let folder = stored.folder.join("pictures");
    let states = || former.into_iter().chain([&stored.project]);
    let is_of = |p: &ProjectPicture, name: &str| {
        p.file == name || p.shape_file().is_some_and(|shape| shape == name)
    };
    let used = |name: &str| states().any(|p| p.pictures.iter().any(|p| is_of(p, name)));
    let copies = files_in(&folder).into_iter();
    for name in copies.filter(|n| is_own(n) && !used(n)) {
        let _ = fs::remove_file(folder.join(name));
    }
    for name in files_in(&stored.folder) {
        if name.starts_with(".tmp") {
            let _ = fs::remove_file(stored.folder.join(name));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::slug;

    #[test]
    fn folder_names_work_on_every_system() {
        assert_eq!(
            slug("Space Knight: 2nd/3rd <squad>"),
            "space-knight-2nd-3rd-squad"
        );
        assert_eq!(slug("Рыцарь"), "рыцарь");
        assert_eq!(slug("!!!"), "project");
        assert_eq!(slug("CON"), "con");
        assert_eq!(slug(&"ab ".repeat(26)).chars().count(), 40);
    }
}
