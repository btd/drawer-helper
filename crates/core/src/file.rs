//! Reads and safely changes the JSON files in the data folder.

use std::{
    fs::{self, File, OpenOptions, TryLockError},
    io::{self, Write},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use crate::message::Problem;

const LOCK_WAIT: Duration = Duration::from_secs(5);

#[derive(Debug, thiserror::Error)]
pub enum DataError {
    #[error("{file} is not valid: {problem}. Correct the file and try again")]
    Invalid { file: String, problem: String },
    #[error("cannot read {file}: {source}")]
    Read { file: String, source: io::Error },
    #[error("{file} was changed by someone else during the edit. Nothing was saved. Try again")]
    Changed { file: String },
    #[error("could not save {file}: {source}. The previous {content} intact")]
    Save {
        file: String,
        /// What the file holds, with its verb, for example "shelf is".
        content: &'static str,
        source: io::Error,
    },
    #[error("{0}")]
    Request(Problem),
}

/// One JSON file. All files of a folder share one lock, so an edit sees a consistent state.
#[derive(Clone, Debug)]
pub(crate) struct DataFile {
    path: PathBuf,
    content: &'static str,
    lock_folder: PathBuf,
}

impl DataFile {
    pub fn new(path: PathBuf, content: &'static str) -> Self {
        let lock_folder = path.parent().unwrap_or(Path::new(".")).to_owned();
        Self {
            path,
            content,
            lock_folder,
        }
    }

    /// A file in a subfolder of the data folder uses the lock of the data folder.
    pub fn locked_in(mut self, folder: &Path) -> Self {
        self.lock_folder = folder.to_owned();
        self
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn name(&self) -> String {
        self.path.display().to_string()
    }

    /// `None` when there is no file yet.
    pub fn read(&self) -> Result<Option<Vec<u8>>, DataError> {
        match fs::read(&self.path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(source) => Err(DataError::Read {
                file: self.name(),
                source,
            }),
        }
    }

    pub fn invalid(&self, problem: String) -> DataError {
        DataError::Invalid {
            file: self.name(),
            problem,
        }
    }

    pub fn failed(&self, source: io::Error) -> DataError {
        DataError::Save {
            file: self.name(),
            content: self.content,
            source,
        }
    }

    fn folder(&self) -> &Path {
        self.path.parent().unwrap_or(Path::new("."))
    }

    /// Stops other clients from saving until the returned file is dropped.
    pub fn lock(&self) -> Result<File, DataError> {
        fs::create_dir_all(&self.lock_folder).map_err(|e| self.failed(e))?;
        lock(&self.lock_folder.join("shelf.lock")).map_err(|e| self.failed(e))
    }

    /// Replaces the file completely, or leaves it as it was. The caller holds the lock.
    pub fn save(&self, original: Option<&[u8]>, new: &str) -> Result<(), DataError> {
        let failed = |e| self.failed(e);
        let mut file = tempfile::NamedTempFile::new_in(self.folder()).map_err(failed)?;
        file.write_all(new.as_bytes()).map_err(failed)?;
        file.as_file().sync_all().map_err(failed)?;
        // The lock stops other clients, but not an editor saving the file by hand.
        if self.read()?.as_deref() != original {
            return Err(DataError::Changed { file: self.name() });
        }
        file.persist(&self.path).map_err(|e| failed(e.error))?;
        Ok(())
    }
}

fn lock(path: &Path) -> io::Result<File> {
    let file = OpenOptions::new().create(true).append(true).open(path)?;
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(TryLockError::Error(e)) => return Err(e),
            Err(TryLockError::WouldBlock) if start.elapsed() > LOCK_WAIT => {
                return Err(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    "another program is saving to the data folder",
                ));
            }
            Err(TryLockError::WouldBlock) => thread::sleep(Duration::from_millis(20)),
        }
    }
}
