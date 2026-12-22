//! Probiert den Import von Hand aus: `cargo run -- <GitHub-Adresse oder Ordner>`

use importer::github::{self, RepoRef};
use importer::source::{Limits, Repo};
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let Some(source) = std::env::args().nth(1) else {
        eprintln!("Aufruf: importer <GitHub-Adresse oder Ordner>");
        return ExitCode::from(2);
    };
    match run(&source) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(source: &str) -> Result<(), Box<dyn std::error::Error>> {
    let limits = Limits::default();
    let repo = if Path::new(source).is_dir() {
        Repo::from_dir(Path::new(source), &limits)?
    } else {
        let token = std::env::var("GITHUB_TOKEN").ok();
        github::fetch(&RepoRef::parse(source)?, token.as_deref(), &limits)?
    };
    let import = importer::analyze(&repo);
    println!("{}", serde_json::to_string_pretty(&import.design)?);
    for warning in &import.warnings {
        eprintln!("Hinweis: {warning}");
    }
    Ok(())
}
