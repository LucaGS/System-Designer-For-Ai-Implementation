//! Symfony-Routen und Doctrine-Entitäten mit PHP-Attributen.

use super::{File, Found, field, operation, route};
use crate::design::Cardinality;
use crate::manifest::{FoundEntity, Reference};
use crate::text::{Masked, capture, re};
use std::ops::Range;

pub fn operations(files: &[File]) -> Vec<Found> {
    let mut out = Vec::new();
    for file in files {
        let text = &file.text;
        let Some(class) = re!(r"\bclass\s+\w+").find(&text.skeleton) else {
            continue;
        };
        let Some(body) = text.block(class.end(), b'{', b'}') else {
            continue;
        };
        let head = text.skeleton[..class.start()]
            .rfind(';')
            .map_or(0, |i| i + 1)..class.start();
        let prefix = attribute(text, head, "Route")
            .and_then(|a| path(text, a))
            .unwrap_or_default();
        for member in text.members(body) {
            for start in re!(r"\bRoute\(").find_iter(&text.skeleton[member.clone()]) {
                let start = member.start + start.start();
                let Some(arguments) = text.block(start, b'(', b')') else {
                    continue;
                };
                let methods = re!(r"methods\s*[:=]\s*\[?([^\])]*)")
                    .captures(&text.code[arguments.clone()])
                    .map(|found| found[1].to_string())
                    .unwrap_or_default();
                let mut methods: Vec<String> = re!(r"\w+")
                    .find_iter(&methods)
                    .map(|m| m.as_str().into())
                    .collect();
                if methods.is_empty() {
                    methods.push("ANY".into());
                }
                let path = path(text, arguments).unwrap_or_default();
                for method in methods {
                    out.push((file.path.into(), operation(&method, route(&prefix, &path))));
                }
            }
        }
    }
    out
}

fn path(text: &Masked, arguments: Range<usize>) -> Option<String> {
    let skeleton = &text.skeleton[arguments.clone()];
    let start = match re!(r"\bpath\s*:\s*").find(skeleton) {
        Some(named) => named.end(),
        None if re!(r"^\s*\w+\s*:").is_match(skeleton) => return None,
        None => 0,
    };
    let strings = text.strings(arguments.start + start..arguments.end);
    strings.first().map(|path| path.to_string())
}

/// Argumente eines Attributs, leer bei einem Attribut ohne Klammer.
fn attribute(text: &Masked, range: Range<usize>, name: &str) -> Option<Range<usize>> {
    let skeleton = &text.skeleton[range.clone()];
    let (found, _) = skeleton.match_indices(name).find(|(i, _)| {
        skeleton[..*i].ends_with(['[', '\\', ' ', ','])
            && !skeleton[i + name.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')
    })?;
    let end = range.start + found + name.len();
    if text.skeleton[end..].starts_with('(') {
        text.block(end, b'(', b')')
    } else {
        Some(end..end)
    }
}

pub fn entities(files: &[File]) -> Vec<FoundEntity> {
    let mut entities = Vec::new();
    for file in files {
        let text = &file.text;
        let Some(class) = re!(r"\bclass\s+(\w+)").captures(&text.skeleton) else {
            continue;
        };
        let start = class.get(0).unwrap().start();
        let head = text.skeleton[..start].rfind(';').map_or(0, |i| i + 1)..start;
        if attribute(text, head, "Entity").is_none() {
            continue;
        }
        let Some(body) = text.block(start, b'{', b'}') else {
            continue;
        };
        let mut entity = FoundEntity {
            name: class[1].into(),
            file: file.path.into(),
            description: text.doc_before(start),
            fields: Vec::new(),
            references: Vec::new(),
        };
        for member in text.members(body) {
            let declaration = re!(
                r"\b(?:private|protected|public)\s+(?:readonly\s+)?(\??[\w\\|]+)\s+\$(\w+)\s*(?:=|$)"
            );
            let Some(declaration) = declaration.captures(&text.skeleton[member.clone()]) else {
                continue;
            };
            let head = member.start..member.start + declaration.get(0).unwrap().start();
            let (ty, name) = (&declaration[1], &declaration[2]);
            let relation = [
                ("ManyToOne", Cardinality::ManyToOne),
                ("OneToOne", Cardinality::OneToOne),
                ("OneToMany", Cardinality::OneToMany),
                ("ManyToMany", Cardinality::ManyToMany),
            ]
            .into_iter()
            .find_map(|(name, cardinality)| {
                Some((attribute(text, head.clone(), name)?, cardinality))
            });
            if let Some((arguments, cardinality)) = relation {
                let arguments = &text.code[arguments];
                let target = capture(re!(r"targetEntity\s*:\s*\\?(?:\w+\\)*(\w+)"), arguments)
                    .unwrap_or_else(|| {
                        ty.trim_start_matches('?')
                            .rsplit('\\')
                            .next()
                            .unwrap_or_default()
                            .into()
                    });
                if !arguments.contains("mappedBy") {
                    entity.references.push(Reference {
                        target,
                        label: name.into(),
                        cardinality,
                    });
                }
                continue;
            }
            let Some(column) = attribute(text, head.clone(), "Column") else {
                continue;
            };
            let column = &text.code[column];
            let mut rules = Vec::new();
            if attribute(text, head, "Id").is_some() {
                rules.push("Primärschlüssel".into());
            }
            if re!(r"unique\s*:\s*true").is_match(column) {
                rules.push("eindeutig".into());
            }
            if let Some(max) = capture(re!(r"\blength\s*:\s*(\d+)"), column) {
                rules.push(format!("höchstens {max} Zeichen"));
            }
            entity.fields.push(field(name, ty, rules));
        }
        entities.push(entity);
    }
    entities
}
