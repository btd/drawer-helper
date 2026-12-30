//! A new project before it is created.

use std::{path::PathBuf, sync::Arc};

use paint_core::{
    message::PictureProblem,
    plan::{LONGEST_LABEL, PictureInput, PictureKind},
    project::LONGEST_NAME,
    projects::DataError,
};

use crate::work::NewProject;

/// What is wrong with a name that the user typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameProblem {
    Missing,
    /// With the number of characters that fit.
    TooLong(usize),
    Used,
}

impl NameProblem {
    /// `others` are the names that exist already.
    pub fn of<'a>(typed: &str, others: impl IntoIterator<Item = &'a str>) -> Option<Self> {
        Self::with_limit(LONGEST_NAME, typed, others)
    }

    pub fn with_limit<'a>(
        most: usize,
        typed: &str,
        others: impl IntoIterator<Item = &'a str>,
    ) -> Option<Self> {
        let typed = typed.trim();
        if typed.is_empty() {
            return Some(Self::Missing);
        }
        if typed.chars().count() > most {
            return Some(Self::TooLong(most));
        }
        let is_same = |other: &str| other.trim().to_lowercase() == typed.to_lowercase();
        others.into_iter().any(is_same).then_some(Self::Used)
    }
}

/// Why a picture was not added.
#[derive(Clone, Debug)]
pub enum FileProblem {
    Picture(PictureProblem),
    /// It is there already, under this name.
    Same(String),
    /// The choice of a file could not be shown.
    NoDialog(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewPicture {
    pub label: String,
    pub file: PathBuf,
    pub id: String,
}

#[derive(Debug, Default)]
pub struct Create {
    pub pictures: Vec<NewPicture>,
    pub name_problem: Option<NameProblem>,
    pub file_problem: Option<FileProblem>,
    /// "Create project" was pressed without a picture.
    pub needs_picture: bool,
    /// Number of the request that creates it.
    pub saving: Option<u64>,
    pub failed: Option<Arc<DataError>>,
}

/// A name for a picture from that of its file, different from the others.
pub fn label_of<'a>(file: &str, others: impl Iterator<Item = &'a str> + Clone) -> String {
    /// Room for a number behind it.
    const ROOM: usize = 4;
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem).trim();
    let short: String = stem.chars().take(LONGEST_LABEL - ROOM).collect();
    let is_free = |label: &str| {
        let mut others = others.clone();
        !others.any(|o| o.trim().to_lowercase() == label.to_lowercase())
    };
    let first = Some(short.trim().to_owned()).filter(|l| !l.is_empty() && is_free(l));
    first.unwrap_or_else(|| {
        let numbered = (2..).map(|n| format!("{} {n}", short.trim()).trim().to_owned());
        let mut free = numbered.filter(|l| is_free(l));
        free.next().expect("there are more numbers than pictures")
    })
}

impl Create {
    pub fn add(&mut self, file: PathBuf, id: String) {
        self.needs_picture = false;
        if let Some(same) = self.pictures.iter().find(|p| p.id == id) {
            self.file_problem = Some(FileProblem::Same(same.label.clone()));
            return;
        }
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let label = label_of(&name, self.pictures.iter().map(|p| p.label.as_str()));
        self.pictures.push(NewPicture { label, file, id });
    }

    pub fn remove(&mut self, index: usize) {
        self.file_problem = None;
        if index < self.pictures.len() {
            self.pictures.remove(index);
        }
    }

    /// The project to create, or nothing if something is missing, which is told then.
    pub fn ready<'a>(
        &mut self,
        name: &str,
        others: impl IntoIterator<Item = &'a str>,
    ) -> Option<NewProject> {
        self.failed = None;
        self.name_problem = NameProblem::of(name, others);
        self.needs_picture = self.pictures.is_empty();
        let is_ready = self.name_problem.is_none() && !self.needs_picture;
        if !is_ready || self.saving.is_some() {
            return None;
        }
        Some(self.project(name))
    }

    /// With the pictures that were chosen so far.
    pub fn project(&self, name: &str) -> NewProject {
        let pictures = self.pictures.iter().map(|p| PictureInput {
            label: p.label.clone(),
            file: Some(p.file.clone()),
            model: None,
            kind: PictureKind::Reference,
        });
        NewProject {
            name: name.trim().to_owned(),
            pictures: pictures.collect(),
            drawn: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(files: &[(&str, &str)]) -> Create {
        let mut create = Create::default();
        for (file, id) in files {
            create.add(PathBuf::from(file), (*id).into());
        }
        create
    }

    fn labels(create: &Create) -> Vec<&str> {
        create.pictures.iter().map(|p| p.label.as_str()).collect()
    }

    #[test]
    fn names_must_be_there_short_and_free() {
        let of = |name: &str| NameProblem::of(name, ["Knight"]);
        assert_eq!(of("  "), Some(NameProblem::Missing));
        assert_eq!(of(&"ю".repeat(81)), Some(NameProblem::TooLong(80)));
        assert_eq!(of(&"ю".repeat(80)), None);
        assert_eq!(of(" kNIGHT "), Some(NameProblem::Used));
        assert_eq!(of("Dragon"), None);
    }

    #[test]
    fn pictures_get_different_names_from_their_files() {
        let create = with(&[
            ("/a/front.png", "1"),
            ("/b/Front.jpg", "2"),
            ("/c/.png", "3"),
        ]);
        assert_eq!(labels(&create), ["front", "Front 2", "2"]);
        let long = with(&[(&format!("/a/{}.png", "x".repeat(90)), "1")]);
        assert!(long.pictures[0].label.chars().count() <= LONGEST_LABEL);
    }

    #[test]
    fn the_same_picture_is_kept_once() {
        let create = with(&[("/a/front.png", "1"), ("/b/copy.png", "1")]);
        assert_eq!(labels(&create), ["front"]);
        assert!(matches!(&create.file_problem, Some(FileProblem::Same(l)) if l == "front"));
    }

    #[test]
    fn everything_missing_is_told_at_once() {
        let mut create = Create::default();
        assert!(create.ready("", []).is_none());
        assert_eq!(create.name_problem, Some(NameProblem::Missing));
        assert!(create.needs_picture);
        create.add("/a/front.png".into(), "1".into());
        assert!(!create.needs_picture);
        assert!(create.ready("Knight", ["knight"]).is_none());
        let ready = create.ready(" Dragon ", ["knight"]).unwrap();
        assert_eq!((ready.name.as_str(), ready.pictures.len()), ("Dragon", 1));
        create.saving = Some(1);
        assert!(create.ready("Dragon", []).is_none(), "it is being created");
    }
}
