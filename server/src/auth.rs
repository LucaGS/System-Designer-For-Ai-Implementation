use axum::{
    Extension, Json,
    extract::{Path, Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use crate::{AppState, error::ApiError, password, users};

const COOKIE: &str = "session";
const SESSION_DAYS: i32 = 30;

/// The signed-in user, available to every handler behind `require_session`.
#[derive(Clone, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: Uuid,
    pub name: String,
    pub is_admin: bool,
}

#[derive(Deserialize)]
pub struct Login {
    name: String,
    password: String,
}

#[derive(Deserialize)]
pub struct Rename {
    name: String,
}

#[derive(Deserialize)]
pub struct ChangePassword {
    current: String,
    new: String,
}

#[derive(Deserialize)]
pub struct ChoosePassword {
    password: String,
}

#[derive(Serialize)]
pub struct Invited {
    name: String,
}

/// Gives the first administrator a password. Without one, nobody could sign in to create accounts.
pub async fn ensure_admin_password(
    pool: &PgPool,
    initial_password: Option<&str>,
) -> anyhow::Result<()> {
    let exists: bool = sqlx::query_scalar(
        "select exists (select 1 from users where is_admin and password_hash is not null)",
    )
    .fetch_one(pool)
    .await?;
    if exists {
        return Ok(());
    }
    let password = initial_password
        .filter(|password| password::check_length(password).is_ok())
        .ok_or_else(|| {
            anyhow::anyhow!(
                "APP_PASSWORD needs 12 to 200 characters until the admin has a password"
            )
        })?;
    sqlx::query(
        "update users set password_hash = $1
         where id = (select id from users where is_admin order by created_at limit 1)",
    )
    .bind(password::hash_blocking(password))
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn login(
    State(state): State<AppState>,
    Json(login): Json<Login>,
) -> Result<Response, ApiError> {
    let name = users::clean_name(&login.name).map_err(|_| ApiError::WrongLogin)?;
    let account: Option<(Uuid, Option<String>)> = sqlx::query_as(
        "select id, password_hash from users where lower(name) = lower($1) and not disabled",
    )
    .bind(name)
    .fetch_optional(&state.pool)
    .await?;
    let (id, hash) = account.unzip();
    let correct = state
        .passwords
        .verify(name, login.password, hash.flatten())
        .await?;
    match id {
        Some(id) if correct => start_session(&state, id).await,
        _ => Err(ApiError::WrongLogin),
    }
}

pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    if let Some(token) = session_token(&headers) {
        sqlx::query("delete from sessions where token_hash = $1")
            .bind(sha256(token).as_slice())
            .execute(&state.pool)
            .await?;
    }
    Ok(with_cookie(&state, "", 0))
}

pub async fn session(Extension(user): Extension<User>) -> Json<User> {
    Json(user)
}

pub async fn rename(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Json(body): Json<Rename>,
) -> Result<StatusCode, ApiError> {
    sqlx::query("update users set name = $2 where id = $1")
        .bind(user.id)
        .bind(users::clean_name(&body.name)?)
        .execute(&state.pool)
        .await
        .map_err(users::name_taken)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Changes the password and signs out all other devices.
pub async fn change_password(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    headers: HeaderMap,
    Json(body): Json<ChangePassword>,
) -> Result<StatusCode, ApiError> {
    password::check_length(&body.new)?;
    let hash = sqlx::query_scalar("select password_hash from users where id = $1")
        .bind(user.id)
        .fetch_one(&state.pool)
        .await?;
    if !state
        .passwords
        .verify(&user.name, body.current, hash)
        .await?
    {
        return Err(ApiError::WrongPassword);
    }
    let hash = state.passwords.hash(body.new).await;
    let current_session = session_token(&headers).map(sha256).unwrap_or_default();

    let mut transaction = state.pool.begin().await?;
    sqlx::query("update users set password_hash = $2 where id = $1")
        .bind(user.id)
        .bind(hash)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("delete from sessions where user_id = $1 and token_hash <> $2")
        .bind(user.id)
        .bind(current_session.as_slice())
        .execute(&mut *transaction)
        .await?;
    // A link that someone else may have seen must not undo the change.
    sqlx::query("delete from password_links where user_id = $1")
        .bind(user.id)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Shows for whom a password link is.
pub async fn read_password_link(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<Json<Invited>, ApiError> {
    let name = invited_name(&state, &token).await?;
    Ok(Json(Invited { name }))
}

async fn invited_name(state: &AppState, token: &str) -> Result<String, ApiError> {
    sqlx::query_scalar(
        "select name from password_links join users on users.id = user_id
         where token_hash = $1 and expires_at > now() and not disabled",
    )
    .bind(sha256(token).as_slice())
    .fetch_optional(&state.pool)
    .await?
    .ok_or(ApiError::LinkExpired)
}

/// Sets the password with a link from an administrator and signs in.
pub async fn use_password_link(
    State(state): State<AppState>,
    Path(token): Path<String>,
    Json(body): Json<ChoosePassword>,
) -> Result<Response, ApiError> {
    password::check_length(&body.password)?;
    // Unknown links must not cost the server a hash.
    invited_name(&state, &token).await?;
    let hash = state.passwords.hash(body.password).await;

    let mut transaction = state.pool.begin().await?;
    let user_id: Uuid = sqlx::query_scalar(
        "delete from password_links using users
         where token_hash = $1 and expires_at > now() and users.id = user_id and not disabled
         returning user_id",
    )
    .bind(sha256(&token).as_slice())
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or(ApiError::LinkExpired)?;
    sqlx::query("update users set password_hash = $2 where id = $1")
        .bind(user_id)
        .bind(hash)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("delete from sessions where user_id = $1")
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    start_session(&state, user_id).await
}

pub async fn require_session(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let token = session_token(request.headers()).ok_or(ApiError::Unauthorized)?;
    let user: User = sqlx::query_as(
        "select users.id, name, is_admin from sessions join users on users.id = user_id
         where token_hash = $1 and expires_at > now() and not disabled",
    )
    .bind(sha256(token).as_slice())
    .fetch_optional(&state.pool)
    .await?
    .ok_or(ApiError::Unauthorized)?;
    request.extensions_mut().insert(user);
    Ok(next.run(request).await)
}

/// Has to run after `require_session`.
pub async fn require_admin(
    Extension(user): Extension<User>,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    if !user.is_admin {
        return Err(ApiError::Forbidden);
    }
    Ok(next.run(request).await)
}

async fn start_session(state: &AppState, user_id: Uuid) -> Result<Response, ApiError> {
    let token = random_token();
    sqlx::query("delete from sessions where expires_at < now()")
        .execute(&state.pool)
        .await?;
    sqlx::query(
        "insert into sessions (token_hash, user_id, expires_at)
         values ($1, $2, now() + make_interval(days => $3))",
    )
    .bind(sha256(&token).as_slice())
    .bind(user_id)
    .bind(SESSION_DAYS)
    .execute(&state.pool)
    .await?;

    let max_age = i64::from(SESSION_DAYS) * 24 * 60 * 60;
    Ok(with_cookie(state, &token, max_age))
}

fn with_cookie(state: &AppState, value: &str, max_age: i64) -> Response {
    let secure = if state.secure_cookies { "; Secure" } else { "" };
    let cookie =
        format!("{COOKIE}={value}; Path=/; HttpOnly; SameSite=Strict; Max-Age={max_age}{secure}");
    (StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response()
}

fn session_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find_map(|(name, value)| (name == COOKIE).then_some(value))
}

pub fn random_token() -> String {
    let bytes = rand::random::<[u8; 32]>();
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn sha256(text: &str) -> [u8; 32] {
    Sha256::digest(text.as_bytes()).into()
}
