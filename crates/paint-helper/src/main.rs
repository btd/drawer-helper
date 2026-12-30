use std::{error::Error, path::PathBuf};

use clap::{Parser, Subcommand};
use paint_helper::mcp::PaintServer;
use rmcp::{ServiceExt, transport::stdio};

/// Find paint recipes from the paints you own. Without a command, this opens the app.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    /// Folder with your shelf and projects. Default: paint-helper in your home folder.
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,
    /// Windows starts the program with this when a project is chosen at its icon.
    #[arg(long, hide = true)]
    dock_action: Option<usize>,
}

#[derive(Subcommand)]
enum Command {
    /// Serve the tools to an agent over stdin and stdout.
    Mcp,
}

fn main() -> Result<(), Box<dyn Error>> {
    // Stdout carries only protocol messages.
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .init();
    let cli = Cli::parse();
    let data_dir = match cli.data_dir {
        Some(dir) => dir,
        None => std::env::home_dir()
            .ok_or("no home folder found, use --data-dir")?
            .join("paint-helper"),
    };
    match cli.command {
        Some(Command::Mcp) => serve(data_dir),
        None => show(data_dir, cli.dock_action),
    }
}

#[tokio::main]
async fn serve(data_dir: PathBuf) -> Result<(), Box<dyn Error>> {
    PaintServer::new(data_dir)
        .serve(stdio())
        .await?
        .waiting()
        .await?;
    Ok(())
}

#[cfg(feature = "desktop")]
fn show(data_dir: PathBuf, recent: Option<usize>) -> Result<(), Box<dyn Error>> {
    #[cfg(windows)]
    close_own_console();
    paint_desktop::run(data_dir, recent)
}

/// A double-click opens a console only for this program. One it was started from stays.
#[cfg(all(windows, feature = "desktop"))]
fn close_own_console() {
    use windows_sys::Win32::System::Console::{FreeConsole, GetConsoleProcessList};
    let mut processes = [0; 2];
    // SAFETY: the pointer and the length describe `processes`.
    let count = unsafe { GetConsoleProcessList(processes.as_mut_ptr(), processes.len() as u32) };
    if count == 1 {
        // SAFETY: has no preconditions. Later writes to the console fail without harm.
        unsafe { FreeConsole() };
    }
}

#[cfg(not(feature = "desktop"))]
fn show(_: PathBuf, _: Option<usize>) -> Result<(), Box<dyn Error>> {
    Err("this build has no app. Use `paint-helper mcp` to serve an agent".into())
}
