//! The kept Windows shaders belong to the locked version of GPUI.

use std::{env, fs, path::Path, process::Command};

use sha2::{Digest, Sha256};

const MODULES: [&str; 8] = [
    "quad",
    "opaque_quad",
    "shadow",
    "path_tile",
    "underline",
    "monochrome_sprite",
    "subpixel_sprite",
    "polychrome_sprite",
];

fn kept() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("shaders")
}

#[test]
fn all_shaders_are_there() {
    for module in MODULES {
        for stage in ["vs", "ps"] {
            let path = kept().join(format!("{module}_{stage}.cso"));
            let content = fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            assert!(content.starts_with(b"DXBC"), "{}", path.display());
        }
    }
}

#[test]
fn shaders_are_made_from_the_locked_gpui() {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--locked", "--offline"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let packages = metadata["packages"].as_array().unwrap();
    let renderers: Vec<_> = packages
        .iter()
        .filter(|package| package["name"] == "gpui_renderer_d3d11")
        .collect();
    let [renderer] = renderers[..] else {
        panic!("expected one renderer, found {}", renderers.len());
    };
    let manifest = Path::new(renderer["manifest_path"].as_str().unwrap());
    let source = fs::read(manifest.with_file_name("src").join("shaders.hlsl")).unwrap();
    let hash: String = Sha256::digest(source)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let made_from = fs::read_to_string(kept().join("source.sha256")).unwrap();
    assert_eq!(made_from.trim(), hash, "run crates/desktop/shaders/make.sh");
}
