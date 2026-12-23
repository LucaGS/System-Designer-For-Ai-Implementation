//! Starts Claude Code on GitHub. The workflow is in web/src/lib/github.ts, see docs/umsetzung.md.

use std::time::Duration;

use axum::{
    Extension, Json,
    extract::{Path, Query, State},
};
use importer::github::RepoRef;
use reqwest::{Client, Method, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    AppState,
    auth::User,
    error::ApiError,
    sharing::{self, Access},
};

pub const DEFAULT_URL: &str = "https://api.github.com";
/// `BUILD_WORKFLOW` in web/src/lib/github.ts. The app never starts any other workflow.
const WORKFLOW: &str = "claude-umsetzung.yml";
const TIMEOUT: Duration = Duration::from_secs(20);

const NO_ACCESS: &str = "Die App hat keinen Zugriff auf dieses Repository. Wähle es im Token für GITHUB_ACTIONS_TOKEN aus und gib ihm bei „Actions“ Schreibrechte.";

/// Access to GitHub Actions. Missing without a token.
#[derive(Clone)]
pub struct Actions {
    client: Client,
    token: String,
    base_url: String,
}

#[derive(Deserialize)]
pub struct Target {
    /// `https://github.com/owner/name`
    repository: String,
}

/// `Run` in web/src/lib/api.ts
#[derive(Deserialize, Serialize)]
pub struct Run {
    id: i64,
    #[serde(rename(deserialize = "html_url"))]
    url: String,
    /// `completed` when it has ended, anything else before.
    status: String,
    /// For example `success` or `failure`.
    conclusion: Option<String>,
}

#[derive(Deserialize)]
struct Runs {
    workflow_runs: Vec<Run>,
}

#[derive(Deserialize)]
struct Repository {
    default_branch: String,
}

#[derive(Deserialize)]
struct Started {
    workflow_run_id: i64,
    html_url: String,
}

/// The latest run, or none if there never was one.
pub async fn read(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
    Query(target): Query<Target>,
) -> Result<Json<Option<Run>>, ApiError> {
    let actions = allowed(&state, &user, id).await?;
    let repository = RepoRef::parse(&target.repository).map_err(ApiError::Import)?;
    Ok(Json(actions.latest(&repository).await?.flatten()))
}

/// Starts the next task. While a run is not over, this returns that one and starts nothing.
pub async fn start(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
    Json(target): Json<Target>,
) -> Result<Json<Run>, ApiError> {
    let actions = allowed(&state, &user, id).await?;
    let repository = RepoRef::parse(&target.repository).map_err(ApiError::Import)?;
    // Claude Code gets nothing else, so the run would be in vain.
    let own: bool = sqlx::query_scalar(
        "select exists (select 1 from releases where design_id = $1 and released_by = $2)",
    )
    .bind(id)
    .bind(user.id)
    .fetch_one(&state.pool)
    .await?;
    if !own {
        return Err(ApiError::NothingReleased);
    }
    Ok(Json(actions.start(&repository).await?))
}

/// The token belongs to whoever runs the app, so only administrators may use it.
async fn allowed<'a>(
    state: &'a AppState,
    user: &User,
    design_id: Uuid,
) -> Result<&'a Actions, ApiError> {
    sharing::require(state, user, design_id, Access::Editor).await?;
    if !user.is_admin {
        return Err(ApiError::Forbidden);
    }
    state.actions.as_ref().ok_or(ApiError::NotFound)
}

impl Actions {
    pub fn new(token: String, base_url: String) -> anyhow::Result<Self> {
        let client = Client::builder()
            .timeout(TIMEOUT)
            .user_agent("system-designer")
            .build()?;
        Ok(Self {
            client,
            token,
            base_url,
        })
    }

    /// The outer `None` means that the repository does not have the workflow.
    async fn latest(&self, repository: &RepoRef) -> Result<Option<Option<Run>>, ApiError> {
        let path = format!("/actions/workflows/{WORKFLOW}/runs?per_page=1");
        let runs: Option<Runs> = self.get(repository, &path).await?;
        Ok(runs.map(|runs| runs.workflow_runs.into_iter().next()))
    }

    async fn start(&self, repository: &RepoRef) -> Result<Run, ApiError> {
        let Repository { default_branch } = self
            .get(repository, "")
            .await?
            .ok_or(ApiError::Github(NO_ACCESS))?;
        let latest = self.latest(repository).await?.ok_or(ApiError::Github(
            "Der Ablauf fehlt im Repository. Richte ihn mit den Schritten unter „Auf GitHub umsetzen lassen“ ein und merge ihn auf den Standard-Branch.",
        ))?;
        if let Some(run) = latest
            && run.status != "completed"
        {
            return Ok(run);
        }
        let path = format!("/actions/workflows/{WORKFLOW}/dispatches");
        let body = json!({ "ref": default_branch, "return_run_details": true });
        let (status, answer) = self
            .send(Method::POST, repository, &path, Some(body))
            .await?;
        match status {
            StatusCode::OK => {}
            StatusCode::NOT_FOUND => return Err(ApiError::Github(NO_ACCESS)),
            _ => {
                return Err(ApiError::Github(
                    "GitHub hat den Start abgelehnt. Prüfe unter „Actions“ im Repository, ob der Ablauf eingeschaltet ist.",
                ));
            }
        }
        let started: Started = read_answer(answer)?;
        Ok(Run {
            id: started.workflow_run_id,
            url: started.html_url,
            status: "queued".into(),
            conclusion: None,
        })
    }

    /// Returns nothing if GitHub does not find it.
    async fn get<T: for<'de> Deserialize<'de>>(
        &self,
        repository: &RepoRef,
        path: &str,
    ) -> Result<Option<T>, ApiError> {
        let (status, answer) = self.send(Method::GET, repository, path, None).await?;
        match status {
            StatusCode::NOT_FOUND => Ok(None),
            StatusCode::OK => read_answer(answer).map(Some),
            _ => Err(unusable()),
        }
    }

    async fn send(
        &self,
        method: Method,
        repository: &RepoRef,
        path: &str,
        body: Option<Value>,
    ) -> Result<(StatusCode, Value), ApiError> {
        let RepoRef { owner, name, .. } = repository;
        let url = format!("{}/repos/{owner}/{name}{path}", self.base_url);
        let mut request = self
            .client
            .request(method, url)
            .bearer_auth(&self.token)
            .header("accept", "application/vnd.github+json")
            .header("x-github-api-version", "2022-11-28");
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request.send().await.map_err(|error| {
            tracing::error!(%error, "GitHub is not reachable");
            ApiError::Github("GitHub ist gerade nicht erreichbar. Versuche es gleich noch einmal.")
        })?;
        let status = response.status();
        let answer: Value = response.json().await.unwrap_or_default();
        if !status.is_success() && status != StatusCode::NOT_FOUND {
            tracing::error!(%status, %answer, "GitHub request failed");
        }
        match status {
            StatusCode::UNAUTHORIZED => Err(ApiError::Github(
                "GitHub lehnt das Token ab. Prüfe, ob GITHUB_ACTIONS_TOKEN stimmt oder abgelaufen ist.",
            )),
            StatusCode::FORBIDDEN => Err(ApiError::Github(NO_ACCESS)),
            StatusCode::TOO_MANY_REQUESTS => Err(ApiError::Github(
                "Das Anfragelimit von GitHub ist erreicht. Versuche es später noch einmal.",
            )),
            status if status.is_server_error() => Err(unusable()),
            _ => Ok((status, answer)),
        }
    }
}

fn read_answer<T: for<'de> Deserialize<'de>>(answer: Value) -> Result<T, ApiError> {
    serde_json::from_value(answer).map_err(|error| {
        tracing::error!(%error, "unexpected answer from GitHub");
        unusable()
    })
}

fn unusable() -> ApiError {
    ApiError::Github("GitHub hat unerwartet geantwortet. Der Grund steht im Protokoll des Servers.")
}
