//! Routen von Express, Fastify, Hono, Koa und NestJS.

use super::{File, Found, operation, route};
use crate::text::{capture, re};
use std::collections::BTreeMap;

pub fn operations(files: &[File]) -> Vec<Found> {
    let mounted = mounts(files);
    let mut out = Vec::new();
    for file in files {
        nest(file, &mut out);
        let code = &file.text.code;
        let call = re!(
            r#"\b(\w+)\s*\.\s*(get|post|put|patch|delete|all)\s*(?:<[^()]*>)?\(\s*["'`](/[^"'`\s]*)["'`]\s*,"#
        );
        for found in call.captures_iter(code) {
            // Aufrufe fremder Dienste sehen genauso aus wie Routen.
            if re!(r"(?i)axios|http|client|fetch|request|cache|redis|^api$").is_match(&found[1]) {
                continue;
            }
            let local = mounted.get(&(file.path.to_string(), found[1].to_string()));
            let whole = mounted.get(&(file.path.to_string(), String::new()));
            let prefix = local.or(whole).map(String::as_str).unwrap_or_default();
            let method = if &found[2] == "all" { "ANY" } else { &found[2] };
            out.push((
                file.path.into(),
                operation(method, route(prefix, &found[3])),
            ));
        }
    }
    out
}

/// Präfixe aus `app.use("/api", router)` und `app.route("/api", router)`.
/// Der Schlüssel ist Datei und Variable; eine leere Variable steht für die ganze Datei.
fn mounts(files: &[File]) -> BTreeMap<(String, String), String> {
    let mut out = BTreeMap::new();
    for file in files {
        let code = &file.text.code;
        let import = re!(
            r#"(?:import\s+(\w+)|import\s*\{([^}]*)\}|(?:const|let|var)\s+(\w+)|(?:const|let|var)\s*\{([^}]*)\})\s*(?:from\s*|=\s*(?:await\s+import|require)\(\s*)["'](\.[^"']*)["']"#
        );
        let mut imports: BTreeMap<String, String> = BTreeMap::new();
        for found in import.captures_iter(code) {
            let Some(target) = resolve(files, file.path, &found[5]) else {
                continue;
            };
            let names = (1..=4)
                .find_map(|i| found.get(i))
                .map_or("", |m| m.as_str());
            for name in names.split(',') {
                if let Some(name) = name.split_whitespace().last() {
                    imports.insert(name.into(), target.clone());
                }
            }
        }
        let mount = re!(r#"\.\s*(?:use|route|register)\(\s*["'`](/[^"'`]*)["'`]\s*,"#);
        for found in mount.captures_iter(code) {
            // Vor dem Router können noch Prüfungen stehen: `use("/api", auth(), router)`.
            let whole = found.get(0).expect("Treffer");
            let Some(arguments) = file.text.block(whole.start(), b'(', b')') else {
                continue;
            };
            let last = file.text.code[arguments].trim_end_matches([',', ' ', '\n']);
            let last = last.rsplit(',').next().unwrap_or_default();
            let Some(name) = capture(re!(r"^\s*(\w+)\s*(?:\(\s*\))?$"), last) else {
                continue;
            };
            let key = match imports.get(&name) {
                Some(target) => (target.clone(), String::new()),
                None => (file.path.to_string(), name),
            };
            out.insert(key, found[1].to_string());
        }
    }
    out
}

fn resolve(files: &[File], from: &str, target: &str) -> Option<String> {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in target.split('/') {
        match part {
            "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    let base = parts.join("/");
    let stem = re!(r"\.[cm]?jsx?$").replace(&base, "").into_owned();
    files.iter().map(|file| file.path).find_map(|path| {
        let candidate = re!(r"\.[cm]?[jt]sx?$").replace(path, "");
        let is_match = path == base || candidate == stem || candidate == format!("{stem}/index");
        is_match.then(|| path.to_string())
    })
}

fn nest(file: &File, out: &mut Vec<Found>) {
    let text = &file.text;
    for controller in re!(r"@Controller\(").find_iter(&text.skeleton) {
        let Some(arguments) = text.block(controller.start(), b'(', b')') else {
            continue;
        };
        let prefix = text
            .strings(arguments.clone())
            .first()
            .map_or("", |s| *s)
            .to_string();
        let Some(class) = re!(r"\bclass\s+\w+").find_at(&text.skeleton, arguments.end) else {
            continue;
        };
        let Some(body) = text.block(class.end(), b'{', b'}') else {
            continue;
        };
        for found in
            re!(r"@(Get|Post|Put|Patch|Delete)\(").captures_iter(&text.skeleton[body.clone()])
        {
            let start = body.start + found.get(0).unwrap().start();
            let Some(arguments) = text.block(start, b'(', b')') else {
                continue;
            };
            let path = text
                .strings(arguments)
                .first()
                .map_or("", |s| *s)
                .to_string();
            out.push((
                file.path.into(),
                operation(&found[1], route(&prefix, &path)),
            ));
        }
    }
}
