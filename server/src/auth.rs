use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::{
    Json,
    extract::{Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use uuid::Uuid;

use crate::{AppState, error::ApiError};

const COOKIE: &str = "session";
const SESSION_DAYS: i32 = 30;
const MAX_FAILURES: u32 = 10;
const FAILURE_WINDOW: Duration = Duration::from_secs(60);

/// The signed-in user, available to every handler behind `require_session`.
#[derive(Clone, Copy)]
pub struct UserId(pub Uuid);

/// Compares passwords and slows down guessing. The limit is global because there is one password.
pub struct PasswordCheck {
    hash: [u8; 32],
    failures: Mutex<(Instant, u32)>,
}

impl PasswordCheck {
    pub fn new(password: &str) -> Self {
        Self {
            hash: sha256(password),
            failures: Mutex::new((Instant::now(), 0)),
        }
    }

    fn verify(&self, candidate: &str) -> Result<(), ApiError> {
        let mut failures = self.failures.lock().unwrap_or_else(|e| e.into_inner());
        if failures.0.elapsed() >= FAILURE_WINDOW {
            *failures = (Instant::now(), 0);
        }
        if failures.1 >= MAX_FAILURES {
            return Err(ApiError::TooManyAttempts);
        }
        if sha256(candidate).ct_eq(&self.hash).into() {
            return Ok(());
        }
        failures.1 += 1;
        Err(ApiError::WrongPassword)
    }
}

#[derive(Deserialize)]
pub struct Login {
    password: String,
}

pub async fn login(
    State(state): State<AppState>,
    Json(login): Json<Login>,
) -> Result<Response, ApiError> {
    state.password.verify(&login.password)?;

    let token = hex(&rand::random::<[u8; 32]>());
    sqlx::query("delete from sessions where expires_at < now()")
        .execute(&state.pool)
        .await?;
    sqlx::query(
        "insert into sessions (token_hash, user_id, expires_at)
         select $1, id, now() + make_interval(days => $2) from users where name = 'owner'",
    )
    .bind(sha256(&token).as_slice())
    .bind(SESSION_DAYS)
    .execute(&state.pool)
    .await?;

    let max_age = i64::from(SESSION_DAYS) * 24 * 60 * 60;
    Ok(with_cookie(&state, &token, max_age))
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

pub async fn require_session(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let token = session_token(request.headers()).ok_or(ApiError::Unauthorized)?;
    let user_id = sqlx::query_scalar(
        "select user_id from sessions where token_hash = $1 and expires_at > now()",
    )
    .bind(sha256(token).as_slice())
    .fetch_optional(&state.pool)
    .await?
    .ok_or(ApiError::Unauthorized)?;
    request.extensions_mut().insert(UserId(user_id));
    Ok(next.run(request).await)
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

fn sha256(text: &str) -> [u8; 32] {
    Sha256::digest(text.as_bytes()).into()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
