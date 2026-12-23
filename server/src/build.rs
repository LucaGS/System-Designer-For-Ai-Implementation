//! Hands released tasks to Claude Code and keeps what it reports. See docs/umsetzung.md.

use std::collections::HashMap;

use axum::{
    Extension, Json,
    extract::{Path, State},
    http::StatusCode,
};
use rmcp::{
    ErrorData, RoleServer, ServerHandler,
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
        JsonObject, ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
    },
    service::RequestContext,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use sqlx::{FromRow, PgConnection, types::Json as Jsonb};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    AppState,
    auth::User,
    engine::Failure,
    error::ApiError,
    mcp::{caller, explain, tool},
    reports::{self, Tests},
    sharing::{self, Access},
    tokens::Caller,
};

const GUIDE: &str = include_str!("build_guide.md");
const MAX_TEXT: usize = 10_000;

#[derive(Deserialize, Serialize)]
pub struct File {
    path: String,
    content: String,
}

#[derive(Deserialize, Serialize)]
pub struct Criterion {
    id: String,
    text: String,
}

/// `ReleasedTask` in web/src/lib/export.ts
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    id: String,
    title: String,
    depends_on: Vec<String>,
    criteria: Vec<Criterion>,
    text: String,
    fingerprint: String,
}

#[derive(Deserialize)]
struct Content {
    files: Vec<File>,
    tasks: Vec<Task>,
}

#[derive(FromRow)]
struct Release {
    version: i64,
    files: Jsonb<Vec<File>>,
    tasks: Jsonb<Vec<Task>>,
    released_by: Uuid,
    released_by_name: String,
    released_at: OffsetDateTime,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum Status {
    Open,
    Working,
    Reported,
    Accepted,
}

#[derive(FromRow)]
struct Progress {
    task_id: String,
    status: Status,
    fingerprint: String,
    summary: Option<String>,
    commit_hash: Option<String>,
    evidence: Jsonb<HashMap<String, String>>,
    updated_at: OffsetDateTime,
}

#[derive(Serialize, FromRow)]
pub struct Question {
    id: Uuid,
    #[serde(skip)]
    task_id: String,
    question: String,
    answer: Option<String>,
    #[serde(skip)]
    answered_by: Option<Uuid>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    released: Option<Released>,
    tests: Option<TestRun>,
    tasks: Vec<TaskState>,
    /// Whether this user can start Claude Code on GitHub from the app.
    can_start: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestRun {
    commit: Option<String>,
    branch: Option<String>,
    url: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    at: OffsetDateTime,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Released {
    version: i64,
    #[serde(with = "time::serde::rfc3339")]
    at: OffsetDateTime,
    by: String,
    /// Claude Code only works on what the owner of its key has released.
    own: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskState {
    id: String,
    title: String,
    status: Status,
    /// Tasks that have to be done before.
    waits_for: Vec<String>,
    /// Of the task in the release.
    fingerprint: String,
    /// Of the task as it was built.
    built_fingerprint: Option<String>,
    summary: Option<String>,
    commit: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    updated_at: Option<OffsetDateTime>,
    criteria: Vec<Proof>,
    questions: Vec<Question>,
}

#[derive(Serialize)]
pub struct Proof {
    id: String,
    text: String,
    /// What Claude Code says.
    evidence: Option<String>,
    /// What the latest test run says.
    tests: Option<Tests>,
}

#[derive(Deserialize)]
pub struct SetRelease {
    /// The version that the user saw.
    version: i64,
}

#[derive(Deserialize)]
pub struct SetStatus {
    status: Status,
}

#[derive(Deserialize)]
pub struct SetAnswer {
    answer: String,
}

pub async fn read(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
) -> Result<Json<Overview>, ApiError> {
    let access = sharing::require(&state, &user, id, Access::Viewer).await?;
    let can_start = state.actions.is_some() && user.is_admin && access >= Access::Editor;
    let mut db = state.pool.acquire().await?;
    let Some(release) = release(&mut db, id, false).await? else {
        return Ok(Json(Overview {
            released: None,
            tests: None,
            tasks: Vec::new(),
            can_start,
        }));
    };
    let mut progress = progress(&mut db, id).await?;
    let mut questions = questions(&mut db, id).await?;
    let report = reports::latest(&mut db, id).await?;
    let results = report.as_ref().map(|report| report.results.0.clone());
    let waiting: Vec<Vec<String>> = (release.tasks.iter())
        .map(|task| missing(task, &progress))
        .collect();
    let tasks = release.tasks.0.into_iter().zip(waiting);
    Ok(Json(Overview {
        released: Some(Released {
            version: release.version,
            at: release.released_at,
            by: release.released_by_name,
            own: release.released_by == user.id,
        }),
        tests: report.map(|report| TestRun {
            url: report
                .repository
                .map(|name| format!("https://github.com/{name}/actions/runs/{}", report.run_id)),
            commit: report.commit_hash,
            branch: report.branch,
            at: report.received_at,
        }),
        tasks: tasks
            .map(|(task, waits_for)| {
                let done = progress.remove(&task.id);
                let mut evidence = done
                    .as_ref()
                    .map_or_else(HashMap::new, |row| row.evidence.0.clone());
                TaskState {
                    status: done.as_ref().map_or(Status::Open, |row| row.status),
                    waits_for,
                    fingerprint: task.fingerprint,
                    questions: questions
                        .extract_if(.., |question| question.task_id == task.id)
                        .collect(),
                    id: task.id,
                    title: task.title,
                    criteria: task
                        .criteria
                        .into_iter()
                        .map(|Criterion { id, text }| Proof {
                            evidence: evidence.remove(&id),
                            tests: results.as_ref().and_then(|all| all.get(&id).cloned()),
                            id,
                            text,
                        })
                        .collect(),
                    updated_at: done.as_ref().map(|row| row.updated_at),
                    built_fingerprint: done.as_ref().map(|row| row.fingerprint.clone()),
                    commit: done.as_ref().and_then(|row| row.commit_hash.clone()),
                    summary: done.and_then(|row| row.summary),
                }
            })
            .collect(),
        can_start,
    }))
}

/// Fixes the current state of the design as what Claude Code may build.
pub async fn set_release(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
    Json(body): Json<SetRelease>,
) -> Result<StatusCode, ApiError> {
    sharing::require(&state, &user, id, Access::Editor).await?;
    let Jsonb(document): Jsonb<Value> =
        sqlx::query_scalar("select document from designs where id = $1 and version = $2")
            .bind(id)
            .bind(body.version)
            .fetch_optional(&state.pool)
            .await?
            .ok_or(ApiError::Conflict)?;
    let content = state
        .engine
        .release(&document)
        .await
        .map_err(|Failure(message)| ApiError::NotReleasable(message))?;
    let Content { files, tasks } =
        serde_json::from_value(content).expect("the engine returns files and tasks");
    sqlx::query(
        "insert into releases (design_id, version, files, tasks, released_by)
         values ($1, $2, $3, $4, $5)
         on conflict (design_id) do update set
             version = excluded.version, files = excluded.files, tasks = excluded.tasks,
             released_by = excluded.released_by, released_at = now()",
    )
    .bind(id)
    .bind(body.version)
    .bind(Jsonb(files))
    .bind(Jsonb(tasks))
    .bind(user.id)
    .execute(&state.pool)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Accepts a reported task, or opens it again so that Claude Code does it once more.
pub async fn set_status(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path((id, task_id)): Path<(Uuid, String)>,
    Json(body): Json<SetStatus>,
) -> Result<StatusCode, ApiError> {
    sharing::require(&state, &user, id, Access::Editor).await?;
    let from: &[&str] = match body.status {
        Status::Accepted => &["reported"],
        Status::Open => &["working", "reported", "accepted"],
        Status::Working | Status::Reported => return Err(ApiError::Forbidden),
    };
    let changed = sqlx::query(
        "update task_progress set status = $3, updated_at = now()
         where design_id = $1 and task_id = $2 and status = any($4)",
    )
    .bind(id)
    .bind(task_id)
    .bind(body.status)
    .bind(from)
    .execute(&state.pool)
    .await?;
    if changed.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn set_answer(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path((id, question_id)): Path<(Uuid, Uuid)>,
    Json(body): Json<SetAnswer>,
) -> Result<StatusCode, ApiError> {
    sharing::require(&state, &user, id, Access::Editor).await?;
    let released_by: Option<Uuid> =
        sqlx::query_scalar("select released_by from releases where design_id = $1")
            .bind(id)
            .fetch_optional(&state.pool)
            .await?;
    // An answer is an instruction for the computer of whoever released the design.
    if released_by.is_some_and(|owner| owner != user.id) {
        return Err(ApiError::NotReleaser);
    }
    let answer = body.answer.trim();
    let changed = sqlx::query(
        "update task_questions set answer = $3, answered_by = $4 where design_id = $1 and id = $2",
    )
    .bind(id)
    .bind(question_id)
    .bind((!answer.is_empty()).then_some(answer))
    .bind(user.id)
    .execute(&state.pool)
    .await?;
    if changed.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// With `lock`, others wait until the transaction ends. So two sessions never start one task at once.
async fn release(
    db: &mut PgConnection,
    id: Uuid,
    lock: bool,
) -> Result<Option<Release>, sqlx::Error> {
    let query =
        "select version, files, tasks, released_by, users.name as released_by_name, released_at
                 from releases join users on users.id = released_by where design_id = $1";
    let locking =
        "select version, files, tasks, released_by, users.name as released_by_name, released_at
                   from releases join users on users.id = released_by where design_id = $1
                   for update of releases";
    sqlx::query_as(if lock { locking } else { query })
        .bind(id)
        .fetch_optional(db)
        .await
}

async fn progress(
    db: &mut PgConnection,
    id: Uuid,
) -> Result<HashMap<String, Progress>, sqlx::Error> {
    let rows: Vec<Progress> = sqlx::query_as("select * from task_progress where design_id = $1")
        .bind(id)
        .fetch_all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|row| (row.task_id.clone(), row))
        .collect())
}

async fn questions(db: &mut PgConnection, id: Uuid) -> Result<Vec<Question>, sqlx::Error> {
    sqlx::query_as(
        "select id, task_id, question, answer, answered_by from task_questions
         where design_id = $1 order by created_at",
    )
    .bind(id)
    .fetch_all(db)
    .await
}

fn status_of(id: &str, progress: &HashMap<String, Progress>) -> Status {
    progress.get(id).map_or(Status::Open, |row| row.status)
}

fn is_done(id: &str, progress: &HashMap<String, Progress>) -> bool {
    matches!(status_of(id, progress), Status::Reported | Status::Accepted)
}

/// The tasks that still have to be done before this one.
fn missing(task: &Task, progress: &HashMap<String, Progress>) -> Vec<String> {
    (task.depends_on.iter())
        .filter(|id| !is_done(id, progress))
        .cloned()
        .collect()
}

/// Why a call failed. `Refused` is written for the AI that made it.
enum Problem {
    Refused(String),
    Failed(ApiError),
}

impl From<sqlx::Error> for Problem {
    fn from(error: sqlx::Error) -> Self {
        Self::Failed(error.into())
    }
}

fn refuse<T>(message: impl Into<String>) -> Result<T, Problem> {
    Err(Problem::Refused(message.into()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NextTask {
    task: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadFile {
    path: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Report {
    task: String,
    summary: String,
    commit: Option<String>,
    criteria: Vec<Evidence>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Evidence {
    id: String,
    evidence: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ask {
    task: String,
    question: String,
}

fn read_args<T: DeserializeOwned>(args: Option<JsonObject>) -> Result<T, Problem> {
    serde_json::from_value(Value::Object(args.unwrap_or_default()))
        .or_else(|error| refuse(format!("Die Angaben passen nicht: {error}")))
}

fn filled(name: &str, text: &str) -> Result<String, Problem> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > MAX_TEXT {
        return refuse(format!("{name} braucht 1 bis {MAX_TEXT} Zeichen."));
    }
    Ok(text.to_owned())
}

/// The MCP server for keys that only build.
#[derive(Clone)]
pub struct Server {
    pub state: AppState,
}

impl Server {
    async fn run(
        &self,
        caller: &Caller,
        name: &str,
        args: Option<JsonObject>,
    ) -> Result<String, Problem> {
        let Some(id) = caller.design_id else {
            return Err(Problem::Failed(ApiError::Forbidden));
        };
        sharing::require(&self.state, &caller.user, id, Access::Editor)
            .await
            .map_err(Problem::Failed)?;
        let mut db = self.state.pool.begin().await?;
        let Some(release) = release(&mut db, id, true).await? else {
            return refuse(
                "Es ist noch nichts freigegeben. Bitte den Nutzer, in der App unter „Umsetzung“ den Stand freizugeben.",
            );
        };
        // Tasks end up as instructions on someone's computer, so nobody else can put them there.
        if release.released_by != caller.user.id {
            return refuse(format!(
                "Den aktuellen Stand hat {} freigegeben. Bitte den Nutzer, ihn in der App zu prüfen und selbst freizugeben.",
                release.released_by_name
            ));
        }
        let answer = match name {
            "next_task" => next_task(&mut db, id, &release, read_args(args)?).await,
            "read_file" => read_file(&release, read_args(args)?),
            "report_task" => report_task(&mut db, id, &release, read_args(args)?).await,
            "ask_question" => ask_question(&mut db, id, &release, read_args(args)?).await,
            _ => refuse(format!("Es gibt kein Werkzeug {name}.")),
        }?;
        db.commit().await?;
        Ok(answer)
    }
}

async fn next_task(
    db: &mut PgConnection,
    id: Uuid,
    release: &Release,
    args: NextTask,
) -> Result<String, Problem> {
    let progress = progress(db, id).await?;
    let questions = questions(db, id).await?;
    let unanswered = |task: &Task| {
        questions
            .iter()
            .any(|question| question.task_id == task.id && question.answer.is_none())
    };
    let can_start = |task: &Task| {
        status_of(&task.id, &progress) == Status::Open && missing(task, &progress).is_empty()
    };
    let task = if let Some(wanted) = &args.task {
        let task = find(release, wanted)?;
        match status_of(wanted, &progress) {
            Status::Working => {}
            Status::Reported | Status::Accepted => {
                return refuse(format!(
                    "{wanted} ist schon umgesetzt. Soll sie noch einmal gemacht werden, öffnet der Nutzer sie in der App wieder."
                ));
            }
            Status::Open => {
                let missing = missing(task, &progress);
                if !missing.is_empty() {
                    return refuse(format!("Vor {wanted} kommt noch {}.", missing.join(", ")));
                }
            }
        }
        if unanswered(task) {
            return refuse(format!(
                "Zu {wanted} wartet eine Frage auf die Antwort des Nutzers."
            ));
        }
        task
    } else {
        // What was started comes first, so that a new session continues where the last one stopped.
        let started = release
            .tasks
            .iter()
            .find(|task| status_of(&task.id, &progress) == Status::Working && !unanswered(task));
        let next = || {
            release
                .tasks
                .iter()
                .find(|task| can_start(task) && !unanswered(task))
        };
        match started.or_else(next) {
            Some(task) => task,
            None if release.tasks.iter().any(&unanswered) => {
                return Ok("Gerade gibt es nichts zu tun: Offene Fragen warten in der App unter „Umsetzung“ auf die Antwort des Nutzers. Sag ihm das.".into());
            }
            None => return Ok("Alle freigegebenen Aufgaben sind umgesetzt.".into()),
        }
    };

    let failed = failed_tests(db, id, task, release.released_by).await?;
    let before = progress.get(&task.id);
    sqlx::query(
        "insert into task_progress (design_id, task_id, status, fingerprint)
         values ($1, $2, 'working', $3)
         on conflict (design_id, task_id) do update set
             status = 'working', fingerprint = excluded.fingerprint, updated_at = now()",
    )
    .bind(id)
    .bind(&task.id)
    .bind(&task.fingerprint)
    .execute(db)
    .await?;

    let mut parts = vec![overview(release, &progress, task)];
    match before {
        Some(row) if row.summary.is_some() => parts.push(format!(
            "{} wurde schon einmal umgesetzt{} und soll überarbeitet werden. Vergleiche den vorhandenen Code mit den Vorgaben und ändere nur, was abweicht.",
            task.id,
            row.commit_hash.as_ref().map(|hash| format!(" (Commit {hash})")).unwrap_or_default(),
        )),
        Some(row) if row.status == Status::Working => parts.push(format!(
            "{} wurde schon begonnen. Prüfe zuerst, was davon im Repository vorhanden ist, auch nicht committete Änderungen.",
            task.id
        )),
        _ => {}
    }
    let answers: Vec<String> = questions
        .iter()
        .filter(|question| question.task_id == task.id)
        .filter(|question| question.answered_by == Some(release.released_by))
        .filter_map(|question| {
            let answer = question.answer.as_ref()?;
            Some(format!("- {} **{answer}**", question.question))
        })
        .collect();
    if !answers.is_empty() {
        parts.push(format!(
            "# Antworten des Nutzers\n\nSie gehen den Vorgaben unten vor.\n\n{}",
            answers.join("\n")
        ));
    }
    parts.push(task.text.trim().to_owned());
    if !failed.is_empty() {
        parts.push(format!(
            "# Fehlgeschlagen im letzten Testlauf\n\n{}",
            failed.join("\n")
        ));
    }
    Ok(parts.join("\n\n"))
}

/// All tasks with their status, so that Claude Code knows what is done and what comes later.
fn overview(release: &Release, progress: &HashMap<String, Progress>, current: &Task) -> String {
    let lines = release.tasks.iter().map(|task| {
        let state = if task.id == current.id {
            "diese Aufgabe"
        } else if is_done(&task.id, progress) {
            "umgesetzt"
        } else {
            "kommt noch"
        };
        format!("- {} {}: {state}", task.id, task.title)
    });
    format!("# Stand\n\n{}", lines.collect::<Vec<_>>().join("\n"))
}

async fn failed_tests(
    db: &mut PgConnection,
    id: Uuid,
    task: &Task,
    owner: Uuid,
) -> Result<Vec<String>, sqlx::Error> {
    let Some(report) = reports::latest(db, id).await? else {
        return Ok(Vec::new());
    };
    let failed = task.criteria.iter().filter_map(|criterion| {
        let tests = report.results.get(&criterion.id)?;
        let names: Vec<&str> = tests.failed.iter().map(String::as_str).collect();
        // Names are free text, so they only count from the owner of the release.
        let shown = if report.sent_by == Some(owner) {
            names.join("; ")
        } else {
            format!("Zahl der Tests: {}", names.len())
        };
        (!names.is_empty()).then(|| format!("- {}: {shown}", criterion.id))
    });
    Ok(failed.collect())
}

fn read_file(release: &Release, args: ReadFile) -> Result<String, Problem> {
    let paths = || {
        let paths = release.files.iter().map(|file| format!("- {}", file.path));
        paths.collect::<Vec<_>>().join("\n")
    };
    match args.path {
        None => Ok(paths()),
        Some(path) => match release.files.iter().find(|file| file.path == path) {
            Some(file) => Ok(file.content.clone()),
            None => refuse(format!("Es gibt keine Datei {path}, nur:\n{}", paths())),
        },
    }
}

async fn report_task(
    db: &mut PgConnection,
    id: Uuid,
    release: &Release,
    args: Report,
) -> Result<String, Problem> {
    let task = started(db, id, release, &args.task).await?;
    let mut evidence = HashMap::new();
    for item in &args.criteria {
        if !task.criteria.iter().any(|known| known.id == item.id) {
            return refuse(format!("{} gehört nicht zu {}.", item.id, task.id));
        }
        evidence.insert(
            item.id.clone(),
            filled(&format!("Der Nachweis zu {}", item.id), &item.evidence)?,
        );
    }
    let missing: Vec<&str> = (task.criteria.iter())
        .map(|criterion| criterion.id.as_str())
        .filter(|id| !evidence.contains_key(*id))
        .collect();
    if !missing.is_empty() {
        return refuse(format!(
            "Es fehlt der Nachweis für {}. Lässt sich ein Kriterium nicht erfüllen, stelle eine Frage mit ask_question.",
            missing.join(", ")
        ));
    }
    let commit = args.commit.as_deref().map(str::trim).unwrap_or_default();
    if !commit.is_empty()
        && !((7..=64).contains(&commit.len()) && commit.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return refuse("commit ist kein Commit-Hash.");
    }
    sqlx::query(
        "update task_progress set status = 'reported', summary = $3, commit_hash = $4,
             evidence = $5, updated_at = now()
         where design_id = $1 and task_id = $2",
    )
    .bind(id)
    .bind(&task.id)
    .bind(filled("summary", &args.summary)?)
    .bind((!commit.is_empty()).then_some(commit))
    .bind(Jsonb(evidence))
    .execute(&mut *db)
    .await?;
    let progress = progress(db, id).await?;
    let open = |other: &&Task| !is_done(&other.id, &progress);
    let left = release.tasks.iter().filter(open).count();
    Ok(format!(
        "{} ist gemeldet. Der Nutzer kann sie jetzt in der App prüfen und abnehmen. {}",
        task.id,
        match left {
            0 => "Das war die letzte Aufgabe.".into(),
            1 => "Eine Aufgabe ist noch offen.".into(),
            _ => format!("{left} Aufgaben sind noch offen."),
        }
    ))
}

async fn ask_question(
    db: &mut PgConnection,
    id: Uuid,
    release: &Release,
    args: Ask,
) -> Result<String, Problem> {
    let task = started(db, id, release, &args.task).await?;
    sqlx::query("insert into task_questions (design_id, task_id, question) values ($1, $2, $3)")
        .bind(id)
        .bind(&task.id)
        .bind(filled("question", &args.question)?)
        .execute(db)
        .await?;
    Ok(format!(
        "Die Frage steht in der App. Halte bei {} an und sag dem Nutzer, dass sie dort auf seine Antwort wartet. next_task liefert die Aufgabe danach mit der Antwort.",
        task.id
    ))
}

fn find<'a>(release: &'a Release, id: &str) -> Result<&'a Task, Problem> {
    match release.tasks.iter().find(|task| task.id == id) {
        Some(task) => Ok(task),
        None => refuse(format!("Es gibt keine freigegebene Aufgabe {id}.")),
    }
}

async fn started<'a>(
    db: &mut PgConnection,
    id: Uuid,
    release: &'a Release,
    task_id: &str,
) -> Result<&'a Task, Problem> {
    let task = find(release, task_id)?;
    let progress = progress(db, id).await?;
    match progress.get(task_id) {
        Some(row) if row.status == Status::Working && row.fingerprint == task.fingerprint => {
            Ok(task)
        }
        Some(row) if row.status == Status::Working => refuse(format!(
            "{task_id} wurde inzwischen geändert und neu freigegeben. Hole sie noch einmal mit next_task."
        )),
        _ => refuse(format!(
            "{task_id} ist nicht in Arbeit. Hole sie mit next_task."
        )),
    }
}

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(
                "system-designer-build",
                env!("CARGO_PKG_VERSION"),
            ))
            .with_instructions(GUIDE)
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let text = |description: &str| json!({ "type": "string", "description": description });
        Ok(ListToolsResult::with_all_items(vec![
            tool(
                "next_task",
                "Nächste Aufgabe holen",
                "Liefert die nächste freigegebene Aufgabe mit allen Vorgaben und trägt sie als begonnen ein. Eine schon begonnene Aufgabe kommt zuerst.",
                json!({
                    "type": "object",
                    "properties": { "task": text("Nur wenn der Nutzer eine bestimmte Aufgabe nennt, zum Beispiel TASK-2") },
                }),
                false,
            ),
            tool(
                "read_file",
                "Datei zum Entwurf lesen",
                "Liefert eine Datei, die für alle Aufgaben gilt, zum Beispiel docs/entwurf.md. Ohne path kommt die Liste der Dateien.",
                json!({ "type": "object", "properties": { "path": text("Pfad aus der Liste") } }),
                true,
            ),
            tool(
                "report_task",
                "Aufgabe als umgesetzt melden",
                "Meldet eine Aufgabe, wenn alle Kriterien erfüllt und geprüft sind.",
                json!({
                    "type": "object",
                    "properties": {
                        "task": text("ID der Aufgabe"),
                        "summary": text("Was umgesetzt wurde und wovon der Nutzer wissen sollte, in wenigen Sätzen"),
                        "commit": text("Hash des Commits, falls es einen gibt"),
                        "criteria": {
                            "type": "array",
                            "description": "Ein Eintrag für jedes Kriterium der Aufgabe",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "id": text("Zum Beispiel AC-1.1"),
                                    "evidence": text("Wie es geprüft wurde und mit welchem Ergebnis, zum Beispiel Name und Ausgabe des Tests"),
                                },
                                "required": ["id", "evidence"],
                            },
                        },
                    },
                    "required": ["task", "summary", "criteria"],
                }),
                false,
            ),
            tool(
                "ask_question",
                "Rückfrage stellen",
                "Fragt den Nutzer in der App, wenn sich Vorgaben widersprechen oder etwas Wesentliches fehlt. Die Aufgabe wartet dann auf die Antwort.",
                json!({
                    "type": "object",
                    "properties": {
                        "task": text("ID der Aufgabe"),
                        "question": text("Die Frage mit den IDs, um die es geht, und einem Vorschlag, der sich mit Ja annehmen lässt"),
                    },
                    "required": ["task", "question"],
                }),
                false,
            ),
        ]))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let caller = caller(&context)?;
        let result = match self.run(&caller, &request.name, request.arguments).await {
            Ok(text) => CallToolResult::success(vec![ContentBlock::text(text)]),
            Err(Problem::Refused(message)) => {
                CallToolResult::error(vec![ContentBlock::text(message)])
            }
            Err(Problem::Failed(error)) => {
                CallToolResult::error(vec![ContentBlock::text(explain(error))])
            }
        };
        Ok(result.into())
    }
}
