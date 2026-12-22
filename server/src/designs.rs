use axum::{
    Extension, Json,
    extract::{Path, State},
    http::StatusCode,
};
use importer::{
    github::{self, RepoRef},
    source::Limits,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, types::Json as Jsonb};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    AppState,
    auth::User,
    error::ApiError,
    sharing::{self, Access},
};

#[derive(Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    id: Uuid,
    name: String,
    #[serde(with = "time::serde::rfc3339")]
    updated_at: OffsetDateTime,
    owner: String,
    access: Access,
    /// Whether there is a public link.
    public: bool,
}

#[derive(Serialize)]
pub struct Design {
    id: Uuid,
    version: i64,
    document: Jsonb<Value>,
    access: Access,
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

#[derive(Deserialize)]
pub struct Import {
    url: String,
}

#[derive(Serialize)]
pub struct Imported {
    id: Uuid,
    /// What the import did not understand, for the user to read.
    warnings: Vec<String>,
}

#[derive(Serialize)]
pub struct Saved {
    id: Uuid,
    version: i64,
}

pub async fn list(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
) -> Result<Json<Vec<Summary>>, ApiError> {
    let designs = sqlx::query_as(
        "select designs.id, document #>> '{project,name}' as name, updated_at, users.name as owner,
                coalesce(role, 'owner') as access, public_token is not null as public
         from designs
         join users on users.id = owner_id
         left join shares on design_id = designs.id and user_id = $1
         where owner_id = $1 or user_id = $1
         order by updated_at desc",
    )
    .bind(user.id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(designs))
}

pub async fn create(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Json(body): Json<Create>,
) -> Result<(StatusCode, Json<Saved>), ApiError> {
    let saved = insert(&state, user.id, body.document).await?;
    Ok((StatusCode::CREATED, Json(saved)))
}

/// Creates a design from a GitHub repository.
pub async fn import(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Json(body): Json<Import>,
) -> Result<(StatusCode, Json<Imported>), ApiError> {
    let reference = RepoRef::parse(&body.url).map_err(ApiError::Import)?;
    let permit = state.imports.clone().acquire_owned().await;
    // The token can read private repositories of whoever runs the app.
    let token = state.github_token.clone().filter(|_| user.is_admin);
    let result = tokio::task::spawn_blocking(move || {
        // Held by the task itself: it keeps running when the client disconnects.
        let _permit = permit;
        let repo = github::fetch(&reference, token.as_deref(), &Limits::default())?;
        Ok(importer::analyze(&repo))
    })
    .await
    .unwrap_or_else(|error| std::panic::resume_unwind(error.into_panic()))
    .map_err(ApiError::Import)?;

    let document = serde_json::to_value(result.design).expect("a design is valid JSON");
    let saved = insert(&state, user.id, document).await?;
    let imported = Imported {
        id: saved.id,
        warnings: result.warnings,
    };
    Ok((StatusCode::CREATED, Json(imported)))
}

async fn insert(state: &AppState, owner: Uuid, document: Value) -> Result<Saved, ApiError> {
    validate(state, &document)?;
    let (id, version) = sqlx::query_as(
        "insert into designs (owner_id, document) values ($1, $2) returning id, version",
    )
    .bind(owner)
    .bind(Jsonb(document))
    .fetch_one(&state.pool)
    .await?;
    Ok(Saved { id, version })
}

pub async fn read(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
) -> Result<Json<Design>, ApiError> {
    let access = sharing::require(&state, &user, id, Access::Viewer).await?;
    let (version, document) = sqlx::query_as("select version, document from designs where id = $1")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or(ApiError::NotFound)?;
    Ok(Json(Design {
        id,
        version,
        document,
        access,
    }))
}

pub async fn update(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
    Json(body): Json<Update>,
) -> Result<Json<Saved>, ApiError> {
    sharing::require(&state, &user, id, Access::Editor).await?;
    validate(&state, &body.document)?;
    let version = sqlx::query_scalar(
        "update designs set document = $3, version = version + 1, updated_at = now()
         where id = $1 and version = $2 returning version",
    )
    .bind(id)
    .bind(body.version)
    .bind(Jsonb(body.document))
    .fetch_optional(&state.pool)
    .await?
    .ok_or(ApiError::Conflict)?;
    Ok(Json(Saved { id, version }))
}

pub async fn delete(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    sharing::require(&state, &user, id, Access::Owner).await?;
    sqlx::query("delete from designs where id = $1")
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

fn validate(state: &AppState, document: &Value) -> Result<(), ApiError> {
    state
        .schema
        .validate(document)
        .map_err(|error| ApiError::InvalidDocument(format!("{} ({error})", error.instance_path())))
}
