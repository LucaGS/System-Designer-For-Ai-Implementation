//! Axum-Routen.

use super::{File, Found, operation, route};
use crate::text::{Masked, re};
use std::ops::Range;

pub fn operations(files: &[File], warnings: &mut Vec<String>) -> Vec<Found> {
    let mut out = Vec::new();
    for file in files {
        let text = &file.text;
        let routers = Routers::new(text);
        for call in re!(r"\.\s*route\(").find_iter(&text.skeleton) {
            let Some(arguments) = text.block(call.start(), b'(', b')') else {
                continue;
            };
            let Some(path) = text
                .strings(arguments.clone())
                .first()
                .map(|path| path.to_string())
            else {
                continue;
            };
            let path = route(&routers.prefix(call.start(), 0), &path);
            let methods = re!(r"\b(get|post|put|patch|delete|any)(?:_service)?\s*(?:::<[^(]*>)?\(");
            for method in methods.captures_iter(&text.skeleton[arguments.clone()]) {
                // Nur Aufrufe auf oberster Ebene: `get(a).post(b)`, nicht die Argumente darin.
                let position = method.get(0).expect("Treffer").start();
                let before = &text.skeleton[arguments.start..arguments.start + position];
                if before.matches('(').count() != before.matches(')').count() {
                    continue;
                }
                let found = operation(&method[1], path.clone());
                let handler = text.block(arguments.start + position, b'(', b')');
                if let Some(source) =
                    handler.and_then(|range| handler_file(files, text.skeleton[range].trim()))
                {
                    out.push((source, found.clone()));
                }
                out.push((file.path.into(), found));
            }
        }
        if routers.unresolved {
            warnings.push(format!(
                "`{}` bindet Routen aus einer anderen Stelle mit `nest` ein. Deren Präfix fehlt in den erkannten Pfaden.",
                file.path
            ));
        }
    }
    out
}

/// Datei zu einem Verweis wie `designs::list`, falls sie eindeutig ist.
fn handler_file(files: &[File], handler: &str) -> Option<String> {
    let module = re!(r"^(?:\w+::)*(\w+)::\w+").captures(handler)?;
    let (file, folder) = (
        format!("/{}.rs", &module[1]),
        format!("/{}/mod.rs", &module[1]),
    );
    let mut fitting =
        (files.iter()).filter(|other| other.path.ends_with(&file) || other.path.ends_with(&folder));
    let found = fitting.next()?;
    fitting.next().is_none().then(|| found.path.to_string())
}

/// Router in lokalen Variablen und die Stellen, an denen sie eingebunden werden.
struct Routers {
    variables: Vec<(String, Range<usize>)>,
    /// Variable, Stelle und Präfix; bei `merge` ist das Präfix leer.
    uses: Vec<(String, usize, String)>,
    unresolved: bool,
}

impl Routers {
    fn new(text: &Masked) -> Self {
        let mut variables = Vec::new();
        for found in re!(r"\blet\s+(?:mut\s+)?(\w+)\s*(?::[^=;]+)?=").captures_iter(&text.skeleton)
        {
            let start = found.get(0).expect("Treffer").end();
            let mut depth = 0i32;
            let end = text.skeleton[start..].bytes().position(|byte| {
                match byte {
                    b'(' | b'{' | b'[' => depth += 1,
                    b')' | b'}' | b']' => depth -= 1,
                    _ => {}
                }
                depth < 0 || (depth == 0 && byte == b';')
            });
            let end = end.map_or(text.skeleton.len(), |end| start + end);
            variables.push((found[1].to_string(), start..end));
        }

        let (mut uses, mut unresolved) = (Vec::new(), false);
        for call in re!(r"\.\s*(nest|merge)\(").captures_iter(&text.skeleton) {
            let start = call.get(0).expect("Treffer").start();
            let Some(arguments) = text.block(start, b'(', b')') else {
                continue;
            };
            let is_nest = &call[1] == "nest";
            let prefix = text
                .strings(arguments.clone())
                .first()
                .map(|text| text.to_string());
            let target = text.skeleton[arguments].trim().trim_end_matches(',');
            let target = target.rsplit(',').next().unwrap_or_default().trim();
            if variables.iter().any(|(name, _)| name == target) {
                let prefix = prefix.filter(|_| is_nest).unwrap_or_default();
                uses.push((target.to_string(), start, prefix));
            } else {
                unresolved |= is_nest;
            }
        }
        Self {
            variables,
            uses,
            unresolved,
        }
    }

    /// Präfix einer Stelle: Steht sie in einer Router-Variablen, zählt deren Einbindung.
    fn prefix(&self, position: usize, depth: usize) -> String {
        let inside = self
            .variables
            .iter()
            .filter(|(_, range)| range.contains(&position));
        let Some((name, _)) = inside.min_by_key(|(_, range)| range.len()) else {
            return String::new();
        };
        match self.uses.iter().find(|(target, ..)| target == name) {
            Some((_, position, prefix)) if depth < 10 => {
                format!("{}{prefix}", self.prefix(*position, depth + 1))
            }
            _ => String::new(),
        }
    }
}
