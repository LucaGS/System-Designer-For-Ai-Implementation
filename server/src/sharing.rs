//! Who may do what with a design.

use axum::{
    Extension, Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, types::Json as Jsonb};
use uuid::Uuid;

use crate::{
    AppState,
    auth::{User, random_token},
    error::ApiError,
    users,
};

/// Every level includes the ones before it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum Access {
    Viewer,
    Editor,
    /// May also decide who else has access.
    Manager,
    /// May also delete the design. Cannot be given to others.
    Owner,
}

#[derive(Deserialize, Serialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum Role {
    Viewer,
    Editor,
    Manager,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sharing {
    owner: String,
    shares: Vec<Share>,
    public_token: Option<String>,
}

#[derive(Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Share {
    user_id: Uuid,
    name: String,
    role: Role,
}

#[derive(Deserialize)]
pub struct SetShare {
    name: String,
    role: Role,
}

#[derive(Serialize)]
pub struct PublicLink {
    token: String,
}

#[derive(Serialize)]
pub struct PublicDesign {
    document: Value,
}

/// Fails if the user has less than the needed access. Without any access, a design seems not to exist.
pub async fn require(
    state: &AppState,
    user: &User,
    design_id: Uuid,
    needed: Access,
) -> Result<Access, ApiError> {
    let access: Option<Access> = sqlx::query_scalar(
        "select 'owner' from designs where id = $1 and owner_id = $2
         union all
         select role from shares where design_id = $1 and user_id = $2",
    )
    .bind(design_id)
    .bind(user.id)
    .fetch_optional(&state.pool)
    .await?;
    match access {
        None => Err(ApiError::NotFound),
        Some(access) if access < needed => Err(ApiError::Forbidden),
        Some(access) => Ok(access),
    }
}

pub async fn read(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
) -> Result<Json<Sharing>, ApiError> {
    require(&state, &user, id, Access::Manager).await?;
    let (owner, public_token) = sqlx::query_as(
        "select name, public_token from designs join users on users.id = owner_id
         where designs.id = $1",
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or(ApiError::NotFound)?;
    let shares = sqlx::query_as(
        "select user_id, name, role from shares join users on users.id = user_id
         where design_id = $1 order by lower(name)",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(Sharing {
        owner,
        shares,
        public_token,
    }))
}

/// Gives someone access or changes their role.
pub async fn set_share(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
    Json(body): Json<SetShare>,
) -> Result<StatusCode, ApiError> {
    require(&state, &user, id, Access::Manager).await?;
    let (user_id, is_owner): (Uuid, bool) = sqlx::query_as(
        "select users.id, users.id = owner_id from users, designs
         where lower(users.name) = lower($1) and designs.id = $2",
    )
    .bind(users::clean_name(&body.name).map_err(|_| ApiError::UnknownUser)?)
    .bind(id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or(ApiError::UnknownUser)?;
    if is_owner {
        return Err(ApiError::AlreadyOwner);
    }
    sqlx::query(
        "insert into shares (design_id, user_id, role) values ($1, $2, $3)
         on conflict (design_id, user_id) do update set role = excluded.role",
    )
    .bind(id)
    .bind(user_id)
    .bind(body.role)
    .execute(&state.pool)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Takes someone's access away. Everyone may do this for themselves.
pub async fn remove_share(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path((id, user_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    let needed = if user_id == user.id {
        Access::Viewer
    } else {
        Access::Manager
    };
    let access = require(&state, &user, id, needed).await?;
    if access == Access::Owner && user_id == user.id {
        return Err(ApiError::AlreadyOwner);
    }
    let mut transaction = state.pool.begin().await?;
    for statement in [
        "delete from shares where design_id = $1 and user_id = $2",
        // Otherwise old keys would work again when the person gets access once more.
        "delete from api_tokens where design_id = $1 and user_id = $2",
    ] {
        sqlx::query(statement)
            .bind(id)
            .bind(user_id)
            .execute(&mut *transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Creates the public link or returns the existing one.
pub async fn create_public_link(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
) -> Result<Json<PublicLink>, ApiError> {
    require(&state, &user, id, Access::Manager).await?;
    let token = sqlx::query_scalar(
        "update designs set public_token = coalesce(public_token, $2)
         where id = $1 returning public_token",
    )
    .bind(id)
    .bind(random_token())
    .fetch_optional(&state.pool)
    .await?
    .ok_or(ApiError::NotFound)?;
    Ok(Json(PublicLink { token }))
}

/// Makes the public link invalid for good. A later link gets a new address.
pub async fn remove_public_link(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    require(&state, &user, id, Access::Manager).await?;
    sqlx::query("update designs set public_token = null where id = $1")
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The only way to read a design without an account.
pub async fn read_public(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<Json<PublicDesign>, ApiError> {
    let Jsonb(mut document): Jsonb<Value> =
        sqlx::query_scalar("select document from designs where public_token = $1")
            .bind(token)
            .fetch_optional(&state.pool)
            .await?
            .ok_or(ApiError::NotFound)?;
    remove_internals(&mut document);
    Ok(Json(PublicDesign { document }))
}

/// An imported design names its repository and files, and the repository can be private.
/// Rules can be internal guidelines of a company.
fn remove_internals(document: &mut Value) {
    if let Some(document) = document.as_object_mut() {
        document.remove("rules");
    }
    if let Some(project) = document["project"].as_object_mut() {
        project.remove("repository");
    }
    for element in document["elements"].as_array_mut().into_iter().flatten() {
        if let Some(element) = element.as_object_mut() {
            element.remove("origin");
        }
    }
}
