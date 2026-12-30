//! Starts the program as a user or an agent does.

use std::{
    io::Write as _,
    path::Path,
    process::{Command, Output, Stdio},
};

const HELLO: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"shelf_add","arguments":{"paints":[{"code":"72.001"}]}}}
"#;

/// Runs it without a screen, and closes its input after `input`.
fn run(args: &[&str], home: &Path, input: &str) -> Output {
    let mut program = Command::new(env!("CARGO_BIN_EXE_paint-helper"))
        .args(args)
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    program
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    program.wait_with_output().unwrap()
}

#[test]
fn the_data_folder_is_given_before_or_after_the_command() {
    let home = tempfile::tempdir().unwrap();
    let other = home.path().join("other");
    let folder = other.to_str().unwrap();
    let calls: [(&[&str], _); 3] = [
        (&["mcp", "--data-dir", folder], &other),
        (&["--data-dir", folder, "mcp"], &other),
        (&["mcp"], &home.path().join(".paint-helper")),
    ];
    for (args, expected) in calls {
        let done = run(args, home.path(), HELLO);
        assert!(done.status.success(), "{args:?}");
        let shelf = expected.join("shelf.json");
        assert!(shelf.exists(), "{args:?}: {done:?}");
        std::fs::remove_file(shelf).unwrap();
    }
}

#[test]
fn serving_an_agent_prints_only_messages() {
    let home = tempfile::tempdir().unwrap();
    let done = run(&["mcp"], home.path(), HELLO);
    let text = String::from_utf8(done.stdout).unwrap();
    assert!(text.lines().count() >= 2, "{text}");
    for line in text.lines() {
        let message: serde_json::Value = serde_json::from_str(line).unwrap();
        assert_eq!(message["jsonrpc"], "2.0");
    }
}

#[test]
fn serving_an_agent_ends_with_its_input() {
    let home = tempfile::tempdir().unwrap();
    let done = run(&["mcp"], home.path(), "");
    assert!(done.stdout.is_empty(), "{done:?}");
    let remembered = home.path().join(".paint-helper/desktop.json");
    assert!(!remembered.exists(), "the app has started");
}

#[test]
fn the_help_names_what_a_user_needs() {
    let home = tempfile::tempdir().unwrap();
    let done = run(&["--help"], home.path(), "");
    let text = String::from_utf8(done.stdout).unwrap();
    assert!(
        text.contains("mcp") && text.contains("--data-dir"),
        "{text}"
    );
    assert!(!text.contains("dock-action"), "{text}");
}

#[test]
fn a_project_at_the_icon_is_a_number() {
    let home = tempfile::tempdir().unwrap();
    for wrong in ["knight", "1.5", ""] {
        let done = run(&["--dock-action", wrong], home.path(), "");
        let text = String::from_utf8(done.stderr).unwrap();
        assert!(!done.status.success(), "{wrong}");
        assert!(text.contains("--dock-action"), "{text}");
    }
}

#[cfg(not(feature = "desktop"))]
#[test]
fn a_build_without_app_says_what_works() {
    let home = tempfile::tempdir().unwrap();
    let done = run(&[], home.path(), "");
    let text = String::from_utf8(done.stderr).unwrap();
    assert!(!done.status.success());
    assert!(
        text.contains("no app") && text.contains("paint-helper mcp"),
        "{text}"
    );
}

#[cfg(all(feature = "desktop", target_os = "linux"))]
#[test]
fn without_a_screen_the_app_says_why_it_does_not_start() {
    let home = tempfile::tempdir().unwrap();
    let done = run(&[], home.path(), "");
    let text = String::from_utf8(done.stderr).unwrap();
    assert!(!done.status.success());
    assert!(text.contains("no screen"), "{text}");
}
