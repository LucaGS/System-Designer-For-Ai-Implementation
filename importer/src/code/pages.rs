//! Findet die Seiten einer Oberfläche: nach Ordnern benannt oder in einem Router eingetragen.

use super::{File, route};
use crate::text::re;

/// Pfad einer Seite und die Datei, in der sie steht.
type Page = (String, String);

/// Seiten, deren Adresse aus dem Dateinamen folgt. `path` gilt ab dem Ordner der Oberfläche.
pub fn from_path(path: &str, framework: &str) -> Option<String> {
    let path = path.strip_prefix("src/").unwrap_or(path);
    let (stem, extension) = path.rsplit_once('.')?;
    let script = matches!(extension, "tsx" | "jsx" | "ts" | "js");
    let place = if framework.starts_with("SvelteKit") && extension == "svelte" {
        format!("/{stem}")
            .strip_suffix("/+page")?
            .strip_prefix("/routes")?
            .to_string()
    } else if framework.starts_with("Next.js") && script && path.starts_with("app/") {
        stem.strip_prefix("app")?.strip_suffix("/page")?.to_string()
    } else if framework.starts_with("Next.js") && matches!(extension, "tsx" | "jsx" | "js")
        || framework.starts_with("Nuxt") && extension == "vue"
    {
        let page = stem
            .strip_prefix("app/")
            .unwrap_or(stem)
            .strip_prefix("pages/")?;
        if page.starts_with("api/") || page.starts_with('_') || page == "404" || page == "500" {
            return None;
        }
        format!("/{page}")
            .strip_suffix("/index")
            .map_or(format!("/{page}"), String::from)
    } else {
        return None;
    };
    let mut parts = Vec::new();
    for part in place.split('/').filter(|part| !part.is_empty()) {
        // `(shop)` gliedert nur die Ordner. `@modal` und `(.)foto` zeigen etwas in einer anderen Seite.
        if part.starts_with('@') || part.starts_with("(.") {
            return None;
        }
        if part.starts_with('(') && part.ends_with(')') {
            continue;
        }
        parts.push(re!(r"\[+(?:\.\.\.)?(\w+)(?:=\w+)?\]+").replace_all(part, "{$1}"));
    }
    Some(format!("/{}", parts.join("/")))
}

/// Vollständige Pfade aus React Router und Vue Router. Relative Pfade hängen vom umgebenden
/// Eintrag ab und bleiben deshalb weg.
pub fn from_routers(files: &[File]) -> Vec<Page> {
    let element = re!(r#"<Route\b[^<>]*?\bpath=\{?["'](/[^"'\s]*)["']"#);
    let object = re!(
        r#"\bpath:\s*["'](/[^"'\s]*)["']\s*,[^{}]*?\b(?:element|component|Component|lazy)\b\s*[:(,}]"#
    );
    let mut pages = Vec::new();
    for file in files {
        for pattern in [element, object] {
            for found in pattern.captures_iter(&file.text.code) {
                if !found[1].contains('*') {
                    pages.push((route("", &found[1]), file.path.to_string()));
                }
            }
        }
    }
    pages
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{Masked, Syntax};

    #[test]
    fn reads_addresses_from_folders() {
        for (path, framework, expected) in [
            ("src/routes/+page.svelte", "SvelteKit 2", Some("/")),
            (
                "src/routes/(app)/orders/[id=int]/+page.svelte",
                "SvelteKit 2",
                Some("/orders/{id}"),
            ),
            ("src/routes/orders/+layout.svelte", "SvelteKit 2", None),
            ("app/page.tsx", "Next.js 16", Some("/")),
            (
                "src/app/docs/[...slug]/page.tsx",
                "Next.js 16",
                Some("/docs/{slug}"),
            ),
            ("app/@modal/login/page.tsx", "Next.js 16", None),
            ("app/api/orders/route.ts", "Next.js 16", None),
            ("pages/orders/index.tsx", "Next.js 16", Some("/orders")),
            ("pages/index.tsx", "Next.js 16", Some("/")),
            ("pages/api/orders.ts", "Next.js 16", None),
            ("pages/_app.tsx", "Next.js 16", None),
            ("app/pages/users/[id].vue", "Nuxt 4", Some("/users/{id}")),
            ("src/pages/Orders.tsx", "React 19", None),
        ] {
            assert_eq!(from_path(path, framework).as_deref(), expected, "{path}");
        }
    }

    #[test]
    fn reads_routers() {
        let code = r#"
            <Route path="/" element={<Home />} />
            <Route path="/orders/:id" element={<Order />} />
            <Route path="details" element={<Details />} />
            <Route path="*" element={<NotFound />} />
            // <Route path="/old" element={<Old />} />
            const routes = [{ path: '/users', component: Users }, { path: '/api/x', method: 'GET' }];
        "#;
        let files = [File {
            path: "src/App.tsx",
            text: Masked::new(code, Syntax::CLike),
        }];
        let found: Vec<_> = from_routers(&files)
            .into_iter()
            .map(|(page, _)| page)
            .collect();
        assert_eq!(found, ["/", "/orders/{id}", "/users"]);
    }
}
