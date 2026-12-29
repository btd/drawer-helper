use std::path::PathBuf;

use clap::{Parser, Subcommand};
use paint_helper::mcp::PaintServer;
use rmcp::{ServiceExt, transport::stdio};

/// Find paint recipes from the paints you own.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Serve the tools to an agent over stdin and stdout.
    Mcp {
        /// Folder with shelf.json. Default: paint-helper in your home folder.
        #[arg(long)]
        data_dir: Option<PathBuf>,
    },
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Stdout carries only protocol messages.
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .init();
    let Command::Mcp { data_dir } = Cli::parse().command;
    let data_dir = match data_dir {
        Some(dir) => dir,
        None => std::env::home_dir()
            .ok_or("no home folder found, use --data-dir")?
            .join("paint-helper"),
    };
    PaintServer::new(data_dir)
        .serve(stdio())
        .await?
        .waiting()
        .await?;
    Ok(())
}
