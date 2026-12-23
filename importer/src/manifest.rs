//! Findet Bausteine anhand der Projektdateien (package.json, pom.xml, …).

use crate::design::{Cardinality, Field};
use crate::source::Repo;
use crate::text::{first_paragraph, is_too_nested, re, summary};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Eco {
    Js,
    DotNet,
    Jvm,
    Python,
    Php,
    Rust,
    Go,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Ui,
    Service,
}

#[derive(Debug, Clone, Copy)]
enum Tech {
    Ui(&'static str),
    Server(&'static str),
    /// Datenbank oder Dateispeicher
    Store(&'static str),
    /// Zugriffsschicht, die allein noch nicht verrät, welche Datenbank dahintersteht
    Orm(&'static str),
    External(&'static str, &'static str),
}

const MAIL: &str = "Verschickt E-Mails.";
const AI: &str = "KI-Dienst für Sprachmodelle.";

/// Bekannte Pakete. `*` am Ende steht für einen beliebigen Rest.
/// Bei Oberflächen und Servern gewinnt der erste Treffer je Ökosystem.
const TECHS: &[(Eco, &str, Tech)] = &[
    (Eco::Js, "next", Tech::Ui("Next.js")),
    (Eco::Js, "nuxt", Tech::Ui("Nuxt")),
    (Eco::Js, "@sveltejs/kit", Tech::Ui("SvelteKit")),
    (Eco::Js, "@remix-run/react", Tech::Ui("Remix")),
    (Eco::Js, "astro", Tech::Ui("Astro")),
    (Eco::Js, "expo", Tech::Ui("Expo")),
    (Eco::Js, "react-native", Tech::Ui("React Native")),
    (Eco::Js, "@angular/core", Tech::Ui("Angular")),
    (Eco::Js, "svelte", Tech::Ui("Svelte")),
    (Eco::Js, "vue", Tech::Ui("Vue")),
    (Eco::Js, "solid-js", Tech::Ui("SolidJS")),
    (Eco::Js, "preact", Tech::Ui("Preact")),
    (Eco::Js, "react-dom", Tech::Ui("React")),
    (Eco::Js, "@nestjs/core", Tech::Server("NestJS")),
    (Eco::Js, "express", Tech::Server("Express")),
    (Eco::Js, "fastify", Tech::Server("Fastify")),
    (Eco::Js, "hono", Tech::Server("Hono")),
    (Eco::Js, "koa", Tech::Server("Koa")),
    (
        Eco::DotNet,
        "Microsoft.NET.Sdk.BlazorWebAssembly",
        Tech::Ui("Blazor"),
    ),
    (
        Eco::DotNet,
        "Microsoft.NET.Sdk.Web",
        Tech::Server("ASP.NET Core"),
    ),
    (
        Eco::Jvm,
        "spring-boot-starter-web*",
        Tech::Server("Spring Boot"),
    ),
    (Eco::Jvm, "quarkus-*", Tech::Server("Quarkus")),
    (
        Eco::Jvm,
        "micronaut-http-server*",
        Tech::Server("Micronaut"),
    ),
    (Eco::Python, "streamlit", Tech::Ui("Streamlit")),
    (Eco::Python, "fastapi", Tech::Server("FastAPI")),
    (Eco::Python, "django", Tech::Server("Django")),
    (Eco::Python, "flask", Tech::Server("Flask")),
    (
        Eco::Php,
        "symfony/framework-bundle",
        Tech::Server("Symfony"),
    ),
    (Eco::Php, "laravel/framework", Tech::Server("Laravel")),
    (Eco::Rust, "axum", Tech::Server("Axum")),
    (Eco::Rust, "actix-web", Tech::Server("Actix Web")),
    (Eco::Rust, "rocket", Tech::Server("Rocket")),
    (Eco::Go, "github.com/gin-gonic/gin", Tech::Server("Gin")),
    (Eco::Go, "github.com/labstack/echo*", Tech::Server("Echo")),
    (Eco::Go, "github.com/go-chi/chi*", Tech::Server("chi")),
    (Eco::Go, "github.com/gofiber/fiber*", Tech::Server("Fiber")),
    // Datenbanken
    (Eco::Js, "pg", Tech::Store("PostgreSQL")),
    (Eco::Js, "postgres", Tech::Store("PostgreSQL")),
    (Eco::Js, "mysql2", Tech::Store("MySQL")),
    (Eco::Js, "better-sqlite3", Tech::Store("SQLite")),
    (Eco::Js, "sqlite3", Tech::Store("SQLite")),
    (Eco::Js, "mongoose", Tech::Store("MongoDB")),
    (Eco::Js, "mongodb", Tech::Store("MongoDB")),
    (Eco::Js, "redis", Tech::Store("Redis")),
    (Eco::Js, "ioredis", Tech::Store("Redis")),
    (Eco::Js, "@aws-sdk/client-s3", Tech::Store("S3-Speicher")),
    (Eco::Js, "@prisma/client", Tech::Orm("Prisma")),
    (Eco::Js, "typeorm", Tech::Orm("TypeORM")),
    (Eco::Js, "drizzle-orm", Tech::Orm("Drizzle")),
    (Eco::Js, "sequelize", Tech::Orm("Sequelize")),
    (Eco::DotNet, "Npgsql*", Tech::Store("PostgreSQL")),
    (
        Eco::DotNet,
        "Pomelo.EntityFrameworkCore.MySql",
        Tech::Store("MySQL"),
    ),
    (Eco::DotNet, "MySql.*", Tech::Store("MySQL")),
    (
        Eco::DotNet,
        "Microsoft.EntityFrameworkCore.SqlServer",
        Tech::Store("SQL Server"),
    ),
    (
        Eco::DotNet,
        "Microsoft.Data.SqlClient",
        Tech::Store("SQL Server"),
    ),
    (
        Eco::DotNet,
        "Microsoft.EntityFrameworkCore.Sqlite",
        Tech::Store("SQLite"),
    ),
    (Eco::DotNet, "Microsoft.Data.Sqlite", Tech::Store("SQLite")),
    (Eco::DotNet, "MongoDB.Driver", Tech::Store("MongoDB")),
    (Eco::DotNet, "StackExchange.Redis", Tech::Store("Redis")),
    (
        Eco::DotNet,
        "Microsoft.EntityFrameworkCore",
        Tech::Orm("EF Core"),
    ),
    (Eco::Jvm, "postgresql", Tech::Store("PostgreSQL")),
    (Eco::Jvm, "mysql-connector-*", Tech::Store("MySQL")),
    (Eco::Jvm, "mariadb-java-client", Tech::Store("MariaDB")),
    (Eco::Jvm, "mssql-jdbc", Tech::Store("SQL Server")),
    (Eco::Jvm, "sqlite-jdbc", Tech::Store("SQLite")),
    (Eco::Jvm, "h2", Tech::Store("H2")),
    (
        Eco::Jvm,
        "spring-boot-starter-data-mongodb*",
        Tech::Store("MongoDB"),
    ),
    (
        Eco::Jvm,
        "spring-boot-starter-data-redis*",
        Tech::Store("Redis"),
    ),
    (
        Eco::Jvm,
        "spring-boot-starter-data-jpa",
        Tech::Orm("Spring Data JPA"),
    ),
    (Eco::Python, "psycopg*", Tech::Store("PostgreSQL")),
    (Eco::Python, "asyncpg", Tech::Store("PostgreSQL")),
    (Eco::Python, "pymysql", Tech::Store("MySQL")),
    (Eco::Python, "mysqlclient", Tech::Store("MySQL")),
    (Eco::Python, "aiosqlite", Tech::Store("SQLite")),
    (Eco::Python, "pymongo", Tech::Store("MongoDB")),
    (Eco::Python, "motor", Tech::Store("MongoDB")),
    (Eco::Python, "redis", Tech::Store("Redis")),
    (Eco::Python, "sqlalchemy", Tech::Orm("SQLAlchemy")),
    (Eco::Python, "sqlmodel", Tech::Orm("SQLModel")),
    (Eco::Python, "django", Tech::Orm("Django ORM")),
    (Eco::Php, "doctrine/orm", Tech::Orm("Doctrine")),
    (Eco::Php, "laravel/framework", Tech::Orm("Eloquent")),
    (Eco::Rust, "sqlx+postgres", Tech::Store("PostgreSQL")),
    (Eco::Rust, "sqlx+mysql", Tech::Store("MySQL")),
    (Eco::Rust, "sqlx+sqlite", Tech::Store("SQLite")),
    (Eco::Rust, "tokio-postgres", Tech::Store("PostgreSQL")),
    (Eco::Rust, "rusqlite", Tech::Store("SQLite")),
    (Eco::Rust, "redis", Tech::Store("Redis")),
    (Eco::Rust, "mongodb", Tech::Store("MongoDB")),
    (Eco::Rust, "sqlx", Tech::Orm("SQLx")),
    (Eco::Rust, "diesel", Tech::Orm("Diesel")),
    (Eco::Rust, "sea-orm", Tech::Orm("SeaORM")),
    (Eco::Go, "github.com/lib/pq", Tech::Store("PostgreSQL")),
    (Eco::Go, "github.com/jackc/pgx*", Tech::Store("PostgreSQL")),
    (
        Eco::Go,
        "gorm.io/driver/postgres",
        Tech::Store("PostgreSQL"),
    ),
    (
        Eco::Go,
        "github.com/go-sql-driver/mysql",
        Tech::Store("MySQL"),
    ),
    (Eco::Go, "gorm.io/driver/mysql", Tech::Store("MySQL")),
    (
        Eco::Go,
        "github.com/mattn/go-sqlite3",
        Tech::Store("SQLite"),
    ),
    (Eco::Go, "github.com/redis/go-redis*", Tech::Store("Redis")),
    (
        Eco::Go,
        "go.mongodb.org/mongo-driver*",
        Tech::Store("MongoDB"),
    ),
    (Eco::Go, "gorm.io/gorm", Tech::Orm("GORM")),
    // Fremde Systeme
    (
        Eco::Js,
        "@anthropic-ai/sdk",
        Tech::External("Claude API", AI),
    ),
    (Eco::Js, "openai", Tech::External("OpenAI API", AI)),
    (
        Eco::Js,
        "@google/genai",
        Tech::External("Google Gemini", AI),
    ),
    (
        Eco::Js,
        "@google/generative-ai",
        Tech::External("Google Gemini", AI),
    ),
    (
        Eco::Js,
        "stripe",
        Tech::External("Stripe", "Wickelt Zahlungen ab."),
    ),
    (
        Eco::Js,
        "@stripe/*",
        Tech::External("Stripe", "Wickelt Zahlungen ab."),
    ),
    (
        Eco::Js,
        "firebase",
        Tech::External("Firebase", "Dienste von Google Firebase."),
    ),
    (
        Eco::Js,
        "firebase-admin",
        Tech::External("Firebase", "Dienste von Google Firebase."),
    ),
    (
        Eco::Js,
        "@react-native-firebase/*",
        Tech::External("Firebase", "Dienste von Google Firebase."),
    ),
    (
        Eco::Js,
        "@supabase/supabase-js",
        Tech::External("Supabase", "Datenbank und Anmeldung als Dienst."),
    ),
    (
        Eco::Js,
        "@sentry/*",
        Tech::External("Sentry", "Sammelt Fehlerberichte."),
    ),
    (
        Eco::Js,
        "@clerk/*",
        Tech::External("Clerk", "Übernimmt die Anmeldung."),
    ),
    (
        Eco::Js,
        "@auth0/*",
        Tech::External("Auth0", "Übernimmt die Anmeldung."),
    ),
    (Eco::Js, "nodemailer", Tech::External("Mailserver", MAIL)),
    (Eco::Js, "resend", Tech::External("Resend", MAIL)),
    (Eco::Js, "@sendgrid/mail", Tech::External("SendGrid", MAIL)),
    (
        Eco::Js,
        "twilio",
        Tech::External("Twilio", "Verschickt SMS und Nachrichten."),
    ),
    (
        Eco::DotNet,
        "Stripe.net",
        Tech::External("Stripe", "Wickelt Zahlungen ab."),
    ),
    (Eco::DotNet, "MailKit", Tech::External("Mailserver", MAIL)),
    (Eco::DotNet, "SendGrid", Tech::External("SendGrid", MAIL)),
    (Eco::DotNet, "OpenAI", Tech::External("OpenAI API", AI)),
    (Eco::DotNet, "Anthropic", Tech::External("Claude API", AI)),
    (
        Eco::DotNet,
        "FirebaseAdmin",
        Tech::External("Firebase", "Dienste von Google Firebase."),
    ),
    (
        Eco::DotNet,
        "Sentry*",
        Tech::External("Sentry", "Sammelt Fehlerberichte."),
    ),
    (
        Eco::Jvm,
        "stripe-java",
        Tech::External("Stripe", "Wickelt Zahlungen ab."),
    ),
    (
        Eco::Jvm,
        "spring-boot-starter-mail",
        Tech::External("Mailserver", MAIL),
    ),
    (
        Eco::Jvm,
        "firebase-admin",
        Tech::External("Firebase", "Dienste von Google Firebase."),
    ),
    (Eco::Jvm, "anthropic-java", Tech::External("Claude API", AI)),
    (Eco::Jvm, "openai-java", Tech::External("OpenAI API", AI)),
    (Eco::Python, "anthropic", Tech::External("Claude API", AI)),
    (Eco::Python, "openai", Tech::External("OpenAI API", AI)),
    (
        Eco::Python,
        "google-genai",
        Tech::External("Google Gemini", AI),
    ),
    (
        Eco::Python,
        "google-generativeai",
        Tech::External("Google Gemini", AI),
    ),
    (
        Eco::Python,
        "stripe",
        Tech::External("Stripe", "Wickelt Zahlungen ab."),
    ),
    (
        Eco::Python,
        "firebase-admin",
        Tech::External("Firebase", "Dienste von Google Firebase."),
    ),
    (
        Eco::Python,
        "sentry-sdk",
        Tech::External("Sentry", "Sammelt Fehlerberichte."),
    ),
    (
        Eco::Php,
        "stripe/stripe-php",
        Tech::External("Stripe", "Wickelt Zahlungen ab."),
    ),
    (
        Eco::Rust,
        "async-stripe",
        Tech::External("Stripe", "Wickelt Zahlungen ab."),
    ),
    (Eco::Rust, "lettre", Tech::External("Mailserver", MAIL)),
];

/// Images aus Compose-Dateien, nach dem Namen ohne Registry und Version.
const IMAGES: &[(&str, &str)] = &[
    ("postgres", "PostgreSQL"),
    ("postgis", "PostgreSQL"),
    ("pgvector", "PostgreSQL"),
    ("mysql", "MySQL"),
    ("mariadb", "MariaDB"),
    ("mongo", "MongoDB"),
    ("redis", "Redis"),
    ("valkey", "Redis"),
    ("minio", "S3-Speicher"),
    ("elasticsearch", "Elasticsearch"),
    ("opensearch", "OpenSearch"),
];

#[derive(Debug, Default)]
pub struct Inventory {
    pub components: Vec<Component>,
    /// Datenbank → Belege und zugreifende Bausteine
    pub stores: BTreeMap<String, Usage>,
    pub externals: BTreeMap<String, (String, Usage)>,
    /// Projekte ohne eigenen Baustein, deren Code zu einem Baustein gehört
    libraries: Vec<Library>,
}

#[derive(Debug, Default)]
pub struct Usage {
    pub files: BTreeSet<String>,
    pub components: BTreeSet<usize>,
}

#[derive(Debug)]
struct Library {
    dir: String,
    eco: Eco,
    owner: usize,
}

#[derive(Debug)]
pub struct Component {
    pub name: String,
    pub dir: String,
    pub eco: Eco,
    pub kind: Kind,
    /// z. B. „React 19“
    pub framework: Option<String>,
    pub orm: Option<&'static str>,
    pub description: Option<String>,
    pub files: BTreeSet<String>,
    pub operations: Vec<FoundOperation>,
    /// Pfad einer Schnittstelle → Dateien, in denen sie steht
    pub sources: BTreeMap<String, BTreeSet<String>>,
    pub entities: Vec<FoundEntity>,
    /// Adresse einer Seite → Dateien, in denen sie steht
    pub pages: BTreeMap<String, BTreeSet<String>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FoundOperation {
    pub method: String,
    pub path: String,
    pub input: Option<String>,
    pub output: Option<String>,
}

#[derive(Debug, Clone)]
pub struct FoundEntity {
    pub name: String,
    pub file: String,
    pub description: Option<String>,
    pub fields: Vec<Field>,
    pub references: Vec<Reference>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Reference {
    pub target: String,
    pub label: String,
    pub cardinality: Cardinality,
}

impl Inventory {
    /// Baustein, zu dem eine Datei gehört: der mit dem längsten passenden Ordner.
    pub fn owner(&self, path: &str, eco: Eco) -> Option<usize> {
        let components = self
            .components
            .iter()
            .enumerate()
            .map(|(i, component)| (&component.dir, component.eco, i));
        let libraries = self
            .libraries
            .iter()
            .map(|lib| (&lib.dir, lib.eco, lib.owner));
        components
            .chain(libraries)
            .filter(|(dir, other, _)| *other == eco && is_inside(path, dir))
            // Bei gleichem Ordner zählt der zuerst gefundene Baustein.
            .min_by_key(|(dir, _, index)| (std::cmp::Reverse(dir.len()), *index))
            .map(|(_, _, index)| index)
    }
}

pub fn is_inside(path: &str, dir: &str) -> bool {
    dir.is_empty()
        || path
            .strip_prefix(dir)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn split(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}

#[derive(Debug, Clone)]
struct Dependency {
    name: String,
    version: Option<String>,
    dev: bool,
}

#[derive(Debug)]
struct Manifest {
    files: BTreeSet<String>,
    dir: String,
    eco: Eco,
    name: Option<String>,
    description: Option<String>,
    dependencies: Vec<Dependency>,
    /// Lässt sich für sich allein starten.
    runnable: bool,
}

impl Manifest {
    fn new(path: &str, eco: Eco) -> Self {
        Self {
            files: [path.to_string()].into(),
            dir: split(path).0.to_string(),
            eco,
            name: None,
            description: None,
            dependencies: Vec::new(),
            runnable: false,
        }
    }

    fn depend(&mut self, name: impl Into<String>, version: Option<&str>, dev: bool) {
        self.dependencies.push(Dependency {
            name: name.into(),
            version: version.map(Into::into),
            dev,
        });
    }

    fn techs(&self) -> impl Iterator<Item = (Tech, &Dependency)> {
        TECHS
            .iter()
            .filter(|(eco, ..)| *eco == self.eco)
            .filter_map(|(_, pattern, tech)| {
                let dependency = self.dependencies.iter().find(|dep| {
                    let name = dep.name.as_str();
                    match pattern.strip_suffix('*') {
                        Some(prefix) => name.starts_with(prefix),
                        None => name == *pattern,
                    }
                })?;
                Some((*tech, dependency))
            })
    }

    fn versioned(&self, label: &str, dependency: &Dependency) -> String {
        // Spring-Pakete erben ihre Version vom übergeordneten Projekt.
        let version = dependency.version.as_deref().or_else(|| {
            let parent = self
                .dependencies
                .iter()
                .find(|dep| dep.name == "spring-boot-starter-parent")?;
            parent.version.as_deref()
        });
        let Some(found) = version.and_then(|version| re!(r"(\d+)(?:\.(\d+))?").captures(version))
        else {
            return label.into();
        };
        match (&found[1], found.get(2)) {
            ("0", Some(minor)) => format!("{label} 0.{}", minor.as_str()),
            (major, _) => format!("{label} {major}"),
        }
    }
}

pub fn scan(repo: &Repo, warnings: &mut Vec<String>) -> Inventory {
    let manifests = read_all(repo, warnings);
    let mut inventory = Inventory::default();
    let mut owners: Vec<Vec<usize>> = vec![Vec::new(); manifests.len()];

    for (index, manifest) in manifests.iter().enumerate() {
        let techs: Vec<_> = manifest.techs().collect();
        // Svelte und Vite-Projekte führen ihr Framework oft nur als Entwicklungspaket.
        let ui = techs.iter().find_map(|(tech, dep)| match tech {
            Tech::Ui(label) => Some(manifest.versioned(label, dep)),
            _ => None,
        });
        let server = techs.iter().find_map(|(tech, dep)| match tech {
            Tech::Server(label) if !dep.dev => Some(manifest.versioned(label, dep)),
            _ => None,
        });
        let wraps_other = manifests.iter().any(|other| {
            other.eco == manifest.eco
                && other.dir != manifest.dir
                && is_inside(&other.dir, &manifest.dir)
        });
        // Ein kleines Programm neben dem Code macht aus einer eingebundenen Bibliothek keinen Dienst.
        let is_library = manifest.name.as_ref().is_some_and(|name| {
            manifests.iter().any(|other| {
                other.eco == manifest.eco
                    && other.dir != manifest.dir
                    && (other.dependencies.iter()).any(|dep| !dep.dev && dep.name == *name)
            })
        });
        let plain_service = ui.is_none()
            && server.is_none()
            && !is_library
            && (manifest.runnable || (!wraps_other && is_deployed(repo, &manifest.dir)));

        let mut found = Vec::new();
        // Der Server steht vorn: Ihm gehören in gemischten Paketen Code, Datenbanken und fremde Systeme.
        if server.is_some() || plain_service {
            found.push((Kind::Service, server));
        }
        if let Some(label) = ui {
            found.push((Kind::Ui, Some(label)));
        }
        let both = found.len() == 2;
        for (kind, framework) in found {
            owners[index].push(inventory.components.len());
            let mut name = component_name(repo, manifest, &manifests);
            if both {
                name.push_str(if kind == Kind::Ui {
                    " (Oberfläche)"
                } else {
                    " (Server)"
                });
            }
            inventory.components.push(Component {
                name,
                dir: manifest.dir.clone(),
                eco: manifest.eco,
                kind,
                framework,
                orm: None,
                description: describe(repo, manifest),
                files: manifest.files.clone(),
                operations: Vec::new(),
                sources: BTreeMap::new(),
                entities: Vec::new(),
                pages: BTreeMap::new(),
            });
        }
    }
    adopt_libraries(&manifests, &mut owners, &mut inventory);
    make_names_unique(&mut inventory.components);

    for (index, manifest) in manifests.iter().enumerate() {
        for (tech, _) in manifest.techs().filter(|(_, dep)| !dep.dev) {
            let Some(&owner) = owners[index].first() else {
                continue;
            };
            let usage = match tech {
                Tech::Store("H2") if has_other_store(manifest) => continue,
                Tech::Store(name) => inventory.stores.entry(name.into()).or_default(),
                Tech::External(name, description) => {
                    &mut inventory
                        .externals
                        .entry(name.into())
                        .or_insert_with(|| (description.into(), Usage::default()))
                        .1
                }
                Tech::Orm(label) => {
                    inventory.components[owner].orm.get_or_insert(label);
                    continue;
                }
                _ => continue,
            };
            usage.files.extend(manifest.files.iter().cloned());
            usage.components.insert(owner);
        }
    }
    read_compose(repo, &mut inventory, warnings);
    inventory
}

/// H2 dient neben einer echten Datenbank fast immer nur der Entwicklung.
fn has_other_store(manifest: &Manifest) -> bool {
    manifest
        .techs()
        .any(|(tech, dep)| !dep.dev && matches!(tech, Tech::Store(name) if name != "H2"))
}

/// Ordnet Bibliotheken dem Dienst zu, der sie direkt oder über andere Bibliotheken einbindet.
fn adopt_libraries(manifests: &[Manifest], owners: &mut [Vec<usize>], inventory: &mut Inventory) {
    let mut pending: Vec<usize> = (0..manifests.len())
        .filter(|i| !owners[*i].is_empty())
        .collect();
    while let Some(user) = pending.pop() {
        let owner = owners[user][0];
        for (index, library) in manifests.iter().enumerate() {
            let used = owners[index].is_empty()
                && library.eco == manifests[user].eco
                && library.name.as_ref().is_some_and(|name| {
                    manifests[user]
                        .dependencies
                        .iter()
                        .any(|dep| !dep.dev && dep.name == *name)
                });
            if used {
                owners[index].push(owner);
                inventory.libraries.push(Library {
                    dir: library.dir.clone(),
                    eco: library.eco,
                    owner,
                });
                pending.push(index);
            }
        }
    }
}

fn is_deployed(repo: &Repo, dir: &str) -> bool {
    [
        "Dockerfile",
        "Procfile",
        "railway.json",
        "railway.toml",
        "nixpacks.toml",
    ]
    .iter()
    .any(|name| repo.get(&join(dir, name)).is_some())
}

pub fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.into()
    } else {
        format!("{dir}/{name}")
    }
}

fn component_name(repo: &Repo, manifest: &Manifest, manifests: &[Manifest]) -> String {
    let mut parts: Vec<&str> = manifest
        .dir
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    if parts.is_empty() {
        return repo.name.clone();
    }
    if parts.len() > 1
        && matches!(
            parts[0],
            "apps" | "packages" | "services" | "crates" | "src" | "cmd" | "libs"
        )
    {
        parts.remove(0);
        return parts.join("/");
    }
    // Der oberste Ordner genügt, solange darin nur ein Projekt mit eigenem Inhalt liegt.
    let siblings = manifests
        .iter()
        .filter(|other| is_inside(&join(&other.dir, ""), parts[0]))
        .filter(|other| other.techs().next().is_some() || other.runnable)
        .count();
    if siblings <= 1 {
        parts[0].into()
    } else {
        manifest.dir.clone()
    }
}

fn make_names_unique(components: &mut [Component]) {
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for component in components {
        let count = seen.entry(component.name.clone()).or_default();
        *count += 1;
        if *count > 1 {
            component.name = format!("{} {}", component.name, count);
        }
    }
}

fn describe(repo: &Repo, manifest: &Manifest) -> Option<String> {
    let readme = || {
        // Die README an der Wurzel beschreibt das ganze Projekt und steht schon im Ziel.
        if manifest.dir.is_empty() {
            return None;
        }
        ["README.md", "readme.md", "Readme.md"]
            .iter()
            .find_map(|name| repo.get(&join(&manifest.dir, name)))
            .and_then(first_paragraph)
    };
    manifest
        .description
        .as_deref()
        .and_then(summary)
        .or_else(readme)
}

fn read_all(repo: &Repo, warnings: &mut Vec<String>) -> Vec<Manifest> {
    let mut manifests: Vec<Manifest> = Vec::new();
    for (path, text) in &repo.files {
        let (dir, name) = split(path);
        let lower = name.to_ascii_lowercase();
        let manifest = match lower.as_str() {
            "package.json" => package_json(path, text),
            "composer.json" => composer_json(path, text),
            "pom.xml" => pom_xml(path, text),
            "build.gradle" | "build.gradle.kts" => Ok(Some(gradle(path, text))),
            "cargo.toml" => cargo_toml(repo, path, text),
            "pyproject.toml" => pyproject_toml(path, text),
            "go.mod" => Ok(Some(go_mod(repo, path, text))),
            _ if lower.ends_with(".csproj") => csproj(path, text),
            _ if lower.starts_with("requirements") && lower.ends_with(".txt") => {
                Ok(Some(requirements(path, text)))
            }
            _ => continue,
        };
        match manifest {
            Ok(Some(manifest)) => {
                // Mehrere requirements-Dateien und eine pyproject.toml beschreiben dasselbe Projekt.
                let same = manifests.iter_mut().find(|other| {
                    other.eco == Eco::Python && manifest.eco == Eco::Python && other.dir == dir
                });
                if let Some(same) = same {
                    same.files.extend(manifest.files);
                    same.dependencies.extend(manifest.dependencies);
                    same.name = same.name.take().or(manifest.name);
                    same.description = same.description.take().or(manifest.description);
                } else {
                    manifests.push(manifest);
                }
            }
            Ok(None) => {}
            Err(error) => warnings.push(format!("`{path}` ist nicht lesbar: {error}")),
        }
    }
    manifests
}

type Parsed = Result<Option<Manifest>, String>;

fn json_dependencies(manifest: &mut Manifest, json: &serde_json::Value, key: &str, dev: bool) {
    for (name, version) in json[key].as_object().into_iter().flatten() {
        manifest.depend(name, version.as_str(), dev);
    }
}

fn package_json(path: &str, text: &str) -> Parsed {
    let json: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let mut manifest = Manifest::new(path, Eco::Js);
    manifest.name = json["name"].as_str().map(Into::into);
    manifest.description = json["description"].as_str().map(Into::into);
    json_dependencies(&mut manifest, &json, "dependencies", false);
    json_dependencies(&mut manifest, &json, "devDependencies", true);
    Ok(Some(manifest))
}

fn composer_json(path: &str, text: &str) -> Parsed {
    let json: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let mut manifest = Manifest::new(path, Eco::Php);
    manifest.name = json["name"].as_str().map(Into::into);
    manifest.description = json["description"].as_str().map(Into::into);
    json_dependencies(&mut manifest, &json, "require", false);
    json_dependencies(&mut manifest, &json, "require-dev", true);
    Ok(Some(manifest))
}

fn csproj(path: &str, text: &str) -> Parsed {
    let xml = roxmltree::Document::parse(text).map_err(|e| e.to_string())?;
    let value = |name: &str| {
        xml.descendants()
            .find(|node| node.has_tag_name(name))
            .and_then(|node| node.text())
            .map(str::trim)
    };
    let mut manifest = Manifest::new(path, Eco::DotNet);
    let stem = |path: &str| {
        let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
        name.trim_end_matches(".csproj").to_string()
    };
    manifest.name = Some(stem(path));
    manifest.description = value("Description").map(Into::into);
    let framework = value("TargetFramework").or_else(|| value("TargetFrameworks"));
    if let Some(sdk) = xml.root_element().attribute("Sdk") {
        manifest.depend(sdk, framework, false);
    }
    for node in xml.descendants() {
        let Some(include) = node.attribute("Include") else {
            continue;
        };
        if node.has_tag_name("PackageReference") {
            let version = node.attribute("Version");
            manifest.depend(include, version, false);
        } else if node.has_tag_name("ProjectReference") {
            manifest.depend(stem(include), None, false);
        }
    }
    if manifest
        .dependencies
        .iter()
        .any(|dep| dep.name == "Microsoft.NET.Test.Sdk")
    {
        return Ok(None);
    }
    manifest.runnable =
        value("OutputType").is_some_and(|kind| kind.to_ascii_lowercase().ends_with("exe"));
    Ok(Some(manifest))
}

fn pom_xml(path: &str, text: &str) -> Parsed {
    // Ohne den Standard-Namensraum lassen sich die Elemente direkt beim Namen nennen.
    let xml = roxmltree::Document::parse(text).map_err(|e| e.to_string())?;
    fn child<'a>(node: roxmltree::Node<'a, '_>, name: &str) -> Option<&'a str> {
        node.children()
            .find(|n| n.tag_name().name() == name)?
            .text()
            .map(str::trim)
    }
    let root = xml.root_element();
    let mut manifest = Manifest::new(path, Eco::Jvm);
    manifest.name = child(root, "artifactId").map(Into::into);
    // Den Standardtext von Spring Initializr übernimmt der Import nicht.
    manifest.description = child(root, "description")
        .filter(|text| !text.is_empty() && *text != "Demo project for Spring Boot")
        .map(Into::into);
    for node in root.descendants() {
        let is_dependency = node.tag_name().name() == "dependency"
            && !node.ancestors().any(|n| {
                matches!(
                    n.tag_name().name(),
                    "dependencyManagement" | "plugin" | "exclusions"
                )
            });
        if is_dependency || node.tag_name().name() == "parent" {
            let Some(name) = child(node, "artifactId") else {
                continue;
            };
            let dev = child(node, "scope") == Some("test");
            let version = child(node, "version").filter(|version| !version.starts_with('$'));
            manifest.depend(name, version, dev);
        }
    }
    Ok(Some(manifest))
}

fn gradle(path: &str, text: &str) -> Manifest {
    let mut manifest = Manifest::new(path, Eco::Jvm);
    manifest.name = split(&manifest.dir).1.to_string().into();
    let dependency = re!(r#"(?m)^\s*(\w+)\s*\(?\s*["']([\w.\-]+):([\w.\-]+)(?::([\w.\-]+))?["']"#);
    for found in dependency.captures_iter(text) {
        let dev = found[1].starts_with("test") || &found[1] == "developmentOnly";
        manifest.depend(&found[3], found.get(4).map(|m| m.as_str()), dev);
    }
    for found in re!(r#"project\s*\(\s*["']:?([\w:\-]+)["']"#).captures_iter(text) {
        manifest.depend(found[1].rsplit(':').next().unwrap_or_default(), None, false);
    }
    let boot = re!(r#"org\.springframework\.boot["']\)?\s*version\s*["']([\d.]+)"#);
    if let Some(found) = boot.captures(text) {
        manifest.depend("spring-boot-starter-parent", Some(&found[1]), false);
    }
    manifest
}

fn cargo_toml(repo: &Repo, path: &str, text: &str) -> Parsed {
    let toml: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| e.message().to_string())?;
    let Some(package) = toml.get("package") else {
        return Ok(None);
    };
    let mut manifest = Manifest::new(path, Eco::Rust);
    let text_of = |key: &str| package.get(key).and_then(|v| v.as_str()).map(String::from);
    manifest.name = text_of("name");
    manifest.description = text_of("description");
    for (key, dev) in [("dependencies", false), ("dev-dependencies", true)] {
        for (name, value) in toml
            .get(key)
            .and_then(|v| v.as_table())
            .into_iter()
            .flatten()
        {
            let version = value.as_str().or_else(|| value.get("version")?.as_str());
            manifest.depend(name, version, dev);
            for feature in value
                .get("features")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
            {
                let feature = feature.as_str().unwrap_or_default();
                manifest.depend(format!("{name}+{feature}"), version, dev);
            }
        }
    }
    manifest.runnable =
        toml.contains_key("bin") || repo.get(&join(&manifest.dir, "src/main.rs")).is_some();
    Ok(Some(manifest))
}

fn python_requirement(manifest: &mut Manifest, line: &str, dev: bool) {
    let found = re!(r"^\s*([A-Za-z0-9][\w.\-]*)(?:\[[^\]]*\])?\s*(?:[=~><!]=?=?\s*([\d.]+))?")
        .captures(line);
    if let Some(found) = found {
        let name = found[1].to_ascii_lowercase().replace(['_', '.'], "-");
        manifest.depend(name, found.get(2).map(|m| m.as_str()), dev);
    }
}

fn requirements(path: &str, text: &str) -> Manifest {
    let mut manifest = Manifest::new(path, Eco::Python);
    let dev = re!(r"(?i)dev|test|lint").is_match(split(path).1);
    for line in text.lines() {
        python_requirement(&mut manifest, line, dev);
    }
    manifest
}

fn pyproject_toml(path: &str, text: &str) -> Parsed {
    let toml: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| e.message().to_string())?;
    let mut manifest = Manifest::new(path, Eco::Python);
    let poetry = toml.get("tool").and_then(|tool| tool.get("poetry"));
    for project in [toml.get("project"), poetry].into_iter().flatten() {
        let text_of = |key: &str| project.get(key).and_then(|v| v.as_str()).map(String::from);
        manifest.name = manifest.name.or(text_of("name"));
        manifest.description = manifest.description.or(text_of("description"));
        match project.get("dependencies") {
            Some(toml::Value::Array(list)) => {
                for line in list.iter().filter_map(|v| v.as_str()) {
                    python_requirement(&mut manifest, line, false);
                }
            }
            Some(toml::Value::Table(table)) => {
                for (name, value) in table {
                    let version = value.as_str().or_else(|| value.get("version")?.as_str());
                    manifest.depend(name.to_ascii_lowercase(), version, false);
                }
            }
            _ => {}
        }
    }
    Ok(Some(manifest))
}

fn go_mod(repo: &Repo, path: &str, text: &str) -> Manifest {
    let mut manifest = Manifest::new(path, Eco::Go);
    manifest.name = crate::text::capture(re!(r"(?m)^module\s+(\S+)"), text);
    for line in text.lines().filter(|line| !line.contains("// indirect")) {
        if let Some(found) =
            re!(r"^\s*(?:require\s+)?([\w.\-]+\.[\w.\-]+/\S+)\s+v([\d.]+)").captures(line)
        {
            manifest.depend(&found[1], Some(&found[2]), false);
        }
    }
    manifest.runnable = repo.files.iter().any(|(path, text)| {
        path.ends_with(".go")
            && is_inside(path, &manifest.dir)
            && re!(r"(?m)^package main\b").is_match(text)
    });
    manifest
}

/// Compose-Dateien verraten Datenbanken, die im Code nur als Adresse vorkommen.
fn read_compose(repo: &Repo, inventory: &mut Inventory, warnings: &mut Vec<String>) {
    for (path, text) in &repo.files {
        let (dir, name) = split(path);
        if !re!(r"^(docker-)?compose\.ya?ml$").is_match(name) {
            continue;
        }
        if is_too_nested(text) {
            warnings.push(format!(
                "`{path}` ist zu tief verschachtelt und wurde übersprungen."
            ));
            continue;
        }
        let yaml: serde_yaml_ng::Value = match serde_yaml_ng::from_str(text) {
            Ok(yaml) => yaml,
            Err(error) => {
                warnings.push(format!("`{path}` ist nicht lesbar: {error}"));
                continue;
            }
        };
        let images = yaml["services"]
            .as_mapping()
            .into_iter()
            .flat_map(|services| services.values())
            .filter_map(|service| service["image"].as_str());
        for image in images {
            let name = image.rsplit('/').next().unwrap_or(image);
            let name = name.split([':', '@']).next().unwrap_or(name);
            let Some((_, store)) = IMAGES.iter().find(|(image, _)| name == *image) else {
                continue;
            };
            let usage = inventory.stores.entry(store.to_string()).or_default();
            usage.files.insert(path.clone());
            // Ein Dienst mit Zugriffsschicht, aber ohne erkannten Treiber, nutzt diese Datenbank.
            if usage.components.is_empty() && *store != "Redis" {
                usage.components.extend(
                    inventory
                        .components
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| c.orm.is_some() && is_inside(&join(&c.dir, ""), dir))
                        .map(|(i, _)| i),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan_files(files: &[(&str, &str)]) -> Inventory {
        let mut warnings = Vec::new();
        let inventory = scan(
            &Repo::from_files("demo", files.iter().copied()),
            &mut warnings,
        );
        assert_eq!(warnings, Vec::<String>::new());
        inventory
    }

    #[test]
    fn assigns_library_projects_to_their_service() {
        let inventory = scan_files(&[
            (
                "src/Api/Api.csproj",
                r#"<Project Sdk="Microsoft.NET.Sdk.Web"><PropertyGroup><TargetFramework>net9.0</TargetFramework></PropertyGroup>
                <ItemGroup><ProjectReference Include="..\Data\Data.csproj" /></ItemGroup></Project>"#,
            ),
            (
                "src/Data/Data.csproj",
                r#"<Project Sdk="Microsoft.NET.Sdk"><ItemGroup><PackageReference Include="Npgsql" Version="9.0.0" /></ItemGroup></Project>"#,
            ),
        ]);
        assert_eq!(inventory.components.len(), 1);
        assert_eq!(inventory.components[0].name, "Api");
        assert_eq!(
            inventory.components[0].framework.as_deref(),
            Some("ASP.NET Core 9")
        );
        assert!(inventory.stores["PostgreSQL"].components.contains(&0));
        assert_eq!(inventory.owner("src/Data/User.cs", Eco::DotNet), Some(0));
        assert_eq!(inventory.owner("src/Other/User.cs", Eco::DotNet), None);
    }

    #[test]
    fn splits_mixed_packages_and_ignores_wrappers() {
        let inventory = scan_files(&[
            (
                "package.json",
                r#"{"name": "root", "devDependencies": {"prettier": "3"}}"#,
            ),
            ("railway.json", "{}"),
            (
                "app/package.json",
                r#"{"dependencies": {"express": "^5.0.0", "react-dom": "^19.1.0", "pg": "8", "stripe": "1"}}"#,
            ),
        ]);
        let names: Vec<_> = inventory
            .components
            .iter()
            .map(|c| (c.name.as_str(), c.kind))
            .collect();
        assert_eq!(
            names,
            [
                ("app (Server)", Kind::Service),
                ("app (Oberfläche)", Kind::Ui)
            ]
        );
        assert_eq!(inventory.owner("app/server.ts", Eco::Js), Some(0));
        assert!(inventory.stores["PostgreSQL"].components.contains(&0));
        assert!(inventory.externals["Stripe"].1.components.contains(&0));
    }

    #[test]
    fn reads_python_poetry_go_and_cargo() {
        let inventory = scan_files(&[
            (
                "a/pyproject.toml",
                "[tool.poetry.dependencies]\nFastAPI = \"^0.115\"\n",
            ),
            (
                "b/go.mod",
                "module x\nrequire (\n\tgithub.com/gin-gonic/gin v1.10.0\n)\n",
            ),
            (
                "c/Cargo.toml",
                "[package]\nname = \"c\"\n[dependencies]\naxum = \"0.8\"\nsqlx = { version = \"0.9\", features = [\"postgres\"] }\n",
            ),
        ]);
        let labels: Vec<_> = inventory
            .components
            .iter()
            .filter_map(|c| c.framework.as_deref())
            .collect();
        assert_eq!(labels, ["FastAPI 0.115", "Gin 1", "Axum 0.8"]);
        assert!(inventory.stores["PostgreSQL"].components.contains(&2));
    }
}
