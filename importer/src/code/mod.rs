//! Findet Schnittstellen und Datenmodelle im Quellcode.
//!
//! Die Erkennung arbeitet mit Mustern statt mit vollständigen Parsern. Sie soll
//! lieber etwas auslassen als etwas erfinden; Lücken meldet [`scan`] als Hinweis.

mod csharp;
mod java;
mod javascript;
mod pages;
mod php;
mod prisma;
mod python;
mod rust;
mod sql;

use crate::design::{Cardinality, Field};
use crate::manifest::{Eco, FoundEntity, FoundOperation, Inventory, Kind, Reference, Usage};
use crate::source::Repo;
use crate::text::{Masked, Syntax, is_too_nested, re};
use std::collections::BTreeMap;

/// Eine Quelldatei eines Bausteins.
struct File<'a> {
    path: &'a str,
    text: Masked<'a>,
}

/// Ein Fund mit der Datei, aus der er stammt.
type Found = (String, FoundOperation);

pub fn scan(repo: &Repo, inventory: &mut Inventory, warnings: &mut Vec<String>) {
    let mut files: BTreeMap<usize, Vec<File>> = BTreeMap::new();
    for (path, text) in &repo.files {
        let Some((eco, syntax)) = language(path) else {
            continue;
        };
        if let Some(owner) = inventory.owner(path, eco) {
            let text = Masked::new(text, syntax);
            if is_too_nested(&text.skeleton) {
                warnings.push(format!(
                    "`{path}` ist zu tief verschachtelt und wurde übersprungen."
                ));
                continue;
            }
            files.entry(owner).or_default().push(File { path, text });
        }
    }

    for (owner, files) in &files {
        for file in files {
            add_externals(inventory, file, *owner);
        }
    }
    add_pages(repo, inventory, &files);

    for (owner, files) in files {
        let component = &mut inventory.components[owner];
        let is_service = component.kind == Kind::Service;
        let (operations, entities) = match component.eco {
            Eco::DotNet => (csharp::operations(&files), csharp::entities(&files)),
            Eco::Jvm => (java::operations(&files), java::entities(&files)),
            Eco::Php => (php::operations(&files), php::entities(&files)),
            Eco::Python if is_service => (python::operations(&files), Vec::new()),
            Eco::Js if is_service => (javascript::operations(&files), Vec::new()),
            Eco::Rust => (rust::operations(&files, warnings), Vec::new()),
            _ => continue,
        };
        for (path, operation) in operations {
            let sources = component.sources.entry(operation.path.clone());
            sources.or_default().insert(path.clone());
            if !component.operations.contains(&operation) {
                component.operations.push(operation);
            }
            component.files.insert(path);
        }
        component.entities = entities;
    }

    // Schemadateien gehören zu keiner Sprache und ergänzen Dienste ohne eigenes Datenmodell.
    for (parse, extension) in [
        (
            prisma::entities as fn(&[(&str, &str)]) -> Vec<FoundEntity>,
            ".prisma",
        ),
        (sql::entities, ".sql"),
    ] {
        let mut groups: BTreeMap<usize, Vec<(&str, &str)>> = BTreeMap::new();
        for (path, text) in repo
            .files
            .iter()
            .filter(|(path, _)| path.ends_with(extension))
        {
            if let Some(owner) = schema_owner(inventory, path) {
                groups.entry(owner).or_default().push((path, text));
            }
        }
        for (owner, files) in groups {
            let component = &mut inventory.components[owner];
            if component.entities.is_empty() {
                component.entities = parse(&files);
            }
        }
    }
    if let Some((path, engine)) = prisma::engine(repo)
        && let Some(owner) = schema_owner(inventory, path)
    {
        let usage = inventory.stores.entry(engine.into()).or_default();
        usage.files.insert(path.into());
        usage.components.insert(owner);
    }

    for component in inventory
        .components
        .iter()
        .filter(|c| c.kind == Kind::Service)
    {
        if component.framework.is_some() && component.operations.is_empty() {
            warnings.push(format!(
                "Bei „{}“ wurden keine Schnittstellen erkannt.",
                component.name
            ));
        }
        if let Some(orm) = component.orm
            && component.entities.is_empty()
        {
            warnings.push(format!(
                "„{}“ nutzt {orm}, das Datenmodell wurde aber nicht erkannt.",
                component.name
            ));
        }
    }
}

/// Bekannte Adressen, mit demselben Namen wie bei den Paketen in `manifest.rs`.
const HOSTS: &[(&str, &str)] = &[
    ("anthropic.com", "Claude API"),
    ("auth0.com", "Auth0"),
    ("generativelanguage.googleapis.com", "Google Gemini"),
    ("github.com", "GitHub"),
    ("openai.com", "OpenAI API"),
    ("resend.com", "Resend"),
    ("sendgrid.com", "SendGrid"),
    ("stripe.com", "Stripe"),
    ("supabase.co", "Supabase"),
    ("twilio.com", "Twilio"),
];

/// Fremde Systeme, die der Code ohne eigenes Paket über ihre Adresse anspricht.
fn add_externals(inventory: &mut Inventory, file: &File, owner: usize) {
    let pattern =
        re!(r#"["'`]https://(api[\w-]*(?:\.[\w-]+){2,}|[\w-]+\.googleapis\.com)(?:[/:?"'`$]|\{)"#);
    for found in pattern.captures_iter(&file.text.code) {
        let host = found[1].to_ascii_lowercase();
        let known = HOSTS
            .iter()
            .find(|(domain, _)| host == *domain || host.ends_with(&format!(".{domain}")))
            .map(|(_, name)| *name);
        // Hinter einer unbekannten Adresse in einer Oberfläche steckt meist der eigene Dienst.
        let is_ui = inventory.components[owner].kind == Kind::Ui;
        if known.is_none() && (is_ui || re!(r"^fonts\.|\bexample\b|\.local$").is_match(&host)) {
            continue;
        }
        let (_, usage) = inventory
            .externals
            .entry(known.unwrap_or(&host).into())
            .or_insert_with(|| (format!("Angesprochen unter `{host}`."), Usage::default()));
        usage.files.insert(file.path.into());
        usage.components.insert(owner);
    }
}

fn add_pages(repo: &Repo, inventory: &mut Inventory, files: &BTreeMap<usize, Vec<File>>) {
    for (index, component) in inventory.components.iter_mut().enumerate() {
        if component.kind != Kind::Ui || component.eco != Eco::Js {
            continue;
        }
        let framework = component.framework.as_deref().unwrap_or_default();
        let mut found: Vec<_> = repo
            .files
            .keys()
            .filter(|path| crate::manifest::is_inside(path, &component.dir))
            .filter_map(|path| {
                let inner = path[component.dir.len()..].trim_start_matches('/');
                Some((pages::from_path(inner, framework)?, path.clone()))
            })
            .collect();
        if let Some(files) = files.get(&index) {
            found.extend(pages::from_routers(files));
        }
        for (page, path) in found {
            component.pages.entry(page).or_default().insert(path);
        }
    }
}

/// Dienst mit dem längsten passenden Ordner, sonst der einzige Dienst überhaupt.
fn schema_owner(inventory: &Inventory, path: &str) -> Option<usize> {
    let mut services = inventory
        .components
        .iter()
        .enumerate()
        .filter(|(_, c)| c.kind == Kind::Service);
    let inside = services
        .clone()
        .filter(|(_, c)| crate::manifest::is_inside(path, &c.dir))
        .max_by_key(|(_, c)| c.dir.len());
    let only = services.next().filter(|_| services.next().is_none());
    inside.or(only).map(|(i, _)| i)
}

fn language(path: &str) -> Option<(Eco, Syntax)> {
    Some(match path.rsplit_once('.')?.1 {
        "cs" => (Eco::DotNet, Syntax::CLike),
        "java" => (Eco::Jvm, Syntax::CLike),
        "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" | "mts" => (Eco::Js, Syntax::CLike),
        "py" => (Eco::Python, Syntax::Python),
        "php" => (Eco::Php, Syntax::Php),
        "rs" => (Eco::Rust, Syntax::Rust),
        _ => return None,
    })
}

/// Setzt Pfadteile zusammen und schreibt Parameter einheitlich als `{name}`.
fn route(prefix: &str, path: &str) -> String {
    let joined = format!("{prefix}/{path}");
    let segments = joined
        .split('/')
        .filter(|segment| !segment.is_empty())
        .map(|segment| {
            let segment = re!(r"<(?:\w+:)?(\w+)>").replace_all(segment, "{$1}");
            let segment = re!(r"\{\*{0,2}(\w+)[^}]*\}").replace_all(&segment, "{$1}");
            re!(r"^:(\w+)\??$").replace(&segment, "{$1}").into_owned()
        });
    format!("/{}", segments.collect::<Vec<_>>().join("/"))
}

fn operation(method: &str, path: String) -> FoundOperation {
    FoundOperation {
        method: method.to_ascii_uppercase(),
        path,
        input: None,
        output: None,
    }
}

fn field(name: &str, ty: &str, rules: Vec<String>) -> Field {
    Field {
        name: name.into(),
        ty: ty.split_whitespace().collect::<Vec<_>>().join(" "),
        rule: (!rules.is_empty()).then(|| rules.join(", ")),
    }
}

/// Entfernt äußere Hüllen wie `Task<…>` oder `ResponseEntity<…>`.
fn unwrap_type<'a>(mut ty: &'a str, wrappers: &[&str]) -> &'a str {
    loop {
        ty = ty.trim();
        let inner = wrappers.iter().find_map(|wrapper| {
            ty.strip_prefix(wrapper)?
                .trim_start()
                .strip_prefix('<')?
                .strip_suffix('>')
        });
        match inner {
            Some(inner) => ty = inner,
            None => return ty,
        }
    }
}

/// Elementtyp einer Liste, sonst nichts.
fn list_item(ty: &str) -> Option<&str> {
    let ty = ty.trim().trim_end_matches('?');
    ty.strip_suffix("[]").or_else(|| {
        let (outer, inner) = ty.split_once('<')?;
        let outer = outer.rsplit('.').next()?;
        [
            "List",
            "IList",
            "ICollection",
            "Collection",
            "IEnumerable",
            "HashSet",
            "Set",
            "ISet",
        ]
        .contains(&outer)
        .then(|| inner.trim_end_matches('>').trim())
    })
}

/// Ergänzt Verweise, die nur an Namen wie `UserId` zu erkennen sind.
///
/// Der längste passende Name gewinnt, damit `CrownInspectionId` nicht auf `Inspection` zeigt.
fn link_by_id_fields(entities: &mut [FoundEntity]) {
    let names: Vec<String> = entities.iter().map(|entity| entity.name.clone()).collect();
    for entity in entities {
        for field in &mut entity.fields {
            let name = field.name.clone();
            let Some(stem) = name.strip_suffix("Id").filter(|stem| !stem.is_empty()) else {
                continue;
            };
            let known = entity
                .references
                .iter()
                .find(|r| r.label.eq_ignore_ascii_case(stem));
            let target = known.map(|r| r.target.clone()).or_else(|| {
                let is_word_end = |name: &&String| {
                    stem.len() >= name.len()
                        && stem.is_char_boundary(stem.len() - name.len())
                        && stem[stem.len() - name.len()..].eq_ignore_ascii_case(name)
                        && (stem.len() == name.len()
                            || stem[stem.len() - name.len()..].starts_with(char::is_uppercase))
                };
                names
                    .iter()
                    .filter(is_word_end)
                    .max_by_key(|name| name.len())
                    .cloned()
            });
            let Some(target) = target else { continue };
            add_rule(field, format!("verweist auf {target}"));
            if known.is_none() {
                entity.references.push(Reference {
                    target,
                    label: stem.into(),
                    cardinality: Cardinality::ManyToOne,
                });
            }
        }
    }
}

fn add_rule(field: &mut Field, rule: String) {
    field.rule = Some(match field.rule.take() {
        Some(old) => format!("{old}, {rule}"),
        None => rule,
    });
}
