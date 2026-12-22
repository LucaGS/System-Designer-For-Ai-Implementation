//! ASP.NET Core und Entity Framework Core.

use super::{File, Found, field, link_by_id_fields, list_item, operation, route, unwrap_type};
use crate::design::Cardinality;
use crate::manifest::{FoundEntity, Reference};
use crate::text::{Masked, capture, re};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

const WRAPPERS: &[&str] = &[
    "Task",
    "ValueTask",
    "ActionResult",
    "Results",
    "Ok",
    "IAsyncEnumerable",
];

pub fn operations(files: &[File]) -> Vec<Found> {
    let mut out = Vec::new();
    for file in files {
        controllers(file, &mut out);
        minimal_api(file, &mut out);
    }
    out
}

fn controllers(file: &File, out: &mut Vec<Found>) {
    let text = &file.text;
    for class in re!(r"\bclass\s+(\w+?)(?:Controller)?\b").captures_iter(&text.skeleton) {
        let position = class.get(0).unwrap().start();
        let head = attributes(text, position);
        let head_text = &text.code[head.clone()];
        let is_controller = class[0].ends_with("Controller") || head_text.contains("ApiController");
        let is_abstract = text.skeleton[head.end..position].contains("abstract");
        let Some(body) = text
            .block(position, b'{', b'}')
            .filter(|_| is_controller && !is_abstract)
        else {
            continue;
        };
        let class_route = attribute_string(text, head, "Route").unwrap_or_default();

        for member in text.members(body) {
            let skeleton = &text.skeleton[member.clone()];
            let attributes_end = member.start + attributes_len(skeleton);
            let head = member.start..attributes_end;
            let verbs = re!(r"\bHttp(Get|Post|Put|Patch|Delete|Head|Options)\b");
            let found: Vec<_> = verbs.captures_iter(&text.skeleton[head.clone()]).collect();
            if found.is_empty() {
                continue;
            }
            let rest = &text.code[attributes_end..member.end];
            let signature = re!(
                r"^\s*(?:(?:public|async|virtual|override|sealed|new)\s+)*([\w.]+(?:<[^({]*>)?(?:\[\])?\??)\s*\b(\w+)\s*\("
            );
            let Some(signature) = signature.captures(rest) else {
                continue;
            };
            let method_route = attribute_string(text, head.clone(), "Route");
            for verb in found {
                let end = head.start + verb.get(0).unwrap().end();
                let own = argument_string(text, end..head.end).or_else(|| method_route.clone());
                let own = own.unwrap_or_default();
                let path = match own.strip_prefix("~/").or_else(|| own.strip_prefix('/')) {
                    Some(absolute) => route("", absolute),
                    None => route(&class_route, &own),
                };
                let path = re!(r"(?i)\[controller\]").replace_all(&path, &class[1]);
                let path = re!(r"(?i)\[action\]").replace_all(&path, &signature[2]);
                let mut operation = operation(&verb[1], path.into_owned());
                operation.output = Some(unwrap_type(&signature[1], WRAPPERS))
                    .filter(|ty| {
                        !matches!(
                            *ty,
                            "IActionResult" | "ActionResult" | "Task" | "void" | "IResult"
                        )
                    })
                    .map(Into::into);
                let open = attributes_end + signature.get(0).unwrap().end() - 1;
                operation.input = text
                    .block(open, b'(', b')')
                    .and_then(|parameters| input(&text.code[parameters]));
                out.push((file.path.into(), operation));
            }
        }
    }
}

/// Der erste Parameter, der nach einem übertragenen Objekt aussieht.
fn input(parameters: &str) -> Option<String> {
    parameters.split(',').find_map(|parameter| {
        if parameter.contains("[FromServices]") {
            return None;
        }
        let parameter = re!(r"\[[^\]]*\]").replace_all(parameter, "");
        let ty = capture(re!(r"^\s*([\w.<>?]+(?:\[\])?)\s+\w+"), &parameter)?;
        let is_interface = re!(r"^I[A-Z]").is_match(&ty) && ty != "IFormFile";
        let is_known = [
            "CancellationToken",
            "Guid",
            "DateTime",
            "DateOnly",
            "HttpContext",
            "HttpRequest",
        ]
        .contains(&ty.trim_end_matches('?'));
        (ty.starts_with(char::is_uppercase) && !is_interface && !is_known).then_some(ty)
    })
}

fn minimal_api(file: &File, out: &mut Vec<Found>) {
    let code = &file.text.code;
    let mut groups: BTreeMap<String, String> = BTreeMap::new();
    for group in re!(r#"(\w+)\s*=\s*(\w+)\s*\.\s*MapGroup\(\s*"([^"]*)""#).captures_iter(code) {
        let prefix = groups.get(&group[2]).cloned().unwrap_or_default();
        groups.insert(group[1].into(), route(&prefix, &group[3]));
    }
    for call in
        re!(r#"(\w+)\s*\.\s*Map(Get|Post|Put|Patch|Delete)\(\s*"([^"]*)""#).captures_iter(code)
    {
        let prefix = groups.get(&call[1]).map(String::as_str).unwrap_or_default();
        out.push((
            file.path.into(),
            operation(&call[2], route(prefix, &call[3])),
        ));
    }
}

/// Bereich mit den Attributen direkt vor einer Klasse.
fn attributes(text: &Masked, position: usize) -> Range<usize> {
    let before = &text.skeleton[..position];
    let start = before.rfind(['{', '}', ';']).map_or(0, |i| i + 1);
    start..start + attributes_len(&text.skeleton[start..position])
}

/// Länge der führenden `[…]`-Blöcke.
fn attributes_len(skeleton: &str) -> usize {
    let bytes = skeleton.as_bytes();
    let (mut depth, mut end) = (0usize, 0);
    for (i, byte) in bytes.iter().enumerate() {
        match byte {
            b'[' => depth += 1,
            b']' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    end = i + 1;
                }
            }
            _ if depth == 0 && !byte.is_ascii_whitespace() => break,
            _ => {}
        }
    }
    end
}

fn attribute_string(text: &Masked, range: Range<usize>, name: &str) -> Option<String> {
    let found = text.skeleton[range.clone()]
        .match_indices(name)
        .find(|(i, _)| {
            let before = text.skeleton[range.start..range.start + i].trim_end();
            before.ends_with(['[', ','])
        })?;
    argument_string(text, range.start + found.0 + name.len()..range.end)
}

/// Erste Zeichenkette in der Klammer, die direkt am Anfang des Bereichs öffnet.
fn argument_string(text: &Masked, range: Range<usize>) -> Option<String> {
    if !text.skeleton[range.clone()].starts_with('(') {
        return None;
    }
    let arguments = text.block(range.start, b'(', b')')?;
    // `[HttpGet(Name = "x")]` benennt nur die Route.
    if re!(r"^\s*(Name|Order)\s*=").is_match(&text.skeleton[arguments.clone()]) {
        return None;
    }
    text.strings(arguments).first().map(|text| text.to_string())
}

pub fn entities(files: &[File]) -> Vec<FoundEntity> {
    let mut names = BTreeSet::new();
    for file in files {
        for set in re!(r"\bDbSet<\s*(?:[\w]+\.)*(\w+)\s*>\s+\w+").captures_iter(&file.text.skeleton)
        {
            names.insert(set[1].to_string());
        }
    }
    let mut classes = BTreeMap::new();
    for (index, file) in files.iter().enumerate() {
        for class in re!(r"\bclass\s+(\w+)[^{;]*").captures_iter(&file.text.skeleton) {
            let start = class.get(0).unwrap().start();
            let base = capture(re!(r":\s*(\w+)"), &class[0]);
            classes
                .entry(class[1].to_string())
                .or_insert((index, start, base));
        }
    }

    let mut entities = Vec::new();
    for name in &names {
        let Some((index, start, _)) = classes.get(name) else {
            continue;
        };
        let file = &files[*index];
        let mut entity = FoundEntity {
            name: name.clone(),
            file: file.path.into(),
            description: file.text.doc_before(*start),
            fields: Vec::new(),
            references: Vec::new(),
        };
        // Basisklassen wie `BaseEntity` zuerst, sie enthalten meist die ID.
        let mut chain = Vec::new();
        let mut next = Some(name.clone());
        while let Some((index, start, base)) = next.as_ref().and_then(|name| classes.get(name)) {
            if chain.contains(&(*index, *start)) {
                break;
            }
            chain.push((*index, *start));
            next = base.clone();
        }
        for (index, start) in chain.into_iter().rev() {
            properties(&files[index].text, start, &names, &mut entity);
        }
        entities.push(entity);
    }
    link_by_id_fields(&mut entities);
    entities
}

fn properties(text: &Masked, start: usize, names: &BTreeSet<String>, entity: &mut FoundEntity) {
    let head = &text.code[attributes(text, start)];
    let unique = capture(
        re!(r"\bIndex\(\s*nameof\(\s*(\w+)\s*\)\s*,\s*IsUnique\s*=\s*true"),
        head,
    );
    let key = capture(re!(r"\bPrimaryKey\(\s*nameof\(\s*(\w+)\s*\)\s*\)"), head);
    let Some(body) = text.block(start, b'{', b'}') else {
        return;
    };
    for member in text.members(body) {
        let skeleton = &text.skeleton[member.clone()];
        let attributes = &text.code[member.start..member.start + attributes_len(skeleton)];
        let property = re!(
            r"^\s*public\s+(?:(?:required|virtual|new|override)\s+)*([\w.]+(?:<[^{};()]*>)?(?:\[\])?\??)\s+(\w+)\s*\{\s*get\s*;"
        );
        // Der Startwert `= …;` bildet einen eigenen Abschnitt ohne `public` und fällt hier heraus.
        let after = skeleton[attributes_len(skeleton)..].trim_start_matches(|c| c != 'p');
        let Some(property) = property.captures(after) else {
            continue;
        };
        if attributes.contains("NotMapped") {
            continue;
        }
        let (ty, name) = (&property[1], &property[2]);
        let short = |ty: &str| {
            ty.trim_end_matches('?')
                .rsplit('.')
                .next()
                .unwrap_or_default()
                .to_string()
        };
        if let Some(target) = list_item(ty).map(short).filter(|ty| names.contains(ty)) {
            entity.references.push(Reference {
                target,
                label: name.into(),
                cardinality: Cardinality::OneToMany,
            });
            continue;
        }
        if names.contains(&short(ty)) {
            entity.references.push(Reference {
                target: short(ty),
                label: name.into(),
                cardinality: Cardinality::ManyToOne,
            });
            continue;
        }
        let mut rules = Vec::new();
        let is_id = name == "Id" || name.eq_ignore_ascii_case(&format!("{}Id", entity.name));
        if re!(r"\bKey\b").is_match(attributes) || key.as_deref() == Some(name) || is_id {
            rules.push("Primärschlüssel".into());
        }
        if re!(r"\bRequired\b").is_match(attributes) {
            rules.push("Pflichtfeld".into());
        }
        if let Some(max) = capture(re!(r"\b(?:MaxLength|StringLength)\(\s*(\d+)"), attributes) {
            rules.push(format!("höchstens {max} Zeichen"));
        }
        if unique.as_deref() == Some(name) {
            rules.push("eindeutig".into());
        }
        entity.fields.push(field(name, ty, rules));
    }
}
