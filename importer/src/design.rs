//! Die Teile des Entwurfsmodells, die der Import füllt.

use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Design {
    pub schema_version: u32,
    /// Zuletzt vergebene Nummer je ID-Präfix. Der Editor zählt von hier weiter.
    pub counters: BTreeMap<String, usize>,
    pub project: Project,
    pub requirements: Vec<Never>,
    pub elements: Vec<Element>,
    pub relations: Vec<Relation>,
    pub decisions: Vec<Never>,
    pub questions: Vec<Question>,
    pub tasks: Vec<Never>,
    /// Leer: Der Editor ordnet jede Ebene selbst an, bis man etwas verschiebt.
    pub views: Vec<Never>,
}

/// Für Listen, die der Import bewusst leer lässt: Anforderungen, Entscheidungen
/// und Aufgaben stehen nicht im Code.
#[derive(Debug, Serialize)]
pub enum Never {}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub name: String,
    pub goal: String,
    pub audience: String,
    pub non_goals: Vec<String>,
    pub stack: Vec<String>,
    pub language: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub commands: Vec<Command>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repository: Option<Repository>,
}

/// Womit man die Software prüft oder startet.
#[derive(Debug, PartialEq, Serialize)]
pub struct Command {
    pub name: String,
    pub command: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Repository {
    pub url: String,
    pub commit: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ElementKind {
    Ui,
    Service,
    Datastore,
    External,
    Module,
    Entity,
}

#[derive(Debug, Serialize)]
pub struct Element {
    pub id: String,
    pub kind: ElementKind,
    pub name: String,
    /// Baustein, in dem dieser liegt. Daraus ergeben sich die Ebenen im Editor.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    pub description: String,
    pub satisfies: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub operations: Vec<Numbered<Operation>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<Numbered<Field>>,
    pub origin: Origin,
}

#[derive(Debug, Serialize)]
pub struct Origin {
    pub files: Vec<String>,
}

/// Teil eines Bausteins mit eigener ID, etwa `F-5.3` für das dritte Feld von `EL-5`.
#[derive(Debug, Serialize)]
pub struct Numbered<T> {
    pub id: String,
    #[serde(flatten)]
    pub item: T,
}

#[derive(Debug, Clone, Serialize)]
pub struct Operation {
    pub name: String,
    pub output: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Field {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RelationKind {
    Uses,
    Calls,
    Reads,
    Writes,
    References,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Cardinality {
    #[serde(rename = "1:1")]
    OneToOne,
    #[serde(rename = "1:n")]
    OneToMany,
    #[serde(rename = "n:1")]
    ManyToOne,
    #[serde(rename = "n:m")]
    ManyToMany,
}

#[derive(Debug, Serialize)]
pub struct Relation {
    pub id: String,
    pub from: String,
    pub to: String,
    pub kind: RelationKind,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cardinality: Option<Cardinality>,
}

#[derive(Debug, Serialize)]
pub struct Question {
    pub id: String,
    pub question: String,
    pub blocking: bool,
}
