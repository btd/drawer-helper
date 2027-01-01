//! Notices changes that other programs make in the data folder.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use crate::catalogue::own_lists;

type State = BTreeMap<PathBuf, (u64, Option<SystemTime>)>;

/// What changed since the last look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Changed {
    /// The shelf, the readings from photos or the user's own lists of paints. Recipes in projects depend on them.
    pub shelf: bool,
    pub projects: bool,
}

impl Changed {
    pub fn any(self) -> bool {
        self.shelf || self.projects
    }
}

#[derive(Debug)]
pub struct Watch {
    folder: PathBuf,
    shelf: State,
    projects: State,
}

impl Watch {
    /// Later changes are compared with how the folder is now.
    pub fn new(data_folder: &Path) -> Self {
        Self {
            folder: data_folder.to_owned(),
            shelf: shelf(data_folder),
            projects: projects(data_folder),
        }
    }

    pub fn look(&mut self) -> Changed {
        let (shelf, projects) = (shelf(&self.folder), projects(&self.folder));
        let changed = Changed {
            shelf: shelf != self.shelf,
            projects: projects != self.projects,
        };
        (self.shelf, self.projects) = (shelf, projects);
        changed
    }
}

fn state(files: impl Iterator<Item = PathBuf>) -> State {
    files
        .filter_map(|path| {
            let data = fs::metadata(&path).ok()?;
            Some((path, (data.len(), data.modified().ok())))
        })
        .collect()
}

fn shelf(folder: &Path) -> State {
    let files = ["shelf.json", "swatches.json"].map(|f| folder.join(f));
    state(
        files
            .into_iter()
            .chain(own_lists(folder).unwrap_or_default()),
    )
}

fn projects(folder: &Path) -> State {
    let folders = fs::read_dir(folder.join("projects"));
    let folders = folders.into_iter().flatten().flatten();
    state(folders.map(|f| f.path().join("project.json")))
}
