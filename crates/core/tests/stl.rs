mod models;

use std::fs;

use models::*;
use paint_core::{
    message::{ModelProblem, StlProblem},
    stl::{Files, MOST_BYTES, MOST_TRIANGLES, Model},
};
use tempfile::TempDir;

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

#[test]
fn reads_binary_and_text_files() {
    let shape = cuboid([-1.0, 2.0, 3.5], [4.0, 5.25, 6.0]);
    let folder = TempDir::new().unwrap();
    fs::write(folder.path().join("a.stl"), binary(&shape)).unwrap();
    fs::write(folder.path().join("B.STL"), text(&shape)).unwrap();
    let model = Model::open(folder.path(), None).unwrap();
    assert_eq!(model.parts.len(), 2);
    assert_eq!(model.triangles(), 24);
    for part in &model.parts {
        assert_eq!(part.triangles, shape, "{}", part.name);
        assert_eq!(part.bounds, [[-1.0, 2.0, 3.5], [4.0, 5.25, 6.0]]);
    }
    assert_eq!(model.parts[0].name, "B");
    assert_eq!(model.parts[0].files, ["B.STL"]);
}

#[test]
fn a_binary_file_may_begin_with_the_word_of_text_files() {
    let folder = TempDir::new().unwrap();
    let mut bytes = binary(&open_box());
    bytes[..11].copy_from_slice(b"solid model");
    fs::write(folder.path().join("a.stl"), &bytes).unwrap();
    // Some programs add bytes at the end.
    bytes.extend([7; 30]);
    fs::write(folder.path().join("b.stl"), &bytes).unwrap();
    let model = Model::open(folder.path(), None).unwrap();
    assert_eq!(model.parts[0].triangles, open_box());
    assert_eq!(model.parts[1].triangles, open_box());
}

#[test]
fn opens_a_folder_or_some_of_its_files() {
    let folder = folder_with(&cube_on_plate());
    let model = Model::open(folder.path(), None).unwrap();
    assert_eq!(model.parts.len(), 8);
    assert!(model.unread.is_empty());

    let files = names(&["cube.stl", "PLATE"]);
    let found = Files::find(folder.path(), Some(&files)).unwrap();
    assert!(!found.all);
    assert_eq!(found.names, ["cube.stl", "plate.stl"]);
    let model = Model::open(folder.path(), Some(&files)).unwrap();
    // Each part stays where the file puts it.
    assert_eq!(model.parts[0].bounds[0], [-10.0, -10.0, 2.0]);
    assert_eq!(model.parts[1].bounds[0], [-20.0, -20.0, 0.0]);

    let missing = Model::open(folder.path(), Some(&names(&["cube", "arm.stl"])));
    let Err(ModelProblem::UnknownFile { file, known }) = missing else {
        panic!("{missing:?}");
    };
    assert_eq!((file.as_str(), known.len()), ("arm.stl", 8));
}

#[test]
fn files_with_the_same_content_are_one_part() {
    let folder = folder_with(&[
        ("body", open_box()),
        ("DATA", open_box()),
        // As long, but with other content.
        ("other", inside_out()[..open_box().len()].to_vec()),
    ]);
    let model = Model::open(folder.path(), None).unwrap();
    assert_eq!(model.parts.len(), 2);
    assert_eq!(model.parts[0].files, ["DATA.stl", "body.stl"]);
    assert_eq!(model.part("BODY.stl").unwrap(), 0);
    assert_eq!(model.part("Data").unwrap(), 0);
    assert_eq!(model.part("other").unwrap(), 1);
    let Err(ModelProblem::UnknownPart { part, known }) = model.part("leg") else {
        panic!();
    };
    assert_eq!((part.as_str(), known), ("leg", names(&["DATA", "other"])));
}

#[test]
fn names_files_that_cannot_be_read_and_opens_the_rest() {
    let folder = folder_with(&[("body", open_box())]);
    let write = |name: &str, bytes: &[u8]| fs::write(folder.path().join(name), bytes).unwrap();
    let good = binary(&open_box());
    write("cut.stl", &good[..good.len() - 60]);
    write("cut-text.stl", &text(&open_box())[..400]);
    write("empty.stl", b"");
    write("no-surface.stl", &binary(&Shape::new()));
    write("no-surface-text.stl", b"solid nothing\nendsolid nothing\n");
    write("other.stl", b"hello");
    let mut wrong = good.clone();
    wrong[96..100].copy_from_slice(&f32::NAN.to_le_bytes());
    write("wrong.stl", &wrong);
    let model = Model::open(folder.path(), None).unwrap();
    assert_eq!(model.parts.len(), 1);
    let unread: Vec<_> = model
        .unread
        .iter()
        .map(|u| (u.file.as_str(), &u.problem))
        .collect();
    assert_eq!(
        unread,
        [
            ("cut-text.stl", &StlProblem::CutOff),
            ("cut.stl", &StlProblem::CutOff),
            ("empty.stl", &StlProblem::Empty),
            ("no-surface-text.stl", &StlProblem::Empty),
            ("no-surface.stl", &StlProblem::Empty),
            ("other.stl", &StlProblem::NotStl),
            ("wrong.stl", &StlProblem::NotNumbers),
        ]
    );

    let bad = names(&["cut", "empty"]);
    let nothing = Model::open(folder.path(), Some(&bad));
    let Err(ModelProblem::NothingReadable(unread)) = nothing else {
        panic!("{nothing:?}");
    };
    assert_eq!(unread.len(), 2);
}

#[test]
fn says_what_is_in_a_folder_without_stl_files() {
    let folder = TempDir::new().unwrap();
    fs::write(folder.path().join("a.OBJ"), "x").unwrap();
    fs::write(folder.path().join("b.3mf"), "x").unwrap();
    fs::write(folder.path().join("c.3mf"), "x").unwrap();
    for (name, count) in [("Presupports", 2), ("STL", 3), ("images", 0)] {
        let below = folder.path().join(name);
        fs::create_dir(&below).unwrap();
        for index in 0..count {
            fs::write(below.join(format!("{index}.stl")), binary(&open_box())).unwrap();
        }
    }
    let Err(ModelProblem::NoStl { kinds, below, .. }) = Model::open(folder.path(), None) else {
        panic!();
    };
    assert_eq!(kinds, ["3mf", "obj"]);
    assert_eq!(
        below,
        [("Presupports".to_owned(), 2), ("STL".to_owned(), 3)]
    );
}

#[test]
fn a_folder_must_exist_and_have_a_full_path() {
    let relative = Model::open("models/vader".as_ref(), None);
    assert!(
        matches!(relative, Err(ModelProblem::NotFullPath(_))),
        "{relative:?}"
    );
    let folder = TempDir::new().unwrap();
    let missing = Model::open(&folder.path().join("vader"), None);
    assert!(
        matches!(missing, Err(ModelProblem::Folder { other: None, .. })),
        "{missing:?}"
    );
}

#[cfg(not(windows))]
#[test]
fn names_the_path_that_wsl_uses_for_a_windows_path() {
    let missing = Model::open(r"D:\models\vader".as_ref(), None);
    let Err(ModelProblem::Folder { other, .. }) = missing else {
        panic!("{missing:?}");
    };
    assert_eq!(other.unwrap(), "/mnt/d/models/vader");
}

#[test]
fn refuses_models_that_are_too_large_before_reading_them() {
    let folder = TempDir::new().unwrap();
    // The files are as long as they say, but take no room on the disk.
    let write = |name: &str, bytes: u64, count: u64| {
        let path = folder.path().join(name);
        let mut start = vec![0; 80];
        start.extend((count as u32).to_le_bytes());
        fs::write(&path, start).unwrap();
        let file = fs::OpenOptions::new().write(true).open(path).unwrap();
        file.set_len(bytes).unwrap();
    };
    let most = MOST_TRIANGLES / 2 + 1;
    write("a.stl", 84 + most * 50, most);
    write("b.stl", 84 + most * 50, most);
    let Err(ModelProblem::TooLarge { triangles, .. }) = Files::find(folder.path(), None) else {
        panic!();
    };
    assert_eq!(triangles, most * 2);
    write("a.stl", MOST_BYTES, 1);
    let Err(ModelProblem::TooLarge { bytes, .. }) = Files::find(folder.path(), None) else {
        panic!();
    };
    assert!(bytes > MOST_BYTES);
}

#[test]
fn reading_can_be_stopped() {
    let folder = folder_with(&cube_on_plate());
    let files = Files::find(folder.path(), None).unwrap();
    assert!(files.read(|read| read < 3).is_none());
    assert!(files.read(|_| true).unwrap().is_ok());
}

#[test]
fn leaves_the_files_as_they_are() {
    let folder = folder_with(&box_with_belt());
    let path = folder.path().join("body.stl");
    let state = || {
        (
            fs::read(&path).unwrap(),
            fs::metadata(&path).unwrap().modified().unwrap(),
        )
    };
    let before = state();
    Model::open(folder.path(), None).unwrap();
    assert_eq!(before, state());
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 3);
}

#[test]
fn a_model_stands_on_its_largest_ground() {
    for up in ["z", "-z", "y", "-y", "x", "-x"] {
        let shapes: Vec<_> = cube_on_plate()
            .into_iter()
            .map(|(name, shape)| (name, standing(&shape, up)))
            .collect();
        let folder = folder_with(&shapes[..2]);
        assert_eq!(Model::open(folder.path(), None).unwrap().up.name(), up);
    }
    // Nothing flat below: the usual direction.
    let folder = folder_with(&[("ball", grooved_ball())]);
    assert_eq!(Model::open(folder.path(), None).unwrap().up.name(), "z");
}

#[test]
fn tells_files_for_printing_from_parts_in_their_places() {
    let is_for_printing = |shapes: &[(&str, Shape)]| {
        let folder = folder_with(shapes);
        Model::open(folder.path(), None).unwrap().for_printing
    };
    assert!(is_for_printing(&for_printing()));
    assert!(!is_for_printing(&for_printing()[..2]));
    assert!(!is_for_printing(&cube_on_plate()));
    assert!(!is_for_printing(&box_with_belt()));
}

#[test]
#[ignore = "needs the owner's model"]
fn reads_the_owners_model() {
    let model = Model::open(&owners_model(), None).unwrap();
    assert_eq!(model.up.name(), "y");
    assert!(!model.for_printing);
    assert!(model.unread.is_empty());
    let same = model.parts.iter().filter(|p| p.files.len() == 3).count();
    assert_eq!((model.parts.len(), same), (22, 1));

    let supported = owners_model().parent().unwrap().join("Presupports/STL");
    assert!(Model::open(&supported, None).unwrap().for_printing);
}
