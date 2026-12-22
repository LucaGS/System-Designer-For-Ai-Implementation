//! Datenmodelle aus Prisma-Schemadateien.

use super::field;
use crate::design::Cardinality;
use crate::manifest::{FoundEntity, Reference};
use crate::source::Repo;
use crate::text::{capture, re};

/// Datenbank aus dem `datasource`-Block.
pub fn engine(repo: &Repo) -> Option<(&str, &'static str)> {
    repo.files
        .iter()
        .filter(|(path, _)| path.ends_with(".prisma"))
        .find_map(|(path, text)| {
            let provider = capture(
                re!(r#"datasource\s+\w+\s*\{[^}]*?provider\s*=\s*"(\w+)""#),
                text,
            )?;
            let engine = match provider.as_str() {
                "postgresql" | "postgres" | "cockroachdb" => "PostgreSQL",
                "mysql" => "MySQL",
                "sqlite" => "SQLite",
                "sqlserver" => "SQL Server",
                "mongodb" => "MongoDB",
                _ => return None,
            };
            Some((path.as_str(), engine))
        })
}

pub fn entities(files: &[(&str, &str)]) -> Vec<FoundEntity> {
    let models = || {
        files.iter().flat_map(|(path, text)| {
            re!(r"(?ms)^model\s+(\w+)\s*\{(.*?)^\}")
                .captures_iter(text)
                .map(move |model| (path, model))
        })
    };
    let names: Vec<String> = models().map(|(_, model)| model[1].to_string()).collect();
    models()
        .map(|(path, model)| {
            let mut entity = FoundEntity {
                name: model[1].into(),
                file: path.to_string(),
                description: None,
                fields: Vec::new(),
                references: Vec::new(),
            };
            for line in model[2].lines() {
                let line = line.split("//").next().unwrap_or_default();
                let Some(found) = re!(r"^\s*(\w+)\s+(\w+)(\[\]|\?)?(.*)$").captures(line) else {
                    continue;
                };
                let suffix = found.get(3).map_or("", |m| m.as_str());
                let (name, ty, rest) = (&found[1], &found[2], &found[4]);
                if names.iter().any(|name| name == ty) {
                    let cardinality = if suffix == "[]" {
                        Cardinality::OneToMany
                    } else if rest.contains("@relation(") {
                        Cardinality::ManyToOne
                    } else {
                        continue; // Gegenseite einer 1:1-Beziehung
                    };
                    entity.references.push(Reference {
                        target: ty.into(),
                        label: name.into(),
                        cardinality,
                    });
                    continue;
                }
                let mut rules = Vec::new();
                if rest.contains("@id") {
                    rules.push("Primärschlüssel".into());
                }
                if rest.contains("@unique") {
                    rules.push("eindeutig".into());
                }
                entity
                    .fields
                    .push(field(name, &format!("{ty}{suffix}"), rules));
            }
            entity
        })
        .collect()
}
