mod auth;
mod designs;
mod error;

use std::{path::Path, sync::Arc};

use axum::{
    Router,
    extract::{DefaultBodyLimit, State},
    http::{HeaderValue, StatusCode, header},
    middleware,
    routing::{get, post},
};
use jsonschema::Validator;
use sqlx::PgPool;
use tokio::sync::Semaphore;
use tower_http::{
    compression::CompressionLayer,
    services::{ServeDir, ServeFile},
    set_header::SetResponseHeaderLayer,
    trace::TraceLayer,
};

use auth::PasswordCheck;
use error::ApiError;

/// An import can hold up to about 100 MB in memory, so only a few run at once.
const MAX_IMPORTS: usize = 2;
const MAX_DOCUMENT_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone)]
pub struct AppState {
    pool: PgPool,
    password: Arc<PasswordCheck>,
    schema: Arc<Validator>,
    secure_cookies: bool,
    /// Lets imports read private repositories and raises the rate limit of GitHub.
    github_token: Option<Arc<str>>,
    imports: Arc<Semaphore>,
}

impl AppState {
    pub fn new(pool: PgPool, password: &str, secure_cookies: bool) -> Self {
        let schema = serde_json::from_str(include_str!("../../schema/design.schema.json"))
            .expect("design schema is valid JSON");
        Self {
            pool,
            password: Arc::new(PasswordCheck::new(password)),
            schema: Arc::new(
                jsonschema::validator_for(&schema).expect("design schema is a valid JSON Schema"),
            ),
            secure_cookies,
            github_token: None,
            imports: Arc::new(Semaphore::new(MAX_IMPORTS)),
        }
    }

    pub fn with_github_token(mut self, token: Option<String>) -> Self {
        self.github_token = token.filter(|token| !token.is_empty()).map(Into::into);
        self
    }
}

pub fn router(state: AppState, web_dir: &Path) -> Router {
    let protected = Router::new()
        .route("/session", get(|| async { StatusCode::NO_CONTENT }))
        .route("/designs", get(designs::list).post(designs::create))
        .route("/designs/import", post(designs::import))
        .route(
            "/designs/{id}",
            get(designs::read)
                .put(designs::update)
                .delete(designs::delete),
        )
        .layer(DefaultBodyLimit::max(MAX_DOCUMENT_BYTES))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth::require_session,
        ));

    let api = Router::new()
        .route("/login", post(auth::login))
        .route("/logout", post(auth::logout))
        .merge(protected)
        .fallback(|| async { ApiError::NotFound })
        .layer(cache_control("no-store"));

    // Vite puts a content hash into every file name below /assets.
    let assets = Router::new()
        .fallback_service(ServeDir::new(web_dir.join("assets")))
        .layer(cache_control("public, max-age=31536000, immutable"));

    let pages = Router::new()
        .fallback_service(
            ServeDir::new(web_dir).fallback(ServeFile::new(web_dir.join("index.html"))),
        )
        .layer(cache_control("no-cache"));

    Router::new()
        .route("/healthz", get(health))
        .nest("/api", api)
        .nest("/assets", assets)
        .merge(pages)
        .layer(security_header("x-content-type-options", "nosniff"))
        .layer(security_header("referrer-policy", "same-origin"))
        .layer(security_header(
            "content-security-policy",
            "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; \
             frame-ancestors 'none'; base-uri 'none'; form-action 'self'",
        ))
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn health(State(state): State<AppState>) -> Result<StatusCode, ApiError> {
    sqlx::query("select 1").execute(&state.pool).await?;
    Ok(StatusCode::NO_CONTENT)
}

fn cache_control(value: &'static str) -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::overriding(header::CACHE_CONTROL, HeaderValue::from_static(value))
}

fn security_header(name: &'static str, value: &'static str) -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::overriding(
        header::HeaderName::from_static(name),
        HeaderValue::from_static(value),
    )
}
