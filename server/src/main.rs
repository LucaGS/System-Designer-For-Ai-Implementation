use std::{
    env,
    net::Ipv4Addr,
    path::PathBuf,
    time::{Duration, Instant},
};

use anyhow::{Context, bail};
use server::{AppState, router};
use sqlx::{PgPool, postgres::PgPoolOptions};
use tokio::{net::TcpListener, signal, time::sleep};
use tracing_subscriber::EnvFilter;

const MIN_PASSWORD_CHARS: usize = 12;
const DATABASE_WAIT: Duration = Duration::from_secs(60);

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let database_url = env::var("DATABASE_URL").context("DATABASE_URL is not set")?;
    let password = env::var("APP_PASSWORD").context("APP_PASSWORD is not set")?;
    if password.chars().count() < MIN_PASSWORD_CHARS {
        bail!("APP_PASSWORD needs at least {MIN_PASSWORD_CHARS} characters");
    }
    let port = match env::var("PORT") {
        Ok(port) => port.parse().context("PORT is not a valid port")?,
        Err(_) => 8080,
    };
    let web_dir = PathBuf::from(env::var("WEB_DIR").unwrap_or_else(|_| "../web/dist".into()));
    // Browsers drop Secure cookies on plain http, so local development has to opt out.
    let secure_cookies = env::var("INSECURE_COOKIES").as_deref() != Ok("1");

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect_lazy(&database_url)
        .context("DATABASE_URL is not valid")?;
    wait_for_database(&pool).await?;
    sqlx::migrate!().run(&pool).await?;

    let state = AppState::new(pool, &password, secure_cookies)
        .with_github_token(env::var("GITHUB_TOKEN").ok());
    let app = router(state, &web_dir);
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).await?;
    tracing::info!("listening on port {port}");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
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
