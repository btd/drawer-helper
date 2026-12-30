//! What the app remembers between starts. Losing it loses no work.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

const FILE: &str = "desktop.json";
const VERSION: u64 = 1;

/// Position and size in points.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub maximised: bool,
}

impl Frame {
    /// Whether enough of it is on a screen to see and move it. Screens are `[x, y, width, height]`.
    pub fn is_on(&self, screens: &[[f32; 4]]) -> bool {
        const SEEN: f32 = 100.0;
        screens.iter().any(|[x, y, width, height]| {
            let across = (self.x + self.width).min(x + width) - self.x.max(*x);
            let down = (self.y + self.height).min(y + height) - self.y.max(*y);
            across >= SEEN && down >= SEEN && self.y >= *y - 1.0
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Memory {
    #[serde(default)]
    pub version: u64,
    /// Only if the user chose one.
    #[serde(default)]
    pub language: Option<String>,
    /// Folder of the project that was opened last.
    #[serde(default)]
    pub project: Option<String>,
    #[serde(default)]
    pub window: Option<Frame>,
    /// Folders of the projects that the system offers to open, in its order.
    #[serde(default)]
    pub recent: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Remember {
    Language(String),
    Project(Option<String>),
    Window(Frame),
    Recent(Vec<String>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemoryProblem {
    pub file: String,
    pub detail: String,
}

#[derive(Clone, Debug)]
pub struct MemoryFile(PathBuf);

impl MemoryFile {
    pub fn new(data_dir: &Path) -> Self {
        Self(data_dir.join(FILE))
    }

    fn problem(&self, detail: &impl ToString) -> MemoryProblem {
        MemoryProblem {
            file: self.0.display().to_string(),
            detail: detail.to_string(),
        }
    }

    fn read(&self) -> Result<Memory, MemoryProblem> {
        let bytes = match fs::read(&self.0) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Memory::default()),
            Err(e) => return Err(self.problem(&e)),
        };
        let memory: Memory = serde_json::from_slice(&bytes).map_err(|e| self.problem(&e))?;
        if memory.version != VERSION {
            let detail = format!(
                "version is {}, but only {VERSION} is supported",
                memory.version
            );
            return Err(self.problem(&detail));
        }
        Ok(memory)
    }

    /// What is remembered. A damaged file is reported and left as it is.
    pub fn load(&self) -> (Memory, Option<MemoryProblem>) {
        match self.read() {
            Ok(memory) => (memory, None),
            Err(problem) => (Memory::default(), Some(problem)),
        }
    }

    /// Changes one value and keeps the others as they are in the file now, because another window
    /// may have changed them.
    pub fn save(&self, change: &Remember) -> Result<(), MemoryProblem> {
        let mut fields = Map::new();
        fields.insert("version".into(), json!(VERSION));
        let mut put = |name: &str, value: Option<Value>| {
            if let Some(value) = value {
                fields.insert(name.into(), value);
            }
        };
        let mut new = self.read().unwrap_or_default();
        match change.clone() {
            Remember::Language(language) => new.language = Some(language),
            Remember::Project(project) => new.project = project,
            Remember::Window(window) => new.window = Some(window),
            Remember::Recent(recent) => new.recent = recent,
        }
        put("language", new.language.map(Value::from));
        put("project", new.project.map(Value::from));
        put("window", new.window.map(|w| json!(w)));
        put(
            "recent",
            (!new.recent.is_empty()).then(|| json!(new.recent)),
        );
        let text = serde_json::to_string_pretty(&fields).expect("always valid JSON") + "\n";
        self.write(&text).map_err(|e| self.problem(&e))
    }

    fn write(&self, text: &str) -> io::Result<()> {
        let folder = self.0.parent().unwrap_or(Path::new("."));
        fs::create_dir_all(folder)?;
        let file = tempfile::NamedTempFile::new_in(folder)?;
        fs::write(file.path(), text)?;
        file.persist(&self.0).map_err(|e| e.error)?;
        Ok(())
    }
}
