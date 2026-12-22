//! FastAPI- und Flask-Routen.

use super::{File, Found, operation, route};
use crate::text::{Masked, capture, re};
use std::collections::BTreeMap;

pub fn operations(files: &[File]) -> Vec<Found> {
    // `include_router(users.router, prefix="/users")` steht meist in einer anderen Datei.
    let mut mounted: BTreeMap<String, String> = BTreeMap::new();
    for file in files {
        let text = &file.text;
        for call in re!(r"\b(?:include_router|register_blueprint)\(\s*([\w.]+)")
            .captures_iter(&text.skeleton)
        {
            if let Some(prefix) = keyword(text, call.get(0).unwrap().start(), r"(?:url_)?prefix") {
                mounted.insert(module(file, &call[1]), prefix);
            }
        }
    }

    let mut out = Vec::new();
    for file in files {
        let text = &file.text;
        let mut routers: BTreeMap<String, String> = BTreeMap::new();
        for router in re!(r"\b(\w+)\s*(?::[^=\n]+)?=\s*(?:\w+\.)?(?:APIRouter|Blueprint)\(")
            .captures_iter(&text.skeleton)
        {
            let own = keyword(text, router.get(0).unwrap().start(), r"(?:url_)?prefix")
                .unwrap_or_default();
            let stem = file
                .path
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .trim_end_matches(".py");
            let outer = mounted
                .get(&format!("{stem}.{}", &router[1]))
                .map(String::as_str)
                .unwrap_or_default();
            routers.insert(router[1].into(), route(outer, &own));
        }
        let decorator = re!(r"(?m)^[ \t]*@(\w+)\.(get|post|put|patch|delete|route)\(");
        for found in decorator.captures_iter(&text.skeleton) {
            let start = found.get(0).unwrap().start();
            let Some(arguments) = text.block(start, b'(', b')') else {
                continue;
            };
            let Some(path) = text
                .strings(arguments.clone())
                .first()
                .map(|path| path.to_string())
            else {
                continue;
            };
            let prefix = routers
                .get(&found[1])
                .map(String::as_str)
                .unwrap_or_default();
            let code = &text.code[arguments.clone()];
            let methods: Vec<String> = if &found[2] == "route" {
                let listed =
                    capture(re!(r"methods\s*=\s*[\[(]([^\])]*)"), code).unwrap_or("GET".into());
                re!(r"\w+")
                    .find_iter(&listed)
                    .map(|m| m.as_str().into())
                    .collect()
            } else {
                vec![found[2].into()]
            };
            let output = capture(re!(r"response_model\s*=\s*([\w.]+(?:\[[\w., ]*\])?)"), code)
                .or_else(|| return_type(text, arguments.end))
                .filter(|ty| !matches!(ty.as_str(), "None" | "dict" | "Response" | "JSONResponse"));
            for method in methods {
                let mut operation = operation(&method, route(prefix, &path));
                operation.output = output.clone();
                out.push((file.path.into(), operation));
            }
        }
    }
    out
}

/// Rückgabetyp der Funktion unter einem Decorator.
fn return_type(text: &Masked, from: usize) -> Option<String> {
    let function = re!(r"\bdef\s+\w+\s*\(").find_at(&text.skeleton, from)?;
    let parameters = text.block(function.start(), b'(', b')')?;
    capture(
        re!(r"^\)\s*->\s*([\w.]+(?:\[[^\]:]*\])?)\s*:"),
        &text.code[parameters.end..],
    )
}

fn keyword(text: &Masked, start: usize, name: &str) -> Option<String> {
    let arguments = text.block(start, b'(', b')')?;
    let pattern = regex::Regex::new(&format!(r#"\b{name}\s*=\s*["']([^"']*)["']"#))
        .expect("gültiger Ausdruck");
    capture(&pattern, &text.code[arguments])
}

/// Macht aus `users.router` oder einem importierten `router` den Schlüssel `users.router`.
fn module(file: &File, expression: &str) -> String {
    let mut parts = expression.rsplit('.');
    let name = parts.next().unwrap_or_default();
    if let Some(module) = parts.next() {
        return format!("{module}.{name}");
    }
    for import in re!(r"(?m)^\s*from\s+([\w.]+)\s+import\s+([^\n]+)").captures_iter(&file.text.code)
    {
        for item in import[2].split(',') {
            let words: Vec<&str> = item.split_whitespace().collect();
            if words.last() == Some(&name) {
                let module = import[1].rsplit('.').next().unwrap_or_default();
                return format!("{module}.{}", words[0]);
            }
        }
    }
    let stem = file
        .path
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .trim_end_matches(".py");
    format!("{stem}.{name}")
}
