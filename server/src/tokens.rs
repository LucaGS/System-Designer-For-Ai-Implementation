//! Personal keys for programs that use the MCP server in the name of an account.

use axum::{
    Extension, Json,
    extract::{Path, Request, State},
    http::{StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    AppState,
    auth::{User, random_token, sha256},
    error::ApiError,
    sharing::{self, Access},
    users,
};

/// Makes keys easy to recognise, also for tools that search code for secrets.
const PREFIX: &str = "sysd_";

/// What a key is for. Each kind has its own MCP server.
#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum Purpose {
    /// Reads and changes designs.
    #[default]
    Design,
    /// Fetches the tasks of one design and reports on them.
    Build,
    /// Sends the test reports of one design.
    Test,
}

#[derive(Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Token {
    id: Uuid,
    name: String,
    purpose: Purpose,
    /// Name of the only design the key reaches.
    design: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    last_used_at: Option<OffsetDateTime>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Create {
    name: String,
    design_id: Option<Uuid>,
    #[serde(default)]
    purpose: Purpose,
}

#[derive(Serialize)]
pub struct Created {
    /// Only shown once, the database keeps its hash.
    token: String,
}

/// Who calls the MCP server, and which design the key is limited to.
#[derive(Clone)]
pub struct Caller {
    pub user: User,
    pub design_id: Option<Uuid>,
}

pub async fn list(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
) -> Result<Json<Vec<Token>>, ApiError> {
    let tokens = sqlx::query_as(
        "select api_tokens.id, api_tokens.name, purpose, document #>> '{project,name}' as design,
                api_tokens.created_at, last_used_at
         from api_tokens left join designs on designs.id = design_id
         where user_id = $1 order by api_tokens.created_at desc",
    )
    .bind(user.id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(tokens))
}

pub async fn create(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Json(body): Json<Create>,
) -> Result<(StatusCode, Json<Created>), ApiError> {
    match (body.purpose, body.design_id) {
        (Purpose::Design, None) => {}
        (Purpose::Design, Some(id)) => {
            sharing::require(&state, &user, id, Access::Viewer).await?;
        }
        (Purpose::Build | Purpose::Test, Some(id)) => {
            sharing::require(&state, &user, id, Access::Editor).await?;
        }
        (Purpose::Build | Purpose::Test, None) => return Err(ApiError::NotFound),
    }
    let token = format!("{PREFIX}{}", random_token());
    sqlx::query(
        "insert into api_tokens (user_id, name, token_hash, design_id, purpose)
         values ($1, $2, $3, $4, $5)",
    )
    .bind(user.id)
    .bind(users::clean_name(&body.name)?)
    .bind(sha256(&token).as_slice())
    .bind(body.design_id)
    .bind(body.purpose)
    .execute(&state.pool)
    .await?;
    Ok((StatusCode::CREATED, Json(Created { token })))
}

pub async fn remove(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    sqlx::query("delete from api_tokens where id = $1 and user_id = $2")
        .bind(id)
        .bind(user.id)
        .execute(&state.pool)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Lets only requests with a valid key through. Cookies do not count here, so other websites cannot
/// use the MCP server through the browser of someone who is signed in.
pub async fn require_token(
    State((state, purpose)): State<(AppState, Purpose)>,
    mut request: Request,
    next: Next,
) -> Result<Response, Response> {
    let refuse = || {
        let challenge = [(header::WWW_AUTHENTICATE, "Bearer")];
        (challenge, ApiError::Unauthorized).into_response()
    };
    let token = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or_else(refuse)?;
    let found: Option<(Uuid, String, bool, Option<Uuid>)> = sqlx::query_as(
        "update api_tokens set last_used_at = now() from users
         where users.id = user_id and token_hash = $1 and purpose = $2 and not disabled
         returning users.id, users.name, is_admin, design_id",
    )
    .bind(sha256(token.trim()).as_slice())
    .bind(purpose)
    .fetch_optional(&state.pool)
    .await
    .map_err(|error| ApiError::from(error).into_response())?;
    let (id, name, is_admin, design_id) = found.ok_or_else(refuse)?;
    request.extensions_mut().insert(Caller {
        user: User { id, name, is_admin },
        design_id,
    });
    Ok(next.run(request).await)
}
