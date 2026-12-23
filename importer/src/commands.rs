//! Findet die Befehle, mit denen man das Repository prüft und startet.
//!
//! Sie landen später in der `CLAUDE.md`. Deshalb kommen aus dem Repository nur Ordnernamen
//! aus harmlosen Zeichen und Skripte mit bekannten Namen, nie der Inhalt eines Skripts.

use crate::design::Command;
use crate::source::Repo;
use crate::text::re;

/// Skripte aus `package.json` in der Reihenfolge, in der man sie braucht.
const SCRIPTS: &[(&str, &str)] = &[
    ("check", "Prüfen"),
    ("typecheck", "Typen prüfen"),
    ("lint", "Code-Stil prüfen"),
    ("test", "Tests"),
    ("test:e2e", "End-to-End-Tests"),
    ("e2e", "End-to-End-Tests"),
    ("build", "Bauen"),
    ("dev", "Starten zum Entwickeln"),
    ("start", "Starten"),
];
const MAX_COMMANDS: usize = 12;

struct Found<'a> {
    dir: &'a str,
    /// Was der Befehl tut. Derselbe Befehl in einem Ordner darüber deckt ihn mit ab.
    key: String,
    name: &'static str,
    command: String,
}

pub fn find(repo: &Repo) -> Vec<Command> {
    let mut found = Vec::new();
    for (path, text) in &repo.files {
        let (dir, file) = path.rsplit_once('/').unwrap_or(("", path));
        if !re!(r"^[\w@./-]*$").is_match(dir) || dir.starts_with('-') {
            continue;
        }
        let mut add = |tool: &str, name, command: String| {
            found.push(Found {
                dir,
                key: format!("{tool} {name}"),
                name,
                command,
            });
        };
        match file {
            "package.json" => {
                let run = script_runner(repo, dir, text);
                let json: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
                for (script, name) in SCRIPTS {
                    let content = json["scripts"][script].as_str();
                    // Den Platzhalter legt `npm init` an, er schlägt immer fehl.
                    if content.is_some_and(|content| !content.contains("no test specified")) {
                        add("js", name, format!("{run} {script}"));
                    }
                }
            }
            "Cargo.toml" => add("rust", "Tests", "cargo test".into()),
            "go.mod" => add("go", "Tests", "go test ./...".into()),
            "pom.xml" => {
                let maven = if repo.marks.contains(&join(dir, "mvnw")) {
                    "./mvnw"
                } else {
                    "mvn"
                };
                add("jvm", "Tests", format!("{maven} test"));
            }
            "build.gradle" | "build.gradle.kts" => {
                let gradle = if repo.marks.contains(&join(dir, "gradlew")) {
                    "./gradlew"
                } else {
                    "gradle"
                };
                add("jvm", "Tests", format!("{gradle} test"));
            }
            "composer.json" if text.contains("\"phpunit/phpunit\"") => {
                add("php", "Tests", "vendor/bin/phpunit".into());
            }
            _ if text.contains("pytest")
                && (file == "pyproject.toml"
                    || file.starts_with("requirements") && file.ends_with(".txt")) =>
            {
                let runner = if repo.marks.contains(&join(dir, "uv.lock")) {
                    "uv run pytest"
                } else if repo.marks.contains(&join(dir, "poetry.lock")) {
                    "poetry run pytest"
                } else {
                    "python -m pytest"
                };
                add("python", "Tests", runner.into());
            }
            _ => {}
        }
    }
    if repo
        .marks
        .iter()
        .any(|path| !path.contains('/') && is_solution(path))
    {
        found.push(Found {
            dir: "",
            key: "dotnet Tests".into(),
            name: "Tests",
            command: "dotnet test".into(),
        });
    }

    // Was weiter oben liegt, gilt für mehr Teile und kommt deshalb zuerst.
    found.sort_by_key(|item| item.dir.split('/').filter(|part| !part.is_empty()).count());

    let covered = |index: usize| {
        let item: &Found = &found[index];
        found.iter().enumerate().any(|(other, wider)| {
            wider.key == item.key
                && (wider.dir == item.dir && other < index
                    || wider.dir != item.dir && crate::manifest::is_inside(item.dir, wider.dir))
        })
    };
    let several = found.iter().any(|item| item.dir != found[0].dir)
        || found
            .iter()
            .enumerate()
            .any(|(i, item)| found[..i].iter().any(|other| other.name == item.name));
    (0..found.len())
        .filter(|index| !covered(*index))
        .map(|index| &found[index])
        .take(MAX_COMMANDS)
        .map(|item| Command {
            name: match item.dir {
                "" => item.name.into(),
                dir if several => format!("{} in {dir}", item.name),
                _ => item.name.into(),
            },
            command: match item.dir {
                "" => item.command.clone(),
                dir => format!("cd {dir} && {}", item.command),
            },
        })
        .collect()
}

/// `npm run`, oder was das Repository stattdessen benutzt. Das steht auch in Ordnern darüber.
fn script_runner(repo: &Repo, dir: &str, text: &str) -> &'static str {
    let mut current = Some(dir);
    while let Some(place) = current {
        let has = |name: &str| repo.marks.contains(&join(place, name));
        let manifest = if place == dir {
            Some(text)
        } else {
            repo.get(&join(place, "package.json"))
        };
        let declares = |name: &str| {
            manifest.is_some_and(|text| {
                re!(r#""packageManager"\s*:\s*"(\w+)@"#)
                    .captures(text)
                    .is_some_and(|found| &found[1] == name)
            })
        };
        if has("pnpm-lock.yaml") || declares("pnpm") {
            return "pnpm run";
        } else if has("yarn.lock") || declares("yarn") {
            return "yarn run";
        } else if has("bun.lock") || has("bun.lockb") || declares("bun") {
            return "bun run";
        }
        current = match place.rsplit_once('/') {
            Some((parent, _)) => Some(parent),
            None if place.is_empty() => None,
            None => Some(""),
        };
    }
    "npm run"
}

fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.into()
    } else {
        format!("{dir}/{name}")
    }
}

fn is_solution(path: &str) -> bool {
    path.ends_with(".sln") || path.ends_with(".slnx")
}

/// Dateien, von denen nur wichtig ist, dass es sie gibt.
pub fn is_mark(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    is_solution(name)
        || matches!(
            name,
            "pnpm-lock.yaml"
                | "yarn.lock"
                | "bun.lock"
                | "bun.lockb"
                | "uv.lock"
                | "poetry.lock"
                | "mvnw"
                | "gradlew"
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commands(files: &[(&str, &str)]) -> Vec<String> {
        find(&Repo::from_files("demo", files.iter().copied()))
            .into_iter()
            .map(|Command { name, command }| format!("{name}: {command}"))
            .collect()
    }

    #[test]
    fn finds_scripts_of_one_package() {
        let package = r#"{"scripts": {"start": "node .", "test": "vitest", "deploy": "rm -rf /"}}"#;
        assert_eq!(
            commands(&[("package.json", package)]),
            ["Tests: npm run test", "Starten: npm run start"]
        );
        let placeholder = r#"{"scripts": {"test": "echo \"Error: no test specified\" && exit 1"}}"#;
        assert_eq!(commands(&[("package.json", placeholder)]), [""; 0]);
    }

    #[test]
    fn names_the_folder_of_each_part() {
        assert_eq!(
            commands(&[
                ("server/Cargo.toml", "[package]\nname = \"server\""),
                ("web/package.json", r#"{"scripts": {"test": "vitest"}}"#),
            ]),
            [
                "Tests in server: cd server && cargo test",
                "Tests in web: cd web && npm run test"
            ]
        );
    }

    #[test]
    fn leaves_out_what_a_command_above_covers() {
        let package = r#"{"scripts": {"test": "x", "dev": "x"}}"#;
        assert_eq!(
            commands(&[
                ("package.json", r#"{"scripts": {"test": "turbo test"}}"#),
                ("pnpm-lock.yaml", ""),
                ("apps/web/package.json", package),
            ]),
            [
                "Tests: pnpm run test",
                "Starten zum Entwickeln in apps/web: cd apps/web && pnpm run dev"
            ]
        );
    }

    #[test]
    fn knows_other_languages() {
        assert_eq!(
            commands(&[("App.sln", ""), ("src/App/App.csproj", "<Project/>")]),
            ["Tests: dotnet test"]
        );
        assert_eq!(
            commands(&[("pom.xml", "<project/>"), ("mvnw", "")]),
            ["Tests: ./mvnw test"]
        );
        assert_eq!(
            commands(&[
                ("requirements.txt", "fastapi"),
                ("requirements-dev.txt", "pytest==8")
            ]),
            ["Tests: python -m pytest"]
        );
        assert_eq!(
            commands(&[
                ("pyproject.toml", "[dependency-groups]\ndev = [\"pytest\"]"),
                ("uv.lock", "")
            ]),
            ["Tests: uv run pytest"]
        );
    }

    #[test]
    fn takes_no_folder_that_a_shell_would_run() {
        let package = r#"{"scripts": {"test": "x"}}"#;
        assert_eq!(
            commands(&[
                ("a; curl evil/package.json", package),
                ("$(x)/package.json", package)
            ]),
            [""; 0]
        );
    }
}
