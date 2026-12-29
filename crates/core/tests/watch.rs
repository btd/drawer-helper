use std::{fs, path::Path};

use paint_core::watch::{Changed, Watch};

const SHELF: Changed = Changed {
    shelf: true,
    projects: false,
};
const PROJECTS: Changed = Changed {
    shelf: false,
    projects: true,
};
const NOTHING: Changed = Changed {
    shelf: false,
    projects: false,
};

fn project(folder: &Path, name: &str, content: &str) {
    let folder = folder.join("projects").join(name);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("project.json"), content).unwrap();
}

#[test]
fn reports_each_change_once() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("not-there-yet");
    let mut watch = Watch::new(&folder);
    assert_eq!(watch.look(), NOTHING);

    fs::create_dir(&folder).unwrap();
    assert_eq!(watch.look(), NOTHING);
    for file in ["shelf.json", "swatches.json"] {
        fs::write(folder.join(file), "one").unwrap();
        assert_eq!(watch.look(), SHELF, "new {file}");
        fs::write(folder.join(file), "longer").unwrap();
        assert_eq!(watch.look(), SHELF, "changed {file}");
        fs::remove_file(folder.join(file)).unwrap();
        assert_eq!(watch.look(), SHELF, "deleted {file}");
        assert_eq!(watch.look(), NOTHING);
    }

    project(&folder, "knight", "{}");
    assert_eq!(watch.look(), PROJECTS);
    project(&folder, "knight", "{ }");
    assert_eq!(watch.look(), PROJECTS);
    let projects = folder.join("projects");
    fs::rename(projects.join("knight"), projects.join("dwarf")).unwrap();
    assert_eq!(watch.look(), PROJECTS);
    fs::remove_dir_all(projects.join("dwarf")).unwrap();
    assert_eq!(watch.look(), PROJECTS);
    assert_eq!(watch.look(), NOTHING);
    assert!(!NOTHING.any() && SHELF.any() && PROJECTS.any());
}

#[test]
fn a_replaced_file_of_the_same_size_is_noticed() {
    let dir = tempfile::tempdir().unwrap();
    let shelf = dir.path().join("shelf.json");
    fs::write(&shelf, "one").unwrap();
    let mut watch = Watch::new(dir.path());
    std::thread::sleep(std::time::Duration::from_millis(20));
    let new = dir.path().join("new");
    fs::write(&new, "two").unwrap();
    fs::rename(&new, &shelf).unwrap();
    assert_eq!(watch.look(), SHELF);
}

#[test]
fn other_files_do_not_count() {
    let dir = tempfile::tempdir().unwrap();
    let mut watch = Watch::new(dir.path());
    for file in ["shelf.lock", "desktop.json", "card.png"] {
        fs::write(dir.path().join(file), "x").unwrap();
    }
    fs::create_dir_all(dir.path().join("projects/knight/pictures")).unwrap();
    assert_eq!(watch.look(), NOTHING);
}
