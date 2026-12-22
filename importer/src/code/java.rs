//! Spring MVC und JPA.

use super::{File, Found, field, link_by_id_fields, list_item, operation, route, unwrap_type};
use crate::design::Cardinality;
use crate::manifest::{FoundEntity, Reference};
use crate::text::{Masked, capture, re};
use std::collections::BTreeMap;
use std::ops::Range;

const WRAPPERS: &[&str] = &[
    "ResponseEntity",
    "Mono",
    "Flux",
    "CompletableFuture",
    "HttpEntity",
];

pub fn operations(files: &[File]) -> Vec<Found> {
    let mut out = Vec::new();
    for file in files {
        let text = &file.text;
        let Some(class) = re!(r"@(?:Rest)?Controller\b").find(&text.skeleton) else {
            continue;
        };
        let Some(keyword) = re!(r"\bclass\s+\w+").find_at(&text.skeleton, class.end()) else {
            continue;
        };
        let Some(body) = text.block(keyword.end(), b'{', b'}') else {
            continue;
        };
        // Die Annotationen der Klasse stehen in beliebiger Reihenfolge vor `class`.
        let head = text.skeleton[..class.start()]
            .rfind(';')
            .map_or(0, |i| i + 1)..keyword.start();
        let class_routes =
            annotation(text, head, "RequestMapping").map_or(Vec::new(), |a| paths(text, a));
        let class_route = class_routes.into_iter().next().unwrap_or_default();

        for member in text.members(body) {
            let length = annotations_len(&text.skeleton[member.clone()]);
            let head = member.start..member.start + length;
            let mapping = re!(r"@(Get|Post|Put|Patch|Delete|Request)Mapping\b");
            let Some(mapping) = mapping.captures(&text.skeleton[head.clone()]) else {
                continue;
            };
            let name = format!("{}Mapping", &mapping[1]);
            let arguments = annotation(text, head.clone(), &name).unwrap_or(0..0);
            let methods = match &mapping[1] {
                "Request" => {
                    let listed: Vec<String> = re!(r"\b(GET|POST|PUT|PATCH|DELETE)\b")
                        .find_iter(&text.skeleton[arguments.clone()])
                        .map(|m| m.as_str().into())
                        .collect();
                    if listed.is_empty() {
                        vec!["ANY".into()]
                    } else {
                        listed
                    }
                }
                method => vec![method.to_string()],
            };
            let mut routes = paths(text, arguments);
            if routes.is_empty() {
                routes.push(String::new());
            }
            let rest = &text.code[head.end..member.end];
            let signature = re!(r"^\s*(?:(?:public|protected|final|synchronized)\s+)*(?:<[^>]*>\s*)?([\w.]+(?:<[^({]*>)?(?:\[\])?)\s*\b\w+\s*\(").captures(rest);
            let output = signature
                .as_ref()
                .map(|s| unwrap_type(s.get(1).unwrap().as_str(), WRAPPERS))
                .filter(|ty| !matches!(*ty, "?" | "ResponseEntity"))
                .map(|ty| {
                    if matches!(ty, "Void" | "void") {
                        "ohne Inhalt".into()
                    } else {
                        ty.to_string()
                    }
                });
            let input = signature.as_ref().and_then(|s| {
                let parameters = text.block(head.end + s.get(0).unwrap().end() - 1, b'(', b')')?;
                body_type(&text.code[parameters])
            });
            for method in &methods {
                for own in &routes {
                    let mut operation = operation(method, route(&class_route, own));
                    operation.input = input.clone();
                    operation.output = output.clone();
                    out.push((file.path.into(), operation));
                }
            }
        }
    }
    out
}

fn body_type(parameters: &str) -> Option<String> {
    let rest = &parameters[parameters.find("@RequestBody")? + "@RequestBody".len()..];
    let rest = re!(r"@\w+(?:\([^)]*\))?\s*").replace_all(rest, "");
    let rest = re!(r"^\([^)]*\)|\bfinal\s").replace_all(rest.trim_start(), "");
    capture(re!(r"^\s*([\w.]+(?:<.*?>+)?(?:\[\])?)\s+\w+"), &rest)
}

/// Pfade einer Mapping-Annotation. Andere Angaben wie `produces` zählen nicht.
fn paths(text: &Masked, arguments: Range<usize>) -> Vec<String> {
    let skeleton = &text.skeleton[arguments.clone()];
    let named = re!(r"\b(?:value|path)\s*=\s*")
        .find(skeleton)
        .map(|m| m.end());
    let start = match named {
        Some(end) => end,
        None if re!(r"^\s*\w+\s*=").is_match(skeleton) => return Vec::new(),
        None => 0,
    };
    let rest = &skeleton[start..];
    let end = if rest.trim_start().starts_with('{') {
        rest.find('}').unwrap_or(rest.len())
    } else {
        rest.find(',').unwrap_or(rest.len())
    };
    let range = arguments.start + start..arguments.start + start + end;
    text.strings(range).into_iter().map(Into::into).collect()
}

/// Bereich der Argumente einer Annotation, leer bei einer Annotation ohne Klammer.
fn annotation(text: &Masked, range: Range<usize>, name: &str) -> Option<Range<usize>> {
    let needle = format!("@{name}");
    let skeleton = &text.skeleton[range.clone()];
    let (found, _) = skeleton.match_indices(&needle).find(|(i, _)| {
        !skeleton[i + needle.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')
    })?;
    let end = range.start + found + needle.len();
    if text.skeleton[end..].trim_start().starts_with('(') {
        text.block(end, b'(', b')')
    } else {
        Some(end..end)
    }
}

/// Länge der führenden Annotationen samt ihrer Klammern.
fn annotations_len(skeleton: &str) -> usize {
    let mut end = 0;
    while let Some(found) = re!(r"^\s*@[\w.]+").find(&skeleton[end..]) {
        end += found.end();
        let rest = &skeleton[end..];
        let gap = rest.len() - rest.trim_start().len();
        if rest[gap..].starts_with('(') {
            let mut depth = 0usize;
            let close = rest.bytes().position(|byte| {
                match byte {
                    b'(' => depth += 1,
                    b')' => depth -= 1,
                    _ => {}
                }
                depth == 0 && byte == b')'
            });
            end += close.map_or(rest.len(), |i| i + 1);
        }
    }
    end
}

pub fn entities(files: &[File]) -> Vec<FoundEntity> {
    struct Class {
        file: usize,
        start: usize,
        base: Option<String>,
        is_entity: bool,
    }
    let mut classes = BTreeMap::new();
    for (index, file) in files.iter().enumerate() {
        let skeleton = &file.text.skeleton;
        for class in
            re!(r"\bclass\s+(\w+)(?:<[^>{]*>)?(?:\s+extends\s+(\w+))?").captures_iter(skeleton)
        {
            let start = class.get(0).unwrap().start();
            let head = skeleton[..start]
                .rfind([';', '{', '}'])
                .map_or(0, |i| i + 1);
            // Klammern in Annotationen wie `indexes = {…}` verkürzen den Kopf, deshalb zählt
            // bei der ersten Klasse einer Datei alles nach den Importen.
            let head = if skeleton[..start].contains(" class ") {
                head
            } else {
                skeleton[..start].rfind(';').map_or(0, |i| i + 1)
            };
            classes.insert(
                class[1].to_string(),
                Class {
                    file: index,
                    start,
                    base: class.get(2).map(|m| m.as_str().into()),
                    is_entity: re!(r"@(?:Entity|Document)\b").is_match(&skeleton[head..start]),
                },
            );
        }
    }
    let is_entity = |name: &str| classes.get(name).is_some_and(|class| class.is_entity);

    let mut entities = Vec::new();
    for (name, class) in classes.iter().filter(|(_, class)| class.is_entity) {
        let file = &files[class.file];
        let mut entity = FoundEntity {
            name: name.clone(),
            file: file.path.into(),
            description: file.text.doc_before(class.start),
            fields: Vec::new(),
            references: Vec::new(),
        };
        let mut chain = vec![class];
        while let Some(base) = chain[chain.len() - 1]
            .base
            .as_ref()
            .and_then(|base| classes.get(base))
        {
            if chain.len() > 10 {
                break;
            }
            chain.push(base);
        }
        for class in chain.into_iter().rev() {
            fields(
                &files[class.file].text,
                class.start,
                &is_entity,
                &mut entity,
            );
        }
        entities.push(entity);
    }
    link_by_id_fields(&mut entities);
    entities
}

fn fields(text: &Masked, start: usize, is_entity: &dyn Fn(&str) -> bool, entity: &mut FoundEntity) {
    let Some(body) = text.block(start, b'{', b'}') else {
        return;
    };
    for member in text.members(body) {
        let length = annotations_len(&text.skeleton[member.clone()]);
        let head = member.start..member.start + length;
        let annotations = &text.code[head.clone()];
        let declaration = re!(
            r"^\s*(?:(?:private|protected|public|final)\s+)*([\w.]+(?:<[^;(){}=]*>)?(?:\[\])?)\s+(\w+)\s*(?:=|$)"
        );
        let Some(declaration) = declaration.captures(&text.skeleton[head.end..member.end]) else {
            continue;
        };
        let (ty, name) = (&declaration[1], &declaration[2]);
        let is_constant = matches!(ty, "static" | "transient" | "return" | "package");
        if is_constant || re!(r"@Transient\b").is_match(annotations) {
            continue;
        }
        let cardinality = [
            ("ManyToOne", Cardinality::ManyToOne),
            ("OneToOne", Cardinality::OneToOne),
            ("OneToMany", Cardinality::OneToMany),
            ("ManyToMany", Cardinality::ManyToMany),
        ]
        .into_iter()
        .find(|(name, _)| annotation(text, head.clone(), name).is_some());
        let target = list_item(ty).unwrap_or(ty);
        if let Some((_, cardinality)) = cardinality.filter(|_| is_entity(target)) {
            // `mappedBy` ist die Gegenseite einer Beziehung, die schon erfasst ist.
            if !annotations.contains("mappedBy") {
                entity.references.push(Reference {
                    target: target.into(),
                    label: name.into(),
                    cardinality,
                });
            }
            continue;
        }
        let mut rules = Vec::new();
        if re!(r"@(?:Embedded)?Id\b").is_match(annotations) {
            rules.push("Primärschlüssel".into());
        }
        if re!(r"nullable\s*=\s*false|@Not(?:Null|Blank|Empty)\b").is_match(annotations) {
            rules.push("Pflichtfeld".into());
        }
        if re!(r"unique\s*=\s*true").is_match(annotations) {
            rules.push("eindeutig".into());
        }
        if let Some(max) = capture(re!(r"\blength\s*=\s*(\d+)"), annotations) {
            rules.push(format!("höchstens {max} Zeichen"));
        }
        entity.fields.push(field(name, ty, rules));
    }
}
