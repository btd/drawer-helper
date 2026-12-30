use std::fs;

use paint_desktop::memory::{Frame, Memory, MemoryFile, Remember};

const WINDOW: Frame = Frame {
    x: 80.0,
    y: 60.0,
    width: 1440.0,
    height: 900.0,
    maximised: false,
};

#[test]
fn remembers_each_value() {
    let dir = tempfile::tempdir().unwrap();
    let file = MemoryFile::new(&dir.path().join("new folder"));
    assert_eq!(file.load(), (Memory::default(), None));
    file.save(&Remember::Language("ru".into())).unwrap();
    file.save(&Remember::Project(Some("knight".into())))
        .unwrap();
    file.save(&Remember::Window(WINDOW)).unwrap();
    let (memory, problem) = file.load();
    assert_eq!(problem, None);
    assert_eq!(memory.language.as_deref(), Some("ru"));
    assert_eq!(memory.project.as_deref(), Some("knight"));
    assert_eq!(memory.window, Some(WINDOW));
    file.save(&Remember::Project(None)).unwrap();
    assert_eq!(file.load().0.project, None);
}

#[test]
fn two_windows_keep_the_changes_of_each_other() {
    let dir = tempfile::tempdir().unwrap();
    let (one, two) = (MemoryFile::new(dir.path()), MemoryFile::new(dir.path()));
    one.load();
    two.load();
    one.save(&Remember::Language("ru".into())).unwrap();
    two.save(&Remember::Project(Some("orc".into()))).unwrap();
    let memory = one.load().0;
    assert_eq!(
        (memory.language.as_deref(), memory.project.as_deref()),
        (Some("ru"), Some("orc"))
    );
}

#[test]
fn a_damaged_file_is_reported_and_replaced_only_by_a_change() {
    for content in ["{", "{}", r#"{"version":2}"#, r#"{"version":1,"x":1}"#] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("desktop.json");
        fs::write(&path, content).unwrap();
        let file = MemoryFile::new(dir.path());
        let (memory, problem) = file.load();
        assert_eq!(memory, Memory::default());
        assert!(problem.unwrap().file.ends_with("desktop.json"));
        assert_eq!(fs::read_to_string(&path).unwrap(), content);
        file.save(&Remember::Language("en".into())).unwrap();
        assert_eq!(file.load().0.language.as_deref(), Some("en"));
    }
}

#[cfg(unix)]
#[test]
fn a_failed_save_names_the_file() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let allow = |mode| fs::set_permissions(dir.path(), fs::Permissions::from_mode(mode)).unwrap();
    allow(0o500);
    let result = MemoryFile::new(dir.path()).save(&Remember::Project(None));
    allow(0o700);
    assert!(result.unwrap_err().file.ends_with("desktop.json"));
}

#[test]
fn a_window_on_no_screen_is_noticed() {
    let screens = [[0.0, 0.0, 1920.0, 1080.0], [1920.0, 0.0, 1280.0, 1024.0]];
    assert!(WINDOW.is_on(&screens));
    let at = |x, y| Frame { x, y, ..WINDOW };
    assert!(at(2000.0, 10.0).is_on(&screens));
    assert!(!at(3300.0, 10.0).is_on(&screens));
    assert!(!at(80.0, 1070.0).is_on(&screens));
    assert!(!at(80.0, -500.0).is_on(&screens));
    assert!(!WINDOW.is_on(&screens[1..1]));
}

#[test]
fn offered_projects_are_remembered() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("desktop.json");
    fs::write(&path, r#"{"version":1,"language":"ru"}"#).unwrap();
    let file = MemoryFile::new(dir.path());
    let (memory, problem) = file.load();
    assert_eq!((memory.recent.len(), problem), (0, None), "as saved before");
    let folders = vec!["knight".to_owned(), "orc".to_owned()];
    file.save(&Remember::Recent(folders.clone())).unwrap();
    file.save(&Remember::Window(WINDOW)).unwrap();
    let (memory, _) = file.load();
    assert_eq!(memory.recent, folders);
    assert_eq!(memory.language.as_deref(), Some("ru"));
    assert_eq!(memory.version, 1);
    file.save(&Remember::Recent(Vec::new())).unwrap();
    let text = fs::read_to_string(&path).unwrap();
    assert!(!text.contains("recent"), "{text}");
}
