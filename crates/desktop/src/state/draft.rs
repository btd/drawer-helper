//! Texts of a project that the user changes, until they are saved.

use std::sync::Arc;

use paint_core::{
    edit::{NoteInput, PictureChange, ProjectEdit},
    message::Problem,
    plan::LONGEST_LABEL,
    project::Project,
    projects::{DataError, Stored},
};

use super::NameProblem;
use crate::work::{Change, ProjectChange, Touched};

/// Which text of a project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Text {
    Name,
    Note,
    AreaNote(String),
    /// The name of the picture with this id.
    Picture(String),
}

impl Text {
    /// Whether its field is only there while it is changed.
    pub fn is_opened(&self) -> bool {
        matches!(self, Self::AreaNote(_) | Self::Picture(_))
    }

    pub fn of(&self, project: &Project) -> String {
        match self {
            Self::Name => project.name.clone(),
            Self::Note => project.note.clone().unwrap_or_default(),
            Self::AreaNote(name) => {
                let area = project.areas.iter().find(|a| a.name() == name);
                area.and_then(|a| a.note.clone()).unwrap_or_default()
            }
            Self::Picture(id) => {
                let picture = project.pictures.iter().find(|p| p.id == *id);
                picture.map(|p| p.label.clone()).unwrap_or_default()
            }
        }
    }

    fn touched(&self) -> Touched {
        match self {
            Self::Name => Touched::Name,
            Self::Note => Touched::Note,
            Self::AreaNote(name) => Touched::AreaNote(name.clone()),
            Self::Picture(id) => Touched::Picture(id.clone()),
        }
    }
}

#[derive(Debug)]
pub struct Draft {
    pub text: Text,
    /// The project as it was when the user started.
    pub seen: Arc<Stored>,
    pub name_problem: Option<NameProblem>,
    pub problem: Option<Arc<DataError>>,
    /// Number of the change that saves it.
    pub saving: Option<u64>,
    /// Someone else changed the text. The next attempt starts from the newest state.
    is_outdated: bool,
}

impl Draft {
    pub fn new(text: Text, seen: &Arc<Stored>) -> Self {
        Self {
            text,
            seen: seen.clone(),
            name_problem: None,
            problem: None,
            saving: None,
            is_outdated: false,
        }
    }

    pub fn is_touched(&self, typed: &str) -> bool {
        typed.trim() != self.text.of(&self.seen.project).trim()
    }

    /// Takes over a new state of the project. Returns the text to show if the user has not changed
    /// it.
    pub fn follow(&mut self, typed: &str, now: &Arc<Stored>) -> Option<String> {
        if self.is_touched(typed) || self.seen.revision == now.revision {
            return None;
        }
        self.seen = now.clone();
        let text = self.text.of(&now.project);
        (text != typed).then_some(text)
    }

    /// What has to be saved. `others` are the names that are taken.
    pub fn ready<'a>(
        &mut self,
        typed: &str,
        now: &Arc<Stored>,
        others: impl IntoIterator<Item = &'a str>,
    ) -> Option<ProjectChange> {
        if std::mem::take(&mut self.is_outdated) {
            self.seen = now.clone();
        }
        self.problem = None;
        self.name_problem = match self.text {
            Text::Name => NameProblem::of(typed, others),
            Text::Picture(_) => NameProblem::with_limit(LONGEST_LABEL, typed, others),
            _ => None,
        };
        if self.name_problem.is_some() || self.saving.is_some() || !self.is_touched(typed) {
            return None;
        }
        let typed = typed.trim().to_owned();
        let note = |area| ProjectEdit {
            notes: vec![NoteInput {
                area,
                text: typed.clone(),
            }],
            ..Default::default()
        };
        let edit = match &self.text {
            Text::Name => ProjectEdit {
                rename: Some(typed),
                ..Default::default()
            },
            Text::Picture(_) => ProjectEdit {
                change_pictures: vec![PictureChange {
                    label: self.text.of(&self.seen.project),
                    new_label: Some(typed),
                    kind: None,
                }],
                ..Default::default()
            },
            Text::Note => note(None),
            Text::AreaNote(area) => note(Some(area.clone())),
        };
        Some(ProjectChange {
            seen: self.seen.clone(),
            touches: vec![self.text.touched()],
            change: Change::Edit(Box::new(edit)),
        })
    }

    /// Nothing was saved.
    pub fn refused(&mut self, error: Arc<DataError>) {
        self.saving = None;
        self.is_outdated |= matches!(&*error, DataError::Request(Problem::ProjectChanged(_)));
        self.problem = Some(error);
    }
}

#[cfg(test)]
mod tests {
    use paint_core::{plan::Pictures, projects::ProjectStore};

    use super::*;

    fn stored(note: Option<&str>) -> Arc<Stored> {
        let dir = tempfile::tempdir().unwrap();
        let project = Project::without_areas("Knight", note, &Pictures::default()).unwrap();
        let store = ProjectStore::new(dir.path());
        let stored = store.save_new(project, &Pictures::default(), None);
        Arc::new(stored.unwrap())
    }

    #[test]
    fn an_untouched_text_follows_the_project() {
        let (old, new) = (stored(Some("old")), stored(Some("new")));
        let mut draft = Draft::new(Text::Note, &old);
        assert_eq!(draft.follow("old", &new).as_deref(), Some("new"));
        assert!(!draft.is_touched("new"));
        assert_eq!(draft.follow("mine", &old), None);
        assert_eq!(
            draft.seen.revision, new.revision,
            "it is compared with this"
        );
    }

    #[test]
    fn a_refused_text_starts_from_the_newest_state() {
        let (old, new) = (stored(None), stored(Some("theirs")));
        let mut draft = Draft::new(Text::Note, &old);
        assert!(
            draft
                .ready("mine", &new, [])
                .is_some_and(|c| c.seen.revision == old.revision)
        );
        draft.saving = Some(3);
        assert!(draft.ready("mine", &new, []).is_none(), "it is being saved");
        let error = DataError::Request(Problem::ProjectChanged("Knight".into()));
        draft.refused(Arc::new(error));
        assert!(draft.problem.is_some());
        assert!(
            draft
                .ready("mine", &new, [])
                .is_some_and(|c| c.seen.revision == new.revision)
        );
        assert!(draft.problem.is_none());
    }

    #[test]
    fn a_name_is_checked() {
        let own = stored(None);
        let mut draft = Draft::new(Text::Name, &own);
        assert!(draft.ready(" ", &own, []).is_none());
        assert_eq!(draft.name_problem, Some(NameProblem::Missing));
        assert!(draft.ready("squire", &own, ["Squire"]).is_none());
        assert_eq!(draft.name_problem, Some(NameProblem::Used));
        assert!(draft.ready("Paladin", &own, ["Squire"]).is_some());
    }
}
