//! Liest die auswertbaren Dateien eines Repositories in den Speicher.

use crate::commands::is_mark;
use crate::design::Repository;
use flate2::read::GzDecoder;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read};
use std::path::Path;

/// Obergrenzen, damit ein fremdes Repository den Server nicht überlastet.
#[derive(Debug, Clone)]
pub struct Limits {
    /// Größe des Archivs nach dem Entpacken, einschließlich übersprungener Dateien.
    pub unpacked_bytes: u64,
    pub entries: usize,
    /// Größere Dateien werden übersprungen, sie sind fast immer erzeugt.
    pub file_bytes: u64,
    /// Summe aller Dateien, die im Speicher bleiben.
    pub kept_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            unpacked_bytes: 1 << 30,
            entries: 100_000,
            file_bytes: 1 << 20,
            kept_bytes: 64 << 20,
        }
    }
}

#[derive(Debug, Default)]
pub struct Repo {
    pub name: String,
    pub repository: Option<Repository>,
    /// Pfad relativ zur Wurzel, mit `/` getrennt.
    pub files: BTreeMap<String, String>,
    /// Pfade von Dateien, deren Inhalt nicht zählt, etwa Lock-Dateien.
    pub marks: BTreeSet<String>,
    pub warnings: Vec<String>,
}

impl Repo {
    /// Für Tests und für Quellen, die schon im Speicher liegen.
    pub fn from_files<'a>(name: &str, files: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let files: Vec<_> = files.into_iter().collect();
        Self {
            name: name.into(),
            marks: files
                .iter()
                .filter(|(path, _)| is_mark(path))
                .map(|(path, _)| path.to_string())
                .collect(),
            files: files
                .into_iter()
                .filter(|(path, _)| is_relevant(path))
                .map(|(path, text)| (path.to_string(), text.to_string()))
                .collect(),
            ..Self::default()
        }
    }

    /// Liest ein `.tar.gz`, wie GitHub es liefert: Alles liegt in einem Wurzelordner.
    pub fn from_tar_gz(name: &str, archive: impl Read, limits: &Limits) -> io::Result<Self> {
        let mut repo = Self {
            name: name.into(),
            ..Self::default()
        };
        // Ein Byte mehr als erlaubt, damit sich „zu groß“ von „genau passend“ unterscheidet.
        let unpacked = GzDecoder::new(archive).take(limits.unpacked_bytes + 1);
        let mut tar = tar::Archive::new(Counted {
            inner: unpacked,
            left: limits.unpacked_bytes,
        });
        let mut collector = Collector::new(limits);
        for entry in tar.entries()? {
            let mut entry = entry?;
            collector.count()?;
            // Verknüpfungen und Sonderdateien bleiben außen vor.
            if !entry.header().entry_type().is_file() {
                continue;
            }
            let path = String::from_utf8_lossy(&entry.path_bytes()).into_owned();
            let Some((_, path)) = path.split_once('/') else {
                continue;
            };
            let (path, size) = (path.to_string(), entry.size());
            collector.add(&mut repo, path, size, &mut entry)?;
        }
        collector.finish(&mut repo);
        Ok(repo)
    }

    /// Liest einen lokalen Ordner, zum Ausprobieren ohne GitHub.
    pub fn from_dir(root: &Path, limits: &Limits) -> io::Result<Self> {
        let name = root.canonicalize()?;
        let name = name.file_name().unwrap_or_default().to_string_lossy();
        let mut repo = Self {
            name: name.into_owned(),
            ..Self::default()
        };
        let mut collector = Collector::new(limits);
        let mut pending = vec![(root.to_path_buf(), String::new())];
        while let Some((dir, prefix)) = pending.pop() {
            for entry in std::fs::read_dir(dir)? {
                let entry = entry?;
                collector.count()?;
                let path = format!("{prefix}{}", entry.file_name().to_string_lossy());
                let kind = entry.file_type()?;
                if kind.is_dir() {
                    if !is_skipped_dir(&entry.file_name().to_string_lossy()) {
                        pending.push((entry.path(), format!("{path}/")));
                    }
                } else if kind.is_file() && is_mark(&path) {
                    repo.marks.insert(path);
                } else if kind.is_file() && is_relevant(&path) {
                    let mut file = std::fs::File::open(entry.path())?;
                    let size = file.metadata()?.len();
                    collector.add(&mut repo, path, size, &mut file)?;
                }
            }
        }
        collector.finish(&mut repo);
        Ok(repo)
    }

    pub fn get(&self, path: &str) -> Option<&str> {
        self.files.get(path).map(String::as_str)
    }
}

struct Collector<'a> {
    limits: &'a Limits,
    entries: usize,
    kept: u64,
    too_large: Vec<String>,
}

impl<'a> Collector<'a> {
    fn new(limits: &'a Limits) -> Self {
        Self {
            limits,
            entries: 0,
            kept: 0,
            too_large: Vec::new(),
        }
    }

    fn count(&mut self) -> io::Result<()> {
        self.entries += 1;
        if self.entries > self.limits.entries {
            return Err(too_large("Das Repository hat zu viele Dateien."));
        }
        Ok(())
    }

    fn add(
        &mut self,
        repo: &mut Repo,
        path: String,
        size: u64,
        content: &mut impl Read,
    ) -> io::Result<()> {
        if is_mark(&path) {
            repo.marks.insert(path);
            return Ok(());
        }
        if !is_relevant(&path) {
            return Ok(());
        }
        if size > self.limits.file_bytes {
            self.too_large.push(path);
            return Ok(());
        }
        self.kept += size;
        if self.kept > self.limits.kept_bytes {
            return Err(too_large("Das Repository enthält zu viel Quellcode."));
        }
        let mut bytes = Vec::with_capacity(size as usize);
        content.take(size).read_to_end(&mut bytes)?;
        repo.files.insert(path, decode(&bytes));
        Ok(())
    }

    fn finish(self, repo: &mut Repo) {
        if !self.too_large.is_empty() {
            repo.warnings.push(format!(
                "Zu große Dateien wurden übersprungen: {}.",
                self.too_large.join(", ")
            ));
        }
    }
}

/// Ältere PowerShell-Versionen schreiben Textdateien als UTF-16.
fn decode(bytes: &[u8]) -> String {
    let wide = |unit: fn([u8; 2]) -> u16| {
        let (units, _) = bytes[2..].as_chunks::<2>();
        String::from_utf16_lossy(&units.iter().map(|pair| unit(*pair)).collect::<Vec<_>>())
    };
    let text = match bytes {
        [0xff, 0xfe, ..] => wide(u16::from_le_bytes),
        [0xfe, 0xff, ..] => wide(u16::from_be_bytes),
        _ => {
            let text = String::from_utf8_lossy(bytes);
            text.strip_prefix('\u{feff}').unwrap_or(&text).to_string()
        }
    };
    // Postgres kann dieses Zeichen nicht speichern.
    text.replace('\0', "")
}

/// Bricht ab, sobald das entpackte Archiv die Grenze überschreitet.
struct Counted<R> {
    inner: R,
    left: u64,
}

impl<R: Read> Read for Counted<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)? as u64;
        self.left = self
            .left
            .checked_sub(n)
            .ok_or_else(|| too_large("Das Repository ist entpackt zu groß."))?;
        Ok(n as usize)
    }
}

fn too_large(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::FileTooLarge, message)
}

fn is_skipped_dir(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        ".git"
            | "node_modules"
            | "vendor"
            | "dist"
            | "build"
            | "target"
            | "bin"
            | "obj"
            | "out"
            | ".next"
            | ".svelte-kit"
            | ".venv"
            | "venv"
            | "__pycache__"
            | "coverage"
            | "test"
            | "tests"
            | "__tests__"
            | "__mocks__"
            | "spec"
            | "e2e"
            | "fixtures"
    ) || name.to_ascii_lowercase().ends_with(".tests")
}

/// Wählt Dateien nach Namen aus. `.env`-Dateien gehören bewusst nicht dazu,
/// weil sie Zugangsdaten enthalten können.
fn is_relevant(path: &str) -> bool {
    let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
    if dir.split('/').any(is_skipped_dir) {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "package-lock.json" | "composer.lock" | "angular.json" | "tsconfig.json"
    ) || [".test.", ".spec.", ".min.", ".designer.cs", ".d.ts"]
        .iter()
        .any(|part| lower.contains(part))
    {
        return false;
    }
    let by_name = matches!(
        lower.as_str(),
        "package.json"
            | "composer.json"
            | "pom.xml"
            | "build.gradle"
            | "build.gradle.kts"
            | "cargo.toml"
            | "pyproject.toml"
            | "go.mod"
            | "dockerfile"
            | "procfile"
            | "railway.json"
            | "railway.toml"
            | "nixpacks.toml"
            | "readme.md"
            | "docker-compose.yml"
            | "docker-compose.yaml"
            | "compose.yml"
            | "compose.yaml"
    ) || (lower.starts_with("requirements") && lower.ends_with(".txt"));
    let extension = lower.rsplit_once('.').map_or("", |(_, ext)| ext);
    by_name
        || matches!(
            extension,
            "cs" | "csproj"
                | "java"
                | "py"
                | "js"
                | "jsx"
                | "mjs"
                | "cjs"
                | "ts"
                | "tsx"
                | "mts"
                | "vue"
                | "svelte"
                | "php"
                | "rs"
                | "go"
                | "sql"
                | "prisma"
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::GzEncoder};

    fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut tar = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
        for (path, content) in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(content.len() as u64);
            header.set_mode(0o644);
            tar.append_data(&mut header, path, *content).unwrap();
        }
        let mut link = tar::Header::new_gnu();
        link.set_entry_type(tar::EntryType::Symlink);
        link.set_size(0);
        tar.append_link(&mut link, "root/link.py", "/etc/passwd")
            .unwrap();
        tar.into_inner().unwrap().finish().unwrap()
    }

    #[test]
    fn keeps_only_relevant_files() {
        let data = archive(&[
            ("root/app/main.py", b"x = 1"),
            ("root/.env", b"SECRET=1"),
            ("root/node_modules/a/index.js", b"1"),
            ("root/tests/test_main.py", b"1"),
            ("root/logo.png", b"1"),
        ]);
        let repo = Repo::from_tar_gz("demo", &data[..], &Limits::default()).unwrap();
        assert_eq!(repo.files.keys().collect::<Vec<_>>(), ["app/main.py"]);
    }

    #[test]
    fn reads_every_encoding_as_text() {
        let wide = |mark: [u8; 2], unit: fn(u16) -> [u8; 2]| {
            let units = "# Grüße".encode_utf16().flat_map(unit);
            mark.into_iter().chain(units).collect::<Vec<_>>()
        };
        assert_eq!(decode(&wide([0xff, 0xfe], u16::to_le_bytes)), "# Grüße");
        assert_eq!(decode(&wide([0xfe, 0xff], u16::to_be_bytes)), "# Grüße");
        assert_eq!(decode("\u{feff}# Grüße\0".as_bytes()), "# Grüße");
        assert_eq!(decode(b""), "");
    }

    #[test]
    fn stops_at_limits() {
        let zeros = vec![0; 4 << 20];
        let data = archive(&[("root/bomb.bin", &zeros)]);
        let limits = Limits {
            unpacked_bytes: 1 << 20,
            ..Limits::default()
        };
        let error = Repo::from_tar_gz("demo", &data[..], &limits).unwrap_err();
        assert!(error.to_string().contains("zu groß"), "{error}");

        let limits = Limits {
            entries: 1,
            ..Limits::default()
        };
        assert!(Repo::from_tar_gz("demo", &data[..], &limits).is_err());
    }

    #[test]
    fn reports_skipped_large_files() {
        let data = archive(&[("root/big.ts", &[b'a'; 200])]);
        let limits = Limits {
            file_bytes: 100,
            ..Limits::default()
        };
        let repo = Repo::from_tar_gz("demo", &data[..], &limits).unwrap();
        assert!(repo.files.is_empty());
        assert!(repo.warnings[0].contains("big.ts"));
    }
}
