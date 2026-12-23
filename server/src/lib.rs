mod actions;
mod assist;
mod auth;
mod build;
mod designs;
mod engine;
mod error;
mod gemini;
mod mcp;
mod password;
mod reports;
mod sharing;
mod tokens;
mod users;

use std::{path::Path, sync::Arc};

use axum::{
    Router,
    extract::{DefaultBodyLimit, State},
    http::{HeaderValue, StatusCode, header},
    middleware,
    routing::{any_service, delete, get, patch, post, put},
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

pub use actions::{Actions, DEFAULT_URL as GITHUB_URL};
pub use assist::Assistant;
pub use auth::ensure_admin_password;
pub use engine::Engine;
use error::ApiError;
pub use gemini::{DEFAULT_MODEL as DEFAULT_GEMINI_MODEL, DEFAULT_URL as GEMINI_URL};
use password::Passwords;
use tokens::Purpose;

/// An import can hold up to about 100 MB in memory, so only a few run at once.
const MAX_IMPORTS: usize = 2;
const MAX_DOCUMENT_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone)]
pub struct AppState {
    pool: PgPool,
    passwords: Passwords,
    schema: Arc<Validator>,
    secure_cookies: bool,
    /// Lets imports read private repositories and raises the rate limit of GitHub.
    github_token: Option<Arc<str>>,
    imports: Arc<Semaphore>,
    engine: Engine,
    assistant: Option<Assistant>,
    actions: Option<Actions>,
}

impl AppState {
    pub fn new(pool: PgPool, secure_cookies: bool, engine: Engine) -> Self {
        let schema = serde_json::from_str(include_str!("../../schema/design.schema.json"))
            .expect("design schema is valid JSON");
        Self {
            pool,
            passwords: Passwords::new(),
            schema: Arc::new(
                jsonschema::validator_for(&schema).expect("design schema is a valid JSON Schema"),
            ),
            secure_cookies,
            github_token: None,
            imports: Arc::new(Semaphore::new(MAX_IMPORTS)),
            engine,
            assistant: None,
            actions: None,
        }
    }

    pub fn with_github_token(mut self, token: Option<String>) -> Self {
        self.github_token = token.filter(|token| !token.is_empty()).map(Into::into);
        self
    }

    pub fn with_assistant(mut self, assistant: Option<Assistant>) -> Self {
        self.assistant = assistant;
        self
    }

    pub fn with_actions(mut self, actions: Option<Actions>) -> Self {
        self.actions = actions;
        self
    }
}

pub fn router(state: AppState, web_dir: &Path) -> Router {
    let admin = Router::new()
        .route("/users", get(users::list).post(users::create))
        .route("/users/{id}", patch(users::change))
        .route(
            "/users/{id}/password-link",
            post(users::create_password_link),
        )
        .route_layer(middleware::from_fn(auth::require_admin));

    let protected = Router::new()
        .merge(admin)
        .route("/session", get(auth::session))
        .route("/account/name", put(auth::rename))
        .route("/account/password", put(auth::change_password))
        .route("/designs", get(designs::list).post(designs::create))
        .route("/designs/import", post(designs::import))
        .route("/designs/scan", post(designs::scan))
        .route(
            "/designs/{id}",
            get(designs::read)
                .put(designs::update)
                .delete(designs::delete),
        )
        .route("/account/tokens", get(tokens::list).post(tokens::create))
        .route("/account/tokens/{id}", delete(tokens::remove))
        .route("/designs/{id}/version", get(designs::version))
        .route("/designs/{id}/assist", post(assist::ask))
        .route(
            "/designs/{id}/build",
            get(build::read).put(build::set_release),
        )
        .route(
            "/designs/{id}/build/run",
            get(actions::read).post(actions::start),
        )
        .route(
            "/designs/{id}/build/tasks/{task_id}",
            patch(build::set_status),
        )
        .route(
            "/designs/{id}/build/questions/{question_id}",
            put(build::set_answer),
        )
        .route("/designs/{id}/sharing", get(sharing::read))
        .route("/designs/{id}/shares", put(sharing::set_share))
        .route(
            "/designs/{id}/shares/{user_id}",
            delete(sharing::remove_share),
        )
        .route(
            "/designs/{id}/public-link",
            put(sharing::create_public_link).delete(sharing::remove_public_link),
        )
        .layer(DefaultBodyLimit::max(MAX_DOCUMENT_BYTES))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth::require_session,
        ));

    let api = Router::new()
        .route("/login", post(auth::login))
        .route("/logout", post(auth::logout))
        .route(
            "/password-links/{token}",
            get(auth::read_password_link).post(auth::use_password_link),
        )
        .route("/public/{token}", get(sharing::read_public))
        .merge(protected)
        .route(
            "/test-report",
            post(reports::receive)
                .layer(DefaultBodyLimit::max(MAX_DOCUMENT_BYTES))
                .layer(middleware::from_fn_with_state(
                    (state.clone(), Purpose::Test),
                    tokens::require_token,
                )),
        )
        .fallback(|| async { ApiError::NotFound })
        .layer(cache_control("no-store"));

    let with_key =
        |purpose| middleware::from_fn_with_state((state.clone(), purpose), tokens::require_token);
    let server = mcp::Server {
        state: state.clone(),
    };
    let builder = build::Server {
        state: state.clone(),
    };
    let mcp = Router::new()
        .route(
            "/mcp",
            any_service(mcp::service(server)).layer(with_key(Purpose::Design)),
        )
        .route(
            "/mcp/build",
            any_service(mcp::service(builder)).layer(with_key(Purpose::Build)),
        )
        .layer(DefaultBodyLimit::max(MAX_DOCUMENT_BYTES));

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
        .merge(mcp)
        .nest("/assets", assets)
        .merge(pages)
        .layer(security_header("x-content-type-options", "nosniff"))
        .layer(security_header("referrer-policy", "same-origin"))
        // Browsers ignore it on plain http, so it does not get in the way of local development.
        .layer(security_header(
            "strict-transport-security",
            "max-age=31536000",
        ))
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
