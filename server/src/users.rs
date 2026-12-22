//! Accounts, managed by administrators.

use axum::{
    Extension, Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    AppState,
    auth::{User, random_token, sha256},
    error::ApiError,
};

const LINK_DAYS: i32 = 7;
const MAX_NAME_CHARS: usize = 40;

#[derive(Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    id: Uuid,
    name: String,
    is_admin: bool,
    disabled: bool,
    has_password: bool,
}

#[derive(Deserialize)]
pub struct Create {
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    is_admin: Option<bool>,
    disabled: Option<bool>,
}

/// The token of a link with which the person chooses a password. It cannot be shown again.
#[derive(Serialize)]
pub struct PasswordLink {
    token: String,
}

pub async fn list(State(state): State<AppState>) -> Result<Json<Vec<Account>>, ApiError> {
    let accounts = sqlx::query_as(
        "select id, name, is_admin, disabled, password_hash is not null as has_password
         from users order by lower(name)",
    )
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(accounts))
}

pub async fn create(
    State(state): State<AppState>,
    Json(body): Json<Create>,
) -> Result<(StatusCode, Json<PasswordLink>), ApiError> {
    let id = sqlx::query_scalar("insert into users (name) values ($1) returning id")
        .bind(clean_name(&body.name)?)
        .fetch_one(&state.pool)
        .await
        .map_err(name_taken)?;
    Ok((StatusCode::CREATED, new_password_link(&state, id).await?))
}

pub async fn change(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
    Json(body): Json<Change>,
) -> Result<StatusCode, ApiError> {
    // This way there is always an administrator left.
    if id == user.id {
        return Err(ApiError::OwnAccount);
    }
    let mut transaction = state.pool.begin().await?;
    let result = sqlx::query(
        "update users set is_admin = coalesce($2, is_admin), disabled = coalesce($3, disabled)
         where id = $1",
    )
    .bind(id)
    .bind(body.is_admin)
    .bind(body.disabled)
    .execute(&mut *transaction)
    .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    if body.disabled == Some(true) {
        for statement in [
            "delete from sessions where user_id = $1",
            "delete from password_links where user_id = $1",
        ] {
            sqlx::query(statement)
                .bind(id)
                .execute(&mut *transaction)
                .await?;
        }
    }
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn create_password_link(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<PasswordLink>, ApiError> {
    new_password_link(&state, id).await
}

/// Replaces an earlier link of the same user.
async fn new_password_link(
    state: &AppState,
    user_id: Uuid,
) -> Result<Json<PasswordLink>, ApiError> {
    let token = random_token();
    let result = sqlx::query(
        "insert into password_links (user_id, token_hash, expires_at)
         select id, $2, now() + make_interval(days => $3) from users where id = $1 and not disabled
         on conflict (user_id)
         do update set token_hash = excluded.token_hash, expires_at = excluded.expires_at",
    )
    .bind(user_id)
    .bind(sha256(&token).as_slice())
    .bind(LINK_DAYS)
    .execute(&state.pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(Json(PasswordLink { token }))
}

pub fn clean_name(name: &str) -> Result<&str, ApiError> {
    let name = name.trim();
    let valid =
        (1..=MAX_NAME_CHARS).contains(&name.chars().count()) && !name.chars().any(char::is_control);
    valid.then_some(name).ok_or(ApiError::InvalidName)
}

pub fn name_taken(error: sqlx::Error) -> ApiError {
    match error.as_database_error() {
        Some(database) if database.is_unique_violation() => ApiError::NameTaken,
        _ => error.into(),
    }
}
