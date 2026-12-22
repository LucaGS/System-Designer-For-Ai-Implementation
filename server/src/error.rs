use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;

pub enum ApiError {
    Unauthorized,
    Forbidden,
    WrongLogin,
    WrongPassword,
    PasswordLength,
    LinkExpired,
    InvalidName,
    NameTaken,
    OwnAccount,
    UnknownUser,
    AlreadyOwner,
    TooManyAttempts,
    NotFound,
    Conflict,
    InvalidDocument(String),
    Import(importer::github::Error),
    Internal(sqlx::Error),
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        Self::Internal(error)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, message) = match self {
            Self::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                "Melde dich an, um weiterzuarbeiten.".into(),
            ),
            Self::Forbidden => (
                StatusCode::FORBIDDEN,
                "forbidden",
                "Dafür fehlt dir die Berechtigung.".into(),
            ),
            Self::WrongLogin => (
                StatusCode::UNAUTHORIZED,
                "wrong_login",
                "Name oder Passwort stimmt nicht.".into(),
            ),
            Self::WrongPassword => (
                StatusCode::UNAUTHORIZED,
                "wrong_password",
                "Das Passwort stimmt nicht.".into(),
            ),
            Self::PasswordLength => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "password_length",
                "Das Passwort braucht 12 bis 200 Zeichen.".into(),
            ),
            Self::LinkExpired => (
                StatusCode::NOT_FOUND,
                "link_expired",
                "Dieser Link ist abgelaufen oder wurde schon benutzt. Bitte um einen neuen.".into(),
            ),
            Self::InvalidName => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "invalid_name",
                "Der Name braucht 1 bis 40 Zeichen.".into(),
            ),
            Self::NameTaken => (
                StatusCode::CONFLICT,
                "name_taken",
                "Diesen Namen gibt es schon.".into(),
            ),
            Self::OwnAccount => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "own_account",
                "Das geht nicht mit deinem eigenen Konto.".into(),
            ),
            Self::UnknownUser => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "unknown_user",
                "Es gibt kein Konto mit diesem Namen.".into(),
            ),
            Self::AlreadyOwner => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "already_owner",
                "Dieser Person gehört der Entwurf bereits.".into(),
            ),
            Self::TooManyAttempts => (
                StatusCode::TOO_MANY_REQUESTS,
                "too_many_attempts",
                "Zu viele Fehlversuche. Warte eine Minute und versuche es dann erneut.".into(),
            ),
            Self::NotFound => (
                StatusCode::NOT_FOUND,
                "not_found",
                "Das gibt es nicht oder nicht mehr.".into(),
            ),
            Self::Conflict => (
                StatusCode::CONFLICT,
                "conflict",
                "Der Entwurf wurde inzwischen an anderer Stelle geändert.".into(),
            ),
            Self::InvalidDocument(detail) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "invalid_document",
                format!("Der Entwurf hat nicht die erwartete Form: {detail}"),
            ),
            Self::Import(error) => {
                use importer::github::Error;
                let status = match error {
                    Error::InvalidUrl | Error::NotFound | Error::Archive(_) => {
                        StatusCode::UNPROCESSABLE_ENTITY
                    }
                    _ => StatusCode::BAD_GATEWAY,
                };
                (status, "import_failed", error.to_string())
            }
            Self::Internal(error) => {
                tracing::error!(%error, "database error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal",
                    "Auf dem Server ist ein Fehler aufgetreten.".into(),
                )
            }
        };
        let body = json!({ "error": { "code": code, "message": message } });
        (status, Json(body)).into_response()
    }
}
