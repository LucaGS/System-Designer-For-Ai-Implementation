//! Lädt ein Repository über die GitHub-API.

use crate::design::Repository;
use crate::source::{Limits, Repo};
use std::fmt;
use std::io::{self, Read};
use std::time::Duration;

const API: &str = "https://api.github.com";
/// Obergrenze für das gepackte Archiv.
const MAX_DOWNLOAD: u64 = 200 << 20;

/// Verweis auf ein Repository, z. B. aus einer eingefügten Adresse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoRef {
    pub owner: String,
    pub name: String,
    /// Branch, Tag oder Commit. Ohne Angabe gilt der Standard-Branch.
    pub revision: Option<String>,
}

#[derive(Debug)]
pub enum Error {
    InvalidUrl,
    /// GitHub unterscheidet nicht zwischen „gibt es nicht“ und „kein Zugriff“.
    NotFound,
    Unauthorized,
    RateLimited,
    Http(u16),
    Network(ureq::Error),
    Archive(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUrl => f.write_str(
                "Das ist keine GitHub-Adresse. Erwartet wird https://github.com/<besitzer>/<name>.",
            ),
            Self::NotFound => f.write_str(
                "Repository oder Branch nicht gefunden. Für ein privates Repository muss GITHUB_TOKEN ein Token mit Lesezugriff enthalten.",
            ),
            Self::Unauthorized => f.write_str("GitHub lehnt das Token ab."),
            Self::RateLimited => {
                f.write_str("Das Anfragelimit von GitHub ist erreicht oder der Zugriff ist gesperrt. Mit GITHUB_TOKEN ist das Limit höher.")
            }
            Self::Http(status) => write!(f, "GitHub antwortet mit Status {status}."),
            Self::Network(error) => write!(f, "GitHub ist nicht erreichbar: {error}"),
            Self::Archive(error) => write!(f, "Das Archiv lässt sich nicht lesen: {error}"),
        }
    }
}

impl std::error::Error for Error {}

impl RepoRef {
    /// Versteht `owner/name`, Web-Adressen mit und ohne `/tree/<branch>` und SSH-Adressen.
    ///
    /// Besitzer, Name und Revision landen in einer URL, deshalb sind nur die
    /// Zeichen erlaubt, die GitHub selbst zulässt.
    pub fn parse(input: &str) -> Result<Self, Error> {
        let input = input.trim();
        let rest = [
            "https://github.com/",
            "http://github.com/",
            "https://www.github.com/",
            "git@github.com:",
            "github.com/",
        ]
        .iter()
        .find_map(|prefix| input.strip_prefix(prefix))
        .unwrap_or(input);
        let rest = rest
            .split(['?', '#'])
            .next()
            .unwrap_or_default()
            .trim_end_matches('/');
        let mut parts = rest.splitn(3, '/');
        let owner = parts.next().unwrap_or_default();
        let name = parts.next().unwrap_or_default();
        let name = name.strip_suffix(".git").unwrap_or(name);
        let revision = match parts.next() {
            None => None,
            Some(tail) => Some(
                tail.strip_prefix("tree/")
                    .or_else(|| tail.strip_prefix("commit/"))
                    .ok_or(Error::InvalidUrl)?,
            ),
        };
        let reference = Self {
            owner: owner.into(),
            name: name.into(),
            revision: revision.map(Into::into),
        };
        reference
            .is_valid()
            .then_some(reference)
            .ok_or(Error::InvalidUrl)
    }

    fn is_valid(&self) -> bool {
        let plain = |text: &str, extra: &str| {
            !text.is_empty()
                && text
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || extra.contains(c))
        };
        plain(&self.owner, "-_")
            && plain(&self.name, "-_.")
            && !matches!(self.name.as_str(), "." | "..")
            && self.revision.as_deref().is_none_or(|revision| {
                plain(revision, "-_./") && !revision.contains("..") && !revision.starts_with('/')
            })
    }

    pub fn url(&self) -> String {
        format!("https://github.com/{}/{}", self.owner, self.name)
    }
}

/// Lädt den Stand als Archiv. Blockiert, im Server also in `spawn_blocking` aufrufen.
///
/// Das Token geht nur an `api.github.com`; ureq schickt es bei der Weiterleitung
/// zum Archiv nicht mit.
pub fn fetch(reference: &RepoRef, token: Option<&str>, limits: &Limits) -> Result<Repo, Error> {
    if !reference.is_valid() {
        return Err(Error::InvalidUrl);
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(120)))
        .https_only(true)
        .http_status_as_error(false)
        .user_agent("system-designer-importer")
        .build()
        .into();
    let base = format!("{API}/repos/{}/{}", reference.owner, reference.name);

    // Erst den Commit festlegen, damit Archiv und Herkunftsangabe zusammenpassen.
    let revision = reference.revision.as_deref().unwrap_or("HEAD");
    let mut commit = String::new();
    get(
        &agent,
        &format!("{base}/commits/{revision}"),
        "application/vnd.github.sha",
        token,
    )?
    .take(100)
    .read_to_string(&mut commit)
    .map_err(Error::Archive)?;
    if commit.len() < 40 || !commit.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(Error::NotFound);
    }

    let archive = get(
        &agent,
        &format!("{base}/tarball/{commit}"),
        "application/vnd.github+json",
        token,
    )?;
    let mut repo = Repo::from_tar_gz(&reference.name, archive.take(MAX_DOWNLOAD), limits)
        .map_err(Error::Archive)?;
    repo.repository = Some(Repository {
        url: reference.url(),
        commit,
    });
    Ok(repo)
}

fn get(
    agent: &ureq::Agent,
    url: &str,
    accept: &str,
    token: Option<&str>,
) -> Result<impl Read + use<>, Error> {
    let mut request = agent.get(url).header("Accept", accept);
    if let Some(token) = token {
        request = request.header("Authorization", format!("Bearer {token}"));
    }
    let response = request.call().map_err(Error::Network)?;
    match response.status().as_u16() {
        200 => Ok(response.into_body().into_reader()),
        // 422 kommt bei einer Revision, die es nicht gibt, 409 bei einem leeren Repository.
        404 | 409 | 422 => Err(Error::NotFound),
        401 => Err(Error::Unauthorized),
        403 | 429 => Err(Error::RateLimited),
        status => Err(Error::Http(status)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_addresses() {
        for input in [
            "octo/demo",
            "https://github.com/octo/demo",
            "https://github.com/octo/demo.git",
            "https://github.com/octo/demo/?tab=readme",
            "git@github.com:octo/demo.git",
            " github.com/octo/demo ",
        ] {
            let reference = RepoRef::parse(input).unwrap();
            assert_eq!(reference.url(), "https://github.com/octo/demo", "{input}");
            assert_eq!(reference.revision, None);
        }
        let reference = RepoRef::parse("https://github.com/octo/demo/tree/feature/x").unwrap();
        assert_eq!(reference.revision.as_deref(), Some("feature/x"));
        assert_eq!(RepoRef::parse("octo/demo-.").unwrap().name, "demo-.");
    }

    #[test]
    fn rejects_everything_else() {
        for input in [
            "",
            "demo",
            "https://gitlab.com/octo/demo",
            "https://github.com.evil.test/octo/demo",
            "octo/..",
            "octo/demo/tree/../../user",
            "octo/demo/pull/1",
            "octo/de mo",
            "octo/demo%2f..",
        ] {
            assert!(RepoRef::parse(input).is_err(), "{input}");
        }
    }
}
