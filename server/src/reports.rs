//! Receives test reports and finds out which criteria they prove. See docs/umsetzung.md.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};

use axum::{
    Extension, Json,
    extract::{Multipart, State},
};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, PgConnection, types::Json as Jsonb};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    AppState,
    error::ApiError,
    sharing::{self, Access},
    tokens::Caller,
};

/// `AC-1.1` in the name of a test. Languages that allow no dots or dashes there write `ac_1_1`.
static CRITERION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:(?:^|[^A-Za-z0-9])[Aa][Cc]|[a-z]AC)[-_]?(\d+)[._-](\d+)").unwrap()
});
static REPOSITORY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\w.-]+/[\w.-]+$").unwrap());

const MAX_NAME: usize = 300;

/// The tests that name a criterion.
#[derive(Clone, Default, Deserialize, Serialize)]
pub struct Tests {
    pub passed: BTreeSet<String>,
    pub failed: BTreeSet<String>,
    pub skipped: BTreeSet<String>,
}

pub type Results = BTreeMap<String, Tests>;

#[derive(FromRow)]
pub struct Report {
    pub commit_hash: Option<String>,
    pub branch: Option<String>,
    pub repository: Option<String>,
    pub run_id: i64,
    pub results: Jsonb<Results>,
    pub received_at: OffsetDateTime,
    pub sent_by: Option<Uuid>,
}

/// Takes one or more JUnit files as `report`, which almost every test runner can write.
pub async fn receive(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    mut form: Multipart,
) -> Result<Json<Value>, ApiError> {
    let id = caller.design_id.ok_or(ApiError::Forbidden)?;
    sharing::require(&state, &caller.user, id, Access::Editor).await?;
    let invalid = |text: String| ApiError::InvalidReport(text);
    let mut results = Results::new();
    let mut count = 0;
    let (mut commit, mut branch, mut repository, mut run) = (None, None, None, None);
    while let Some(field) = (form.next_field().await).map_err(|error| invalid(error.body_text()))? {
        let name = field.name().unwrap_or_default().to_owned();
        let text = (field.text().await).map_err(|error| invalid(error.body_text()))?;
        match name.as_str() {
            "report" => count += read_junit(&text, &mut results).map_err(invalid)?,
            "commit" => commit = Some(text),
            "branch" => branch = Some(text),
            "repository" => repository = Some(text),
            "run" => run = text.parse::<i64>().ok(),
            _ => {}
        }
    }
    if count == 0 {
        return Err(invalid("Der Bericht enthält keine Tests.".into()));
    }
    let short = |text: Option<String>| {
        text.map(|text| text.trim().chars().take(MAX_NAME).collect::<String>())
            .filter(|text| !text.is_empty())
    };
    let criteria = results.len();
    let stored = sqlx::query(
        "insert into test_reports (design_id, commit_hash, branch, repository, run_id, results, sent_by)
         values ($1, $2, $3, $4, $5, $6, $7)
         on conflict (design_id) do update set
             commit_hash = excluded.commit_hash, branch = excluded.branch,
             repository = excluded.repository, run_id = excluded.run_id,
             results = excluded.results, sent_by = excluded.sent_by, received_at = now()
         where excluded.run_id >= test_reports.run_id",
    )
    .bind(id)
    .bind(short(commit))
    .bind(short(branch))
    .bind(repository.filter(|name| REPOSITORY.is_match(name)))
    .bind(run.unwrap_or_default())
    .bind(Jsonb(results))
    .bind(caller.user.id)
    .execute(&state.pool)
    .await?;
    Ok(Json(
        json!({ "tests": count, "criteria": criteria, "latest": stored.rows_affected() == 1 }),
    ))
}

/// Adds what a file says about each criterion and returns how many tests it has.
fn read_junit(text: &str, results: &mut Results) -> Result<usize, String> {
    let document = roxmltree::Document::parse(text.trim_start_matches('\u{feff}').trim())
        .map_err(|error| format!("Der Bericht ist kein JUnit-XML: {error}"))?;
    let mut count = 0;
    for test in document
        .descendants()
        .filter(|node| node.has_tag_name("testcase"))
    {
        count += 1;
        let name = test.attribute("name").unwrap_or_default();
        let full = format!("{} {name}", test.attribute("classname").unwrap_or_default());
        let has = |tag: &str| test.children().any(|child| child.has_tag_name(tag));
        for found in CRITERION.captures_iter(&full) {
            let tests = results
                .entry(format!("AC-{}.{}", &found[1], &found[2]))
                .or_default();
            let list = if has("failure") || has("error") {
                &mut tests.failed
            } else if has("skipped") {
                &mut tests.skipped
            } else {
                &mut tests.passed
            };
            list.insert(name.chars().take(MAX_NAME).collect());
        }
    }
    Ok(count)
}

pub async fn latest(db: &mut PgConnection, design_id: Uuid) -> Result<Option<Report>, sqlx::Error> {
    sqlx::query_as(
        "select commit_hash, branch, repository, run_id, results, received_at, sent_by
         from test_reports where design_id = $1",
    )
    .bind(design_id)
    .fetch_optional(db)
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn criteria_are_found_in_the_names_of_tests() {
        let xml = r#"<?xml version="1.0"?><testsuites><testsuite name="a">
            <testcase classname="links.test.ts" name="API > AC-1.1 saves"/>
            <testcase name="AC-1.10, AC-1.2 both"><failure message="x">y</failure></testcase>
            <testcase name="test_ac_1_1_order"><skipped/></testcase>
            <testcase name="testAC2_3Works"/>
            <testcase name="mac-1.5 is a price"/>
        </testsuite></testsuites>"#;
        let mut results = Results::new();
        assert_eq!(read_junit(xml, &mut results).unwrap(), 5);
        let found: Vec<_> = results.keys().map(String::as_str).collect();
        assert_eq!(found, ["AC-1.1", "AC-1.10", "AC-1.2", "AC-2.3"]);
        assert_eq!(results["AC-1.1"].passed.len(), 1);
        assert_eq!(results["AC-1.1"].skipped.len(), 1);
        assert_eq!(results["AC-1.2"].failed.len(), 1);
        assert!(read_junit("kein xml", &mut results).is_err());
    }
}
