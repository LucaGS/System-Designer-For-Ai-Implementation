use std::{
    env,
    net::Ipv4Addr,
    path::PathBuf,
    time::{Duration, Instant},
};

use anyhow::Context;
use server::{
    Actions, AppState, Assistant, DEFAULT_GEMINI_MODEL, Engine, GEMINI_URL, GITHUB_URL,
    ensure_admin_password, router,
};
use sqlx::{PgPool, postgres::PgPoolOptions};
use tokio::{net::TcpListener, signal, time::sleep};
use tracing_subscriber::EnvFilter;

/// Requests per account within 24 hours.
const DEFAULT_AI_DAILY_LIMIT: i64 = 30;
const DATABASE_WAIT: Duration = Duration::from_secs(60);

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,rmcp=warn".into()),
        )
        .init();

    let database_url = env::var("DATABASE_URL").context("DATABASE_URL is not set")?;
    let port = match env::var("PORT") {
        Ok(port) => port.parse().context("PORT is not a valid port")?,
        Err(_) => 8080,
    };
    let web_dir = PathBuf::from(env::var("WEB_DIR").unwrap_or_else(|_| "../web/dist".into()));
    // Browsers drop Secure cookies on plain http, so local development has to opt out.
    let secure_cookies = env::var("INSECURE_COOKIES").as_deref() != Ok("1");

    let engine_file = PathBuf::from(
        env::var("ENGINE_FILE").unwrap_or_else(|_| "../web/dist-engine/engine.js".into()),
    );
    let engine = Engine::load(&engine_file)?;

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect_lazy(&database_url)
        .context("DATABASE_URL is not valid")?;
    wait_for_database(&pool).await?;
    sqlx::migrate!().run(&pool).await?;
    ensure_admin_password(&pool, env::var("APP_PASSWORD").ok().as_deref()).await?;

    let state = AppState::new(pool, secure_cookies, engine)
        .with_github_token(env::var("GITHUB_TOKEN").ok())
        .with_assistant(assistant()?)
        .with_actions(actions()?);
    let app = router(state, &web_dir);
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).await?;
    tracing::info!("listening on port {port}");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

fn setting(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.is_empty())
}

/// Without a token, Claude Code is started on GitHub itself.
fn actions() -> anyhow::Result<Option<Actions>> {
    let url = setting("GITHUB_API_URL").unwrap_or_else(|| GITHUB_URL.into());
    setting("GITHUB_ACTIONS_TOKEN")
        .map(|token| Actions::new(token, url))
        .transpose()
}

/// Without an API key, everything but the AI works.
fn assistant() -> anyhow::Result<Option<Assistant>> {
    let daily_limit = match env::var("AI_DAILY_LIMIT") {
        Ok(limit) => limit.parse().context("AI_DAILY_LIMIT is not a number")?,
        Err(_) => DEFAULT_AI_DAILY_LIMIT,
    };
    let Some(key) = setting("GEMINI_API_KEY") else {
        tracing::info!("the AI is off because GEMINI_API_KEY is not set");
        return Ok(None);
    };
    let model = setting("GEMINI_MODEL").unwrap_or_else(|| DEFAULT_GEMINI_MODEL.into());
    let url = setting("GEMINI_URL").unwrap_or_else(|| GEMINI_URL.into());
    Ok(Some(Assistant::new(key, model, url, daily_limit)?))
}

/// Postgres and its private network can come up later than this server.
async fn wait_for_database(pool: &PgPool) -> anyhow::Result<()> {
    let deadline = Instant::now() + DATABASE_WAIT;
    while let Err(error) = sqlx::query("select 1").execute(pool).await {
        if Instant::now() >= deadline {
            return Err(error).context("cannot connect to Postgres");
        }
        tracing::warn!(%error, "Postgres is not ready yet");
        sleep(Duration::from_secs(1)).await;
    }
    Ok(())
}

async fn shutdown_signal() {
    let mut terminate = signal::unix::signal(signal::unix::SignalKind::terminate())
        .expect("SIGTERM handler can be installed");
    tokio::select! {
        _ = signal::ctrl_c() => {}
        _ = terminate.recv() => {}
    }
}
