use anyhow::Result;
use clap::Parser;

mod app;
mod aur;
mod package;
mod package_list;
mod ui;

use app::App;

#[derive(Parser)]
#[command(name = "aur-tv")]
#[command(about = "A TUI AUR helper with fuzzy search")]
struct Cli {
    query: Option<String>,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    println!("Creating app...");
    let mut app = App::new().await?;
    println!("App created, starting TUI...");

    if let Some(query) = cli.query {
        app.search_input = query;
        app.filter_packages();
    }

    app.run().await?;
    Ok(())
}
