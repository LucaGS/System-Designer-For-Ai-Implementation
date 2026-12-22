use axum::{
    Extension, Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, types::Json as Jsonb};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{AppState, auth::UserId, error::ApiError};

#[derive(Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    id: Uuid,
    name: String,
    #[serde(with = "time::serde::rfc3339")]
    updated_at: OffsetDateTime,
}

#[derive(Serialize, FromRow)]
pub struct Design {
    id: Uuid,
    version: i64,
    document: Jsonb<Value>,
}

#[derive(Deserialize)]
pub struct Create {
    document: Value,
}

#[derive(Deserialize)]
pub struct Update {
    /// The version the change is based on. Saving fails if someone saved in between.
    version: i64,
    document: Value,
}

#[derive(Serialize)]
pub struct Saved {
    id: Uuid,
    version: i64,
}

pub async fn list(
    State(state): State<AppState>,
    Extension(UserId(owner)): Extension<UserId>,
) -> Result<Json<Vec<Summary>>, ApiError> {
    let designs = sqlx::query_as(
        "select id, document #>> '{project,name}' as name, updated_at
         from designs where owner_id = $1 order by updated_at desc",
    )
    .bind(owner)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(designs))
}

pub async fn create(
    State(state): State<AppState>,
    Extension(UserId(owner)): Extension<UserId>,
    Json(body): Json<Create>,
) -> Result<(StatusCode, Json<Saved>), ApiError> {
    validate(&state, &body.document)?;
    let (id, version) = sqlx::query_as(
        "insert into designs (owner_id, document) values ($1, $2) returning id, version",
    )
    .bind(owner)
    .bind(Jsonb(body.document))
    .fetch_one(&state.pool)
    .await?;
    Ok((StatusCode::CREATED, Json(Saved { id, version })))
}

pub async fn read(
    State(state): State<AppState>,
    Extension(UserId(owner)): Extension<UserId>,
    Path(id): Path<Uuid>,
) -> Result<Json<Design>, ApiError> {
    sqlx::query_as("select id, version, document from designs where id = $1 and owner_id = $2")
        .bind(id)
        .bind(owner)
        .fetch_optional(&state.pool)
        .await?
        .map(Json)
        .ok_or(ApiError::NotFound)
}

pub async fn update(
    State(state): State<AppState>,
    Extension(UserId(owner)): Extension<UserId>,
    Path(id): Path<Uuid>,
    Json(body): Json<Update>,
) -> Result<Json<Saved>, ApiError> {
    validate(&state, &body.document)?;
    let version = sqlx::query_scalar(
        "update designs set document = $4, version = version + 1, updated_at = now()
         where id = $1 and owner_id = $2 and version = $3 returning version",
    )
    .bind(id)
    .bind(owner)
    .bind(body.version)
    .bind(Jsonb(body.document))
    .fetch_optional(&state.pool)
    .await?;
    if let Some(version) = version {
        return Ok(Json(Saved { id, version }));
    }

    let exists: bool =
        sqlx::query_scalar("select exists (select 1 from designs where id = $1 and owner_id = $2)")
            .bind(id)
            .bind(owner)
            .fetch_one(&state.pool)
            .await?;
    Err(if exists {
        ApiError::Conflict
    } else {
        ApiError::NotFound
    })
}

pub async fn delete(
    State(state): State<AppState>,
    Extension(UserId(owner)): Extension<UserId>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let result = sqlx::query("delete from designs where id = $1 and owner_id = $2")
        .bind(id)
        .bind(owner)
        .execute(&state.pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

fn validate(state: &AppState, document: &Value) -> Result<(), ApiError> {
    state
        .schema
        .validate(document)
        .map_err(|error| ApiError::InvalidDocument(format!("{} ({error})", error.instance_path())))
}
