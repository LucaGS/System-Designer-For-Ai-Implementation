//! Tabellen aus SQL-Dateien, in der Reihenfolge ihrer Dateinamen wie bei Migrationen.

use super::{add_rule, field};
use crate::design::Cardinality;
use crate::manifest::{FoundEntity, Reference};
use crate::text::{Masked, Syntax, capture, re};
use std::ops::Range;

const NAME: &str = r#"(?:["`\[]?\w+["`\]]?\.)?["`\[]?(\w+)["`\]]?"#;

pub fn entities(files: &[(&str, &str)]) -> Vec<FoundEntity> {
    let statement = regex::Regex::new(&format!(
        r"(?i)\b(CREATE\s+TABLE|ALTER\s+TABLE|DROP\s+TABLE)\s+(?:IF\s+(?:NOT\s+)?EXISTS\s+)?(?:ONLY\s+)?{NAME}"
    ))
    .expect("gültiger Ausdruck");
    let mut tables: Vec<FoundEntity> = Vec::new();
    for (path, text) in files {
        // Rückwärts-Migrationen würden alles wieder löschen.
        if path.ends_with(".down.sql") || path.ends_with("/down.sql") {
            continue;
        }
        let text = Masked::new(text, Syntax::Sql);
        for found in statement.captures_iter(&text.code) {
            let end = found.get(0).unwrap().end();
            let name = &found[2];
            let keyword = found[1].to_ascii_uppercase();
            let known = tables
                .iter()
                .position(|table| table.name.eq_ignore_ascii_case(name));
            if keyword.starts_with("CREATE") {
                if known.is_some() || !text.skeleton[end..].trim_start().starts_with('(') {
                    continue;
                }
                let Some(body) = text.block(end, b'(', b')') else {
                    continue;
                };
                let mut table = FoundEntity {
                    name: name.into(),
                    file: path.to_string(),
                    description: None,
                    fields: Vec::new(),
                    references: Vec::new(),
                };
                for part in split_commas(&text.skeleton, body) {
                    column(&text.code[part], &mut table);
                }
                tables.push(table);
            } else if let Some(index) = known {
                if keyword.starts_with("DROP") {
                    tables.remove(index);
                    continue;
                }
                let stop = text.skeleton[end..]
                    .find(';')
                    .map_or(text.skeleton.len(), |i| end + i);
                for part in split_commas(&text.skeleton, end..stop) {
                    let part = text.code[part].trim();
                    if let Some(added) =
                        re!(r"(?i)^ADD\s+(?:COLUMN\s+)?(?:IF\s+NOT\s+EXISTS\s+)?").find(part)
                    {
                        column(&part[added.end()..], &mut tables[index]);
                    } else if let Some(dropped) =
                        re!(r#"(?i)^DROP\s+COLUMN\s+(?:IF\s+EXISTS\s+)?["`\[]?(\w+)"#)
                            .captures(part)
                    {
                        tables[index]
                            .fields
                            .retain(|field| !field.name.eq_ignore_ascii_case(&dropped[1]));
                        tables[index]
                            .references
                            .retain(|r| !r.label.eq_ignore_ascii_case(&dropped[1]));
                    }
                }
            }
        }
    }
    let names: Vec<String> = tables.iter().map(|table| table.name.clone()).collect();
    for table in &mut tables {
        for reference in &mut table.references {
            if let Some(name) = names
                .iter()
                .find(|name| name.eq_ignore_ascii_case(&reference.target))
            {
                reference.target = name.clone();
            }
        }
    }
    tables
}

fn split_commas(skeleton: &str, range: Range<usize>) -> Vec<Range<usize>> {
    let (mut depth, mut start, mut parts) = (0usize, range.start, Vec::new());
    for i in range.clone() {
        match skeleton.as_bytes()[i] {
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                parts.push(start..i);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(start..range.end);
    parts
}

fn column(text: &str, table: &mut FoundEntity) {
    let text = text.trim();
    let target = regex_references();
    if re!(r"(?i)^(CONSTRAINT|PRIMARY|FOREIGN|UNIQUE|CHECK|KEY|INDEX|EXCLUDE|LIKE)\b")
        .is_match(text)
    {
        let columns = |pattern| {
            let list = capture(pattern, text).unwrap_or_default();
            list.split(',')
                .map(|name| name.trim().trim_matches(['"', '`', '[', ']']).to_string())
                .collect::<Vec<_>>()
        };
        let mut mark = |names: Vec<String>, rule: &str| {
            for field in table
                .fields
                .iter_mut()
                .filter(|field| names.contains(&field.name))
            {
                if !field.rule.as_ref().is_some_and(|old| old.contains(rule)) {
                    add_rule(field, rule.into());
                }
            }
        };
        mark(
            columns(re!(r"(?i)PRIMARY\s+KEY\s*\(([^)]*)\)")),
            "Primärschlüssel",
        );
        let unique = columns(re!(r"(?i)UNIQUE\s*(?:KEY\s*\w*\s*)?\(([^)]*)\)"));
        if unique.len() == 1 {
            mark(unique, "eindeutig");
        }
        let foreign = columns(re!(r"(?i)FOREIGN\s+KEY\s*\(([^)]*)\)"));
        if let (Some(found), Some(label)) = (
            target.captures(text),
            foreign.first().filter(|name| !name.is_empty()),
        ) {
            mark(foreign.clone(), &format!("verweist auf {}", &found[1]));
            table.references.push(Reference {
                target: found[1].into(),
                label: label.clone(),
                cardinality: Cardinality::ManyToOne,
            });
        }
        return;
    }
    let definition = re!(
        r#"(?is)^["`\[]?(\w+)["`\]]?\s+(\w+(?:\s+(?:precision|varying|unsigned))?(?:\s*\([^)]*\))?(?:\s+with(?:out)?\s+time\s+zone)?(?:\[\])?)"#
    );
    let Some(found) = definition.captures(text) else {
        return;
    };
    let mut rules = Vec::new();
    if re!(r"(?i)\bPRIMARY\s+KEY\b").is_match(text) {
        rules.push("Primärschlüssel".into());
    } else if re!(r"(?i)\bNOT\s+NULL\b").is_match(text) {
        rules.push("Pflichtfeld".into());
    }
    if re!(r"(?i)\bUNIQUE\b").is_match(text) {
        rules.push("eindeutig".into());
    }
    if let Some(target) = target.captures(text) {
        rules.push(format!("verweist auf {}", &target[1]));
        table.references.push(Reference {
            target: target[1].into(),
            label: found[1].into(),
            cardinality: Cardinality::ManyToOne,
        });
    }
    table
        .fields
        .push(field(&found[1], &found[2].to_ascii_lowercase(), rules));
}

fn regex_references() -> &'static regex::Regex {
    re!(r#"(?i)\bREFERENCES\s+(?:["`\[]?\w+["`\]]?\.)?["`\[]?(\w+)"#)
}
