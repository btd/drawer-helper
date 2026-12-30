//! Gives the Windows program its icon and version.

use std::{env, error::Error};

fn main() -> Result<(), Box<dyn Error>> {
    const ICON: &str = "../../packaging/icon.ico";
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=app.rc");
    println!("cargo::rerun-if-changed={ICON}");
    if env::var("CARGO_CFG_WINDOWS").is_err() {
        return Ok(());
    }
    let part = |name| env::var(format!("CARGO_PKG_VERSION_{name}"));
    let numbers = [part("MAJOR")?, part("MINOR")?, part("PATCH")?].join(",");
    let version = env::var("CARGO_PKG_VERSION")?;
    let macros = [format!("NUMBERS={numbers},0"), format!("RELEASE={version}")];
    embed_resource::compile("app.rc", macros).manifest_required()?;
    Ok(())
}
