//! Liest ein bestehendes Repository und erzeugt daraus einen Entwurf.
//!
//! Der Code des Repositories wird nur gelesen, nie ausgeführt und nie auf die
//! Platte geschrieben. Das Konzept steht in `docs/github-import.md`.

mod assemble;
mod code;
mod commands;
pub mod design;
pub mod github;
mod manifest;
pub mod source;
mod text;

use design::Design;
use serde::Serialize;
use source::Repo;

/// Ergebnis eines Imports. `warnings` nennt, was der Import nicht erkannt hat.
#[derive(Debug, Serialize)]
pub struct Import {
    pub design: Design,
    pub warnings: Vec<String>,
}

/// Analysiert ein eingelesenes Repository. Rechnet nur, ohne Netz und Platte.
pub fn analyze(repo: &Repo) -> Import {
    let mut warnings = repo.warnings.clone();
    let mut inventory = manifest::scan(repo, &mut warnings);
    code::scan(repo, &mut inventory, &mut warnings);
    let design = assemble::design(repo, &inventory, &mut warnings);
    Import { design, warnings }
}
