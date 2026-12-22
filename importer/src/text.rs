//! Hilfen, um Quelltext ohne vollständigen Parser verlässlich zu durchsuchen.

use regex::Regex;
use std::ops::Range;
use std::sync::OnceLock;

/// Regulärer Ausdruck, der nur einmal übersetzt wird.
macro_rules! re {
    ($pattern:expr) => {{
        static RE: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new($pattern).expect("gültiger Ausdruck"));
        &*RE
    }};
}
pub(crate) use re;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Syntax {
    /// Java, C#, JavaScript, TypeScript, Go
    CLike,
    Php,
    Python,
    Rust,
    Sql,
}

/// Öffnende Klammer und die zugehörige schließende, falls es sie gibt.
type Pair = (usize, Option<usize>);

/// Quelltext in zwei Fassungen mit gleichen Byte-Positionen wie das Original.
pub struct Masked<'a> {
    pub original: &'a str,
    /// Kommentare sind durch Leerzeichen ersetzt.
    pub code: String,
    /// Kommentare und Inhalte von Zeichenketten sind durch Leerzeichen ersetzt.
    pub skeleton: String,
    /// Klammerpaare je Klammerart, erst bei Bedarf gesucht.
    pairs: [OnceLock<Vec<Pair>>; 3],
}

impl<'a> Masked<'a> {
    pub fn new(original: &'a str, syntax: Syntax) -> Self {
        let bytes = original.as_bytes();
        let mut code = bytes.to_vec();
        let mut skeleton = bytes.to_vec();
        let mut i = 0;
        while i < bytes.len() {
            let rest = &bytes[i..];
            if let Some(len) = comment(rest, syntax) {
                blank(&mut code[i..i + len]);
                blank(&mut skeleton[i..i + len]);
                i += len;
            } else if let Some((open, len, close)) = string(rest, syntax) {
                blank(&mut skeleton[i + open..i + len - close]);
                i += len;
            } else {
                i += 1;
            }
        }
        let text = |bytes| String::from_utf8(bytes).expect("nur ganze Zeichen ersetzt");
        Self {
            original,
            code: text(code),
            skeleton: text(skeleton),
            pairs: Default::default(),
        }
    }

    /// Inhalt der Klammer, die an oder nach `from` als erste öffnet, ohne die Klammern.
    pub fn block(&self, from: usize, open: u8, close: u8) -> Option<Range<usize>> {
        let kind = b"{([".iter().position(|kind| *kind == open)?;
        let pairs = self.pairs[kind].get_or_init(|| pairs(self.skeleton.as_bytes(), open, close));
        let (start, end) = *pairs.get(pairs.partition_point(|(start, _)| *start < from))?;
        Some(start + 1..end?)
    }

    /// Zerlegt einen Klassenrumpf in seine Anweisungen auf oberster Ebene.
    /// Der Inhalt verschachtelter Blöcke gehört zur jeweiligen Anweisung.
    pub fn members(&self, body: Range<usize>) -> Vec<Range<usize>> {
        let bytes = self.skeleton.as_bytes();
        let (mut depth, mut start, mut members) = (0usize, body.start, Vec::new());
        for i in body.clone() {
            match bytes[i] {
                b'{' | b'(' | b'[' => depth += 1,
                b'}' | b')' | b']' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 && bytes[i] == b'}' {
                        members.push(start..i + 1);
                        start = i + 1;
                    }
                }
                b';' if depth == 0 => {
                    members.push(start..i);
                    start = i + 1;
                }
                _ => {}
            }
        }
        members
    }

    /// Text der Zeichenketten in einem Bereich, ohne Anführungszeichen.
    pub fn strings(&self, range: Range<usize>) -> Vec<&str> {
        let mut out = Vec::new();
        let skeleton = self.skeleton[range.clone()].as_bytes();
        let mut i = 0;
        while i < skeleton.len() {
            if matches!(skeleton[i], b'"' | b'\'' | b'`') {
                let Some(len) = skeleton[i + 1..].iter().position(|b| *b == skeleton[i]) else {
                    break;
                };
                out.push(&self.code[range.start + i + 1..range.start + i + 1 + len]);
                i += len + 2;
            } else {
                i += 1;
            }
        }
        out
    }

    /// Kommentar direkt über einer Stelle. Zeilen mit Annotationen dazwischen zählen nicht.
    pub fn doc_before(&self, position: usize) -> Option<String> {
        let line_start = self.original[..position].rfind('\n').map_or(0, |i| i + 1);
        let mut lines = Vec::new();
        let mut in_block = false;
        for line in self.original[..line_start].lines().rev() {
            let line = line.trim();
            if in_block || line.ends_with("*/") {
                in_block = !line.starts_with("/*");
            } else if !line.starts_with("//") {
                if lines.is_empty()
                    && (line.starts_with('@') || line.starts_with('[') || line.starts_with("#["))
                {
                    continue;
                }
                break;
            }
            let line = line
                .trim_start_matches(['/', '*', '!'])
                .trim_end_matches("*/")
                .trim();
            if !line.starts_with('@') {
                lines.push(line);
            }
        }
        lines.reverse();
        let text = re!(r"<[^>]*>|\{@\w+\s+|\}")
            .replace_all(&lines.join(" "), " ")
            .into_owned();
        summary(&text)
    }
}

/// Alle öffnenden Klammern in ihrer Reihenfolge mit der zugehörigen schließenden. Ein einziger
/// Durchlauf, damit eine Datei voller offener Klammern den Import nicht aufhält.
fn pairs(bytes: &[u8], open: u8, close: u8) -> Vec<Pair> {
    let (mut pairs, mut waiting) = (Vec::new(), Vec::new());
    for (i, byte) in bytes.iter().enumerate() {
        if *byte == open {
            waiting.push(pairs.len());
            pairs.push((i, None));
        } else if *byte == close
            && let Some(index) = waiting.pop()
        {
            pairs[index].1 = Some(i);
        }
    }
    pairs
}

/// Mehr als jeder von Menschen geschriebene Code. Darüber dauert die Auswertung unverhältnismäßig lange.
const MAX_NESTING: usize = 200;

pub fn is_too_nested(text: &str) -> bool {
    let mut depth = 0usize;
    text.bytes().any(|byte| {
        match byte {
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
        depth > MAX_NESTING
    })
}

fn blank(bytes: &mut [u8]) {
    for byte in bytes {
        if *byte != b'\n' {
            *byte = b' ';
        }
    }
}

fn until(rest: &[u8], from: usize, end: &[u8]) -> usize {
    rest.get(from..)
        .and_then(|tail| tail.windows(end.len()).position(|window| window == end))
        .map_or(rest.len(), |i| from + i + end.len())
}

fn line_end(rest: &[u8]) -> usize {
    rest.iter().position(|b| *b == b'\n').unwrap_or(rest.len())
}

fn comment(rest: &[u8], syntax: Syntax) -> Option<usize> {
    let slashes = !matches!(syntax, Syntax::Python | Syntax::Sql);
    let hash = syntax == Syntax::Python || (syntax == Syntax::Php && !rest.starts_with(b"#["));
    if (slashes && rest.starts_with(b"//"))
        || (hash && rest[0] == b'#')
        || (syntax == Syntax::Sql && rest.starts_with(b"--"))
    {
        Some(line_end(rest))
    } else if syntax != Syntax::Python && rest.starts_with(b"/*") {
        Some(until(rest, 2, b"*/"))
    } else {
        None
    }
}

/// Länge des öffnenden Zeichens, der ganzen Zeichenkette und des schließenden Zeichens.
fn string(rest: &[u8], syntax: Syntax) -> Option<(usize, usize, usize)> {
    let quote = rest[0];
    if !matches!(quote, b'"' | b'\'' | b'`') || (quote == b'`' && syntax != Syntax::CLike) {
        return None;
    }
    if matches!(syntax, Syntax::CLike | Syntax::Python) && rest.starts_with(&[quote; 3]) {
        let len = until(rest, 3, &[quote; 3]);
        return Some((3, len, if len >= 6 { 3 } else { 0 }));
    }
    if syntax == Syntax::Rust && quote == b'\'' {
        // `'a` ist eine Lebensdauer, nur `'a'` und `'\n'` sind Zeichen.
        let len = if rest.get(1) == Some(&b'\\') { 4 } else { 3 };
        return (rest.get(len - 1) == Some(&b'\'')).then_some((1, len, 1));
    }
    let multiline = quote == b'`' || matches!(syntax, Syntax::Php | Syntax::Rust | Syntax::Sql);
    let mut i = 1;
    while i < rest.len() {
        match rest[i] {
            b'\\' if syntax != Syntax::Sql => i += 1,
            // Ein vergessenes Anführungszeichen soll nicht den Rest der Datei verschlucken.
            b'\n' if !multiline => return Some((1, i, 0)),
            byte if byte == quote => return Some((1, i + 1, 1)),
            _ => {}
        }
        i += 1;
    }
    Some((1, rest.len(), 0))
}

/// Kürzt Fließtext auf höchstens rund 300 Zeichen, möglichst an einem Satzende.
pub fn summary(text: &str) -> Option<String> {
    const MAX: usize = 300;
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return None;
    }
    if text.chars().count() <= MAX {
        return Some(text);
    }
    let end = text.char_indices().nth(MAX).map_or(text.len(), |(i, _)| i);
    let cut = &text[..end];
    Some(match cut.rfind(". ") {
        Some(i) if i > 60 => cut[..=i].to_string(),
        _ => format!("{} …", cut.rsplit_once(' ').map_or(cut, |(head, _)| head)),
    })
}

/// Erster Absatz mit Fließtext aus einer README, ohne Überschriften, Bilder und Tabellen.
pub fn first_paragraph(markdown: &str) -> Option<String> {
    let mut lines: Vec<&str> = Vec::new();
    let mut fenced = false;
    for line in markdown.lines().map(str::trim) {
        if line.starts_with("```") {
            fenced = !fenced;
        }
        let is_text = !fenced
            && !line.is_empty()
            && ![
                "#", "<", "|", "!", "[!", "[![", "```", "---", "===", "- ", "* ", "> [!",
            ]
            .iter()
            .any(|prefix| line.starts_with(prefix));
        if is_text {
            lines.push(line);
        } else if lines.iter().map(|line| line.len()).sum::<usize>() >= 20 {
            break;
        } else {
            lines.clear();
        }
    }
    let text = lines.join(" ");
    let text = re!(r"!?\[([^\]]*)\]\([^)]*\)").replace_all(&text, "$1");
    let text = re!(r"\*\*|__|^>\s*").replace_all(&text, "");
    summary(&text)
}

/// Erste Fanggruppe als eigener Text.
pub fn capture(re: &Regex, text: &str) -> Option<String> {
    re.captures(text)?.get(1).map(|m| m.as_str().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_comments_and_strings() {
        let masked = Masked::new("a(\"x // y\"); // ü 'z\nb('}');", Syntax::CLike);
        assert_eq!(masked.code.len(), masked.original.len());
        assert!(masked.code.contains("x // y") && !masked.code.contains('z'));
        assert!(!masked.skeleton.contains('}'));
        assert_eq!(masked.strings(0..masked.code.len()), ["x // y", "}"]);
    }

    #[test]
    fn keeps_php_attributes_and_rust_lifetimes() {
        let php = Masked::new("#[Route('/x')]\n# weg", Syntax::Php);
        assert!(php.code.contains("Route('/x')") && !php.code.contains("weg"));
        let rust = Masked::new("fn a<'a>(x: &'a str) { b('}') }", Syntax::Rust);
        assert!(rust.skeleton.contains("&'a str"));
        assert_eq!(rust.block(0, b'{', b'}').map(|r| r.len()), Some(8));
    }

    #[test]
    fn survives_unterminated_input() {
        for text in ["\"", "'''", "/*", "\"\"\"a", "`ü", "'\\", "a {"] {
            for syntax in [
                Syntax::CLike,
                Syntax::Php,
                Syntax::Python,
                Syntax::Rust,
                Syntax::Sql,
            ] {
                Masked::new(text, syntax).block(0, b'{', b'}');
            }
        }
    }

    #[test]
    fn finds_blocks_and_ignores_open_ones() {
        let masked = Masked::new(") f(a(b)) {x} (", Syntax::CLike);
        assert_eq!(masked.block(0, b'(', b')'), Some(4..8));
        assert_eq!(masked.block(4, b'(', b')'), Some(6..7));
        assert_eq!(masked.block(4, b'{', b'}'), Some(11..12));
        assert_eq!(masked.block(9, b'(', b')'), None);
        assert_eq!(masked.block(0, b'[', b']'), None);
    }

    #[test]
    fn recognizes_absurd_nesting() {
        assert!(is_too_nested(&"class A{".repeat(1000)));
        assert!(!is_too_nested(&"class A{}".repeat(1000)));
    }

    #[test]
    fn finds_first_paragraph() {
        let readme = "# Titel\n\n![logo](x.png)\n\nSoftware für [Kontrolleure](https://x.y),\ndie Bäume verwaltet.\n\nMehr.";
        assert_eq!(
            first_paragraph(readme).as_deref(),
            Some("Software für Kontrolleure, die Bäume verwaltet.")
        );
        assert_eq!(first_paragraph("# Nur Titel"), None);
    }
}
