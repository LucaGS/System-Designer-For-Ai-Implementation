//! Die Teile des Entwurfsmodells, die der Import füllt.

use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Design {
    pub schema_version: u32,
    /// Zuletzt vergebene Nummer je ID-Präfix. Der Editor zählt von hier weiter.
    pub counters: BTreeMap<&'static str, usize>,
    pub project: Project,
    pub requirements: Vec<Never>,
    pub elements: Vec<Element>,
    pub relations: Vec<Relation>,
    pub decisions: Vec<Never>,
    pub questions: Vec<Question>,
    pub tasks: Vec<Never>,
    pub views: Vec<View>,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repository: Option<Repository>,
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
    Entity,
}

#[derive(Debug, Serialize)]
pub struct Element {
    pub id: String,
    pub kind: ElementKind,
    pub name: String,
    pub description: String,
    pub satisfies: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub operations: Vec<Operation>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<Field>,
    pub origin: Origin,
}

#[derive(Debug, Serialize)]
pub struct Origin {
    pub files: Vec<String>,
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
    Stores,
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

#[derive(Debug, Serialize)]
pub struct View {
    pub id: String,
    pub name: String,
    pub nodes: Vec<Node>,
}

#[derive(Debug, Serialize)]
pub struct Node {
    pub element: String,
    pub x: i32,
    pub y: i32,
}
