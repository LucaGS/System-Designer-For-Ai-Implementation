//! Baut aus den Funden einen Entwurf mit IDs, Beziehungen, Fragen und Ansichten.

use crate::design::*;
use crate::manifest::{Component, Inventory, Kind, Usage};
use crate::source::Repo;
use crate::text::{first_paragraph, re};
use std::collections::{BTreeMap, BTreeSet};

const UNKNOWN_STORE: &str = "Datenbank";

struct Builder {
    elements: Vec<Element>,
    relations: Vec<Relation>,
    questions: Vec<Question>,
}

impl Builder {
    fn element(
        &mut self,
        kind: ElementKind,
        name: &str,
        description: String,
        files: impl IntoIterator<Item = String>,
    ) -> usize {
        self.elements.push(Element {
            id: format!("EL-{}", self.elements.len() + 1),
            kind,
            name: name.into(),
            description,
            satisfies: Vec::new(),
            operations: Vec::new(),
            fields: Vec::new(),
            origin: Origin {
                files: files.into_iter().collect(),
            },
        });
        self.elements.len() - 1
    }

    fn relate(
        &mut self,
        from: usize,
        to: usize,
        kind: RelationKind,
        label: &str,
        cardinality: Option<Cardinality>,
    ) {
        self.relations.push(Relation {
            id: format!("REL-{}", self.relations.len() + 1),
            from: self.elements[from].id.clone(),
            to: self.elements[to].id.clone(),
            kind,
            label: label.into(),
            cardinality,
        });
    }

    fn ask(&mut self, question: impl Into<String>, blocking: bool) {
        self.questions.push(Question {
            id: format!("Q-{}", self.questions.len() + 1),
            question: question.into(),
            blocking,
        });
    }
}

pub fn design(repo: &Repo, inventory: &Inventory, warnings: &mut Vec<String>) -> Design {
    let mut builder = Builder {
        elements: Vec::new(),
        relations: Vec::new(),
        questions: Vec::new(),
    };
    let goal = ["README.md", "readme.md", "Readme.md"]
        .iter()
        .find_map(|name| repo.get(name))
        .and_then(first_paragraph);

    builder.ask("Was soll als Nächstes gebaut oder geändert werden?", true);
    if goal.is_none() {
        builder.ask("Welches Ziel hat die Software?", false);
    }
    builder.ask("Für wen ist die Software gedacht?", false);
    if inventory.components.is_empty() {
        warnings.push(
            "Es wurde keine Anwendung erkannt. Der Entwurf enthält deshalb noch keine Bausteine."
                .into(),
        );
    }

    let components: Vec<usize> = inventory
        .components
        .iter()
        .map(|component| add_component(&mut builder, component))
        .collect();
    connect_components(&mut builder, repo, inventory, &components);

    let stores = add_stores(&mut builder, inventory, &components);
    for (name, (description, usage)) in &inventory.externals {
        let element = builder.element(
            ElementKind::External,
            name,
            description.clone(),
            usage.files.clone(),
        );
        for component in &usage.components {
            builder.relate(
                components[*component],
                element,
                RelationKind::Uses,
                "nutzt",
                None,
            );
        }
    }
    add_entities(&mut builder, inventory, &stores);

    let views = views(&builder);
    let counters = [
        ("EL", builder.elements.len()),
        ("REL", builder.relations.len()),
        ("Q", builder.questions.len()),
        ("VIEW", views.len()),
    ];
    Design {
        schema_version: 1,
        counters: counters.into_iter().filter(|(_, last)| *last > 0).collect(),
        project: Project {
            name: repo.name.clone(),
            // Leere Texte meldet die Prüfung vor dem Export, ein Platzhalter bliebe unbemerkt.
            goal: goal.unwrap_or_default(),
            audience: String::new(),
            non_goals: Vec::new(),
            stack: stack(inventory),
            language: "de".into(),
            repository: repo.repository.clone(),
        },
        requirements: Vec::new(),
        elements: builder.elements,
        relations: builder.relations,
        decisions: Vec::new(),
        questions: builder.questions,
        tasks: Vec::new(),
        views,
    }
}

fn add_component(builder: &mut Builder, component: &Component) -> usize {
    let kind = match component.kind {
        Kind::Ui => ElementKind::Ui,
        Kind::Service => ElementKind::Service,
    };
    let place = if component.dir.is_empty() {
        "an der Wurzel des Repositories".into()
    } else {
        format!("im Ordner `{}`", component.dir)
    };
    let role = if component.kind == Kind::Ui {
        "Oberfläche"
    } else {
        "Dienst"
    };
    let technical = match &component.framework {
        Some(framework) => format!("{role} mit {framework} {place}."),
        None => format!("{role} {place}."),
    };
    let description = match &component.description {
        Some(text) => format!("{} {technical}", with_full_stop(text)),
        None => technical,
    };
    let element = builder.element(kind, &component.name, description, component.files.clone());
    if component.kind == Kind::Service {
        builder.elements[element].operations = component
            .operations
            .iter()
            .map(|operation| Operation {
                name: format!("{} {}", operation.method, operation.path),
                output: operation.output.clone().unwrap_or_default(),
                input: operation.input.clone(),
            })
            .collect();
    }
    element
}

fn with_full_stop(text: &str) -> String {
    if text.ends_with(['.', '!', '?', '…']) {
        text.into()
    } else {
        format!("{text}.")
    }
}

/// Verbindet Bausteine, wenn der Code des einen Pfade des anderen enthält.
fn connect_components(
    builder: &mut Builder,
    repo: &Repo,
    inventory: &Inventory,
    elements: &[usize],
) {
    let services: Vec<usize> = (0..inventory.components.len())
        .filter(|i| inventory.components[*i].kind == Kind::Service)
        .collect();
    let mut called = vec![BTreeSet::new(); inventory.components.len()];
    let mut literals: BTreeMap<usize, BTreeSet<Vec<String>>> = BTreeMap::new();
    for (path, text) in &repo.files {
        let Some(caller) = caller(inventory, path) else {
            continue;
        };
        // `const BASE = "/api/admin"` einsetzen, damit `${BASE}/users` vollständig ist.
        let constants: BTreeMap<&str, &str> =
            re!(r#"\bconst\s+(\w+)\s*=\s*["'`](/[^"'`$\s]*)["'`]"#)
                .captures_iter(text)
                .map(|found| {
                    (
                        found.get(1).unwrap().as_str(),
                        found.get(2).unwrap().as_str(),
                    )
                })
                .collect();
        let text = re!(r"\$\{(\w+)\}").replace_all(text, |found: &regex::Captures| {
            constants
                .get(&found[1])
                .copied()
                .unwrap_or(&found[0])
                .to_string()
        });
        let found = re!(r#"["'`]([^"'`\s]*/[^"'`\s]*)["'`]"#).captures_iter(&text);
        literals
            .entry(caller)
            .or_default()
            .extend(found.filter_map(|m| segments(&m[1])));
    }
    for (caller, literals) in &literals {
        for service in services.iter().filter(|service| *service != caller) {
            let operations = &inventory.components[*service].operations;
            // Pfade, die der Aufrufer selbst anbietet, sagen nichts über den anderen Dienst.
            let own = &inventory.components[*caller].operations;
            let hits = operations
                .iter()
                .filter(|operation| !own.iter().any(|own| own.path == operation.path))
                .filter(|operation| {
                    let target = segments(&operation.path).unwrap_or_default();
                    let is_ui = inventory.components[*caller].kind == Kind::Ui;
                    literals
                        .iter()
                        .any(|literal| matches(literal, &target, is_ui))
                })
                .count();
            if hits > 0 {
                called[*caller].insert(*service);
                let label = match hits {
                    1 => "HTTP, 1 Schnittstelle".to_string(),
                    _ => format!("HTTP, {hits} Schnittstellen"),
                };
                builder.relate(
                    elements[*caller],
                    elements[*service],
                    RelationKind::Calls,
                    &label,
                    None,
                );
            }
        }
    }
    for (index, component) in inventory.components.iter().enumerate() {
        if component.kind == Kind::Ui && called[index].is_empty() && !services.is_empty() {
            builder.ask(
                format!(
                    "Welchen Dienst ruft „{}“ auf? Im Code war das nicht zu erkennen.",
                    component.name
                ),
                false,
            );
        }
    }
}

/// Baustein, dessen Code eine Datei enthält. In gemischten Paketen ist das die
/// Oberfläche, weil der Server seine Routen selbst anbietet.
fn caller(inventory: &Inventory, path: &str) -> Option<usize> {
    use crate::manifest::Eco::*;
    let eco = match path.rsplit_once('.')?.1 {
        "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" | "mts" | "vue" | "svelte" => Js,
        "cs" => DotNet,
        "java" => Jvm,
        "py" => Python,
        "php" => Php,
        "rs" => Rust,
        "go" => Go,
        _ => return None,
    };
    let owner = inventory.owner(path, eco)?;
    let ui = inventory.components.iter().position(|other| {
        other.kind == Kind::Ui && other.eco == eco && other.dir == inventory.components[owner].dir
    });
    Some(ui.unwrap_or(owner))
}

/// Zerlegt einen Pfad aus dem Code. Platzhalter wie `${id}` und `{id}` werden zu `*`.
fn segments(path: &str) -> Option<Vec<String>> {
    let path = re!(r"^\w+://[^/]+").replace(path, "");
    let path = re!(r"\$\{[^}]*\}?|\{[^}]*\}|\$\w+").replace_all(&path, "*");
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let open_end = path.len() > 1 && path.ends_with('/');
    let mut out: Vec<String> = path
        .split('/')
        .filter(|segment| !segment.is_empty())
        .map(|segment| {
            if segment.contains('*') {
                "*".into()
            } else {
                segment.to_ascii_lowercase()
            }
        })
        .collect();
    // Am Anfang steht oft die Adresse des Dienstes: `${API}/trees`.
    while out.first().is_some_and(|segment| segment == "*") {
        out.remove(0);
    }
    // `"/api/trees/" + id`
    if open_end {
        out.push("*".into());
    }
    (!out.is_empty() && !matches!(out[0].as_str(), "." | "..")).then_some(out)
}

/// Prüft, ob ein Pfad aus dem Code auf eine Schnittstelle passt.
///
/// Fehlt vorn etwas, weil es in einer Konstante steht, reichen zwei gleiche feste Teile
/// am Ende. Ein einzelner Teil wie `/login` kann in einer Oberfläche auch eine eigene Seite sein.
fn matches(literal: &[String], target: &[String], is_ui: bool) -> bool {
    if literal.len() > target.len() {
        return false;
    }
    let tail = &target[target.len() - literal.len()..];
    let equal = literal
        .iter()
        .zip(tail)
        .all(|(a, b)| a == b || (b == "*" && a == "*"));
    let fixed = literal.iter().filter(|segment| *segment != "*").count();
    let enough = if literal.len() == target.len() && !is_ui {
        1
    } else {
        2
    };
    equal && fixed >= enough
}

fn add_stores(
    builder: &mut Builder,
    inventory: &Inventory,
    components: &[usize],
) -> BTreeMap<usize, usize> {
    let mut stores: BTreeMap<String, Usage> = BTreeMap::new();
    for (name, usage) in &inventory.stores {
        let merged = stores.entry(name.clone()).or_default();
        merged.files.extend(usage.files.iter().cloned());
        merged.components.extend(&usage.components);
    }
    for (index, component) in inventory.components.iter().enumerate() {
        let has_store = inventory
            .stores
            .iter()
            .any(|(name, usage)| holds_entities(name) && usage.components.contains(&index));
        if !has_store && (component.orm.is_some() || !component.entities.is_empty()) {
            let usage = stores.entry(UNKNOWN_STORE.into()).or_default();
            usage.files.extend(component.files.iter().take(1).cloned());
            usage.components.insert(index);
        }
    }

    // Datenbank, in der die fachlichen Objekte eines Dienstes liegen
    let mut primary = BTreeMap::new();
    for (name, usage) in &stores {
        let description = if name == UNKNOWN_STORE {
            "Speichert die Daten. Welche Datenbank es ist, geht aus dem Code nicht hervor.".into()
        } else {
            format!("Speichert Daten in {name}.")
        };
        let element = builder.element(
            ElementKind::Datastore,
            name,
            description,
            usage.files.clone(),
        );
        for component in &usage.components {
            builder.relate(
                components[*component],
                element,
                RelationKind::Reads,
                "liest",
                None,
            );
            builder.relate(
                components[*component],
                element,
                RelationKind::Writes,
                "schreibt",
                None,
            );
            if holds_entities(name) {
                primary.entry(*component).or_insert(element);
            }
        }
        if name == UNKNOWN_STORE {
            builder.ask("Welche Datenbank wird verwendet?", false);
        } else if usage.components.len() > 1 {
            let users: Vec<_> = usage
                .components
                .iter()
                .map(|i| format!("„{}“", inventory.components[*i].name))
                .collect();
            builder.ask(
                format!(
                    "Teilen sich {} dieselbe {name}-Datenbank?",
                    users.join(" und ")
                ),
                false,
            );
        }
    }
    primary
}

fn holds_entities(store: &str) -> bool {
    !matches!(
        store,
        "Redis" | "S3-Speicher" | "Elasticsearch" | "OpenSearch"
    )
}

fn add_entities(builder: &mut Builder, inventory: &Inventory, stores: &BTreeMap<usize, usize>) {
    for (index, component) in inventory.components.iter().enumerate() {
        let mut ids: BTreeMap<&str, usize> = BTreeMap::new();
        for entity in &component.entities {
            let description = entity
                .description
                .clone()
                .unwrap_or_else(|| format!("Aus `{}` übernommen.", entity.file));
            let element = builder.element(
                ElementKind::Entity,
                &entity.name,
                description,
                [entity.file.clone()],
            );
            builder.elements[element].fields = entity.fields.clone();
            ids.insert(&entity.name, element);
            if let Some(store) = stores.get(&index) {
                builder.relate(*store, element, RelationKind::Stores, "speichert", None);
            }
        }
        for entity in &component.entities {
            for reference in &entity.references {
                let Some(target) = ids.get(reference.target.as_str()) else {
                    continue;
                };
                let back = component
                    .entities
                    .iter()
                    .find(|other| other.name == reference.target)
                    .into_iter()
                    .flat_map(|other| &other.references)
                    .filter(|other| other.target == entity.name)
                    .map(|other| other.cardinality)
                    .collect::<Vec<_>>();
                let mut cardinality = reference.cardinality;
                if cardinality == Cardinality::OneToMany {
                    // Die Gegenseite mit dem Fremdschlüssel beschreibt dieselbe Beziehung.
                    if back.contains(&Cardinality::ManyToOne)
                        || back.contains(&Cardinality::OneToOne)
                    {
                        continue;
                    }
                    // Listen auf beiden Seiten bedeuten n:m, die Beziehung zählt nur einmal.
                    if back.contains(&Cardinality::OneToMany) && entity.name != reference.target {
                        if entity.name > reference.target {
                            continue;
                        }
                        cardinality = Cardinality::ManyToMany;
                    }
                }
                builder.relate(
                    ids[entity.name.as_str()],
                    *target,
                    RelationKind::References,
                    &reference.label,
                    Some(cardinality),
                );
            }
        }
    }
}

fn stack(inventory: &Inventory) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let frameworks = inventory
        .components
        .iter()
        .filter_map(|c| c.framework.clone());
    let orms = inventory
        .components
        .iter()
        .filter_map(|c| c.orm.map(Into::into));
    for name in frameworks
        .chain(orms)
        .chain(inventory.stores.keys().cloned())
    {
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// Geschätzte Höhe einer Karte im Editor. Sie zeigt höchstens acht Felder und darunter
/// die Zahl der übrigen, siehe `web/src/ElementCard.svelte`.
fn card_height(element: &Element) -> i32 {
    const SHOWN: usize = 8;
    let lines = |text: &str| text.chars().count().div_ceil(16).max(1) as i32;
    let rows = element
        .fields
        .iter()
        .take(SHOWN)
        .map(|field| 8 + 18 * lines(&field.name).max(lines(&field.ty)));
    let more = if element.fields.len() > SHOWN { 26 } else { 0 };
    64 + rows.sum::<i32>() + more
}

/// Eine Ansicht für den Aufbau, eine zweite für das Datenmodell.
fn views(builder: &Builder) -> Vec<View> {
    let ids = |kinds: &[ElementKind]| {
        let elements = builder
            .elements
            .iter()
            .filter(|element| kinds.contains(&element.kind));
        elements
            .map(|element| element.id.clone())
            .collect::<Vec<_>>()
    };
    let node = |element: &String, column: usize, row: usize| Node {
        element: element.clone(),
        x: column as i32 * 320,
        y: row as i32 * 220,
    };
    let mut views = Vec::new();
    let columns = [
        ids(&[ElementKind::Ui]),
        ids(&[ElementKind::Service]),
        ids(&[ElementKind::Datastore, ElementKind::External]),
    ];
    let nodes: Vec<Node> = columns
        .iter()
        .filter(|column| !column.is_empty())
        .enumerate()
        .flat_map(|(x, column)| column.iter().enumerate().map(move |(y, id)| node(id, x, y)))
        .collect();
    views.push(("Überblick", nodes));

    let entities: Vec<&Element> = builder
        .elements
        .iter()
        .filter(|element| element.kind == ElementKind::Entity)
        .collect();
    if !entities.is_empty() {
        // Die Karten zeigen alle Felder. Jede kommt in die Spalte, die gerade am kürzesten ist.
        let mut heights = vec![0; (entities.len() as f64).sqrt().ceil() as usize];
        let nodes = entities
            .into_iter()
            .map(|entity| {
                let column = (0..heights.len())
                    .min_by_key(|i| heights[*i])
                    .unwrap_or_default();
                let node = Node {
                    element: entity.id.clone(),
                    x: column as i32 * 320,
                    y: heights[column],
                };
                heights[column] += card_height(entity) + 80;
                node
            })
            .collect();
        views.push(("Datenmodell", nodes));
    }
    views
        .into_iter()
        .enumerate()
        .map(|(i, (name, nodes))| View {
            id: format!("VIEW-{}", i + 1),
            name: name.into(),
            nodes,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_paths_from_code() {
        let hit = |literal: &str, target: &str, is_ui| {
            matches(
                &segments(literal).unwrap(),
                &segments(target).unwrap(),
                is_ui,
            )
        };
        assert!(hit(
            "${API}/api/Trees/${tree.id}",
            "/api/trees/{treeId}",
            true
        ));
        assert!(hit("/api/trees/", "/api/trees/{id}", true));
        assert!(hit("/api/runs/all?days=14", "/api/runs/all", true));
        assert!(hit(
            "${BASE}/stats/overview",
            "/api/admin/stats/overview",
            true
        ));
        assert!(hit("/analyze", "/analyze", false));
        assert!(!hit("/login", "/login", true));
        assert!(!hit("/api/trees", "/api/trees/{id}", true));
        assert!(!hit("${BASE}/users", "/api/admin/users", true));
        assert_eq!(segments("./lib/api"), None);
    }
}
