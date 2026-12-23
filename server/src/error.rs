use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};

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
    /// The design still misses something. The text says where to look.
    NotReleasable(String),
    /// Only the person who released a design answers questions about it.
    NotReleaser,
    /// Claude Code only builds what the person who starts it has released.
    NothingReleased,
    /// GitHub did not do what the app asked for.
    Github(&'static str),
    /// A test report that cannot be read.
    InvalidReport(String),
    Import(importer::github::Error),
    /// The server has no API key.
    AiMissing,
    AiLimit,
    AiTooLarge(&'static str),
    Ai(&'static str),
    Internal(sqlx::Error),
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        Self::Internal(error)
    }
}

impl ApiError {
    /// What the browser gets, also when an error happens in the middle of a stream.
    pub fn body(self) -> Value {
        self.into_parts().1
    }

    fn into_parts(self) -> (StatusCode, Value) {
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
            Self::NotReleasable(message) => {
                (StatusCode::UNPROCESSABLE_ENTITY, "not_releasable", message)
            }
            Self::NotReleaser => (
                StatusCode::FORBIDDEN,
                "not_releaser",
                "Rückfragen beantwortet nur, wer den Stand freigegeben hat.".into(),
            ),
            Self::NothingReleased => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "nothing_released",
                "Gib den Stand zuerst selbst frei.".into(),
            ),
            Self::Github(message) => (StatusCode::BAD_GATEWAY, "github_failed", message.into()),
            Self::InvalidReport(message) => {
                (StatusCode::UNPROCESSABLE_ENTITY, "invalid_report", message)
            }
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
            Self::AiMissing => (
                StatusCode::SERVICE_UNAVAILABLE,
                "ai_missing",
                "Die KI ist auf diesem Server nicht eingerichtet.".into(),
            ),
            Self::AiLimit => (
                StatusCode::TOO_MANY_REQUESTS,
                "ai_limit",
                "Du hast die Zahl der KI-Anfragen für 24 Stunden erreicht.".into(),
            ),
            Self::AiTooLarge(message) => (
                StatusCode::PAYLOAD_TOO_LARGE,
                "ai_too_large",
                message.into(),
            ),
            Self::Ai(message) => (StatusCode::BAD_GATEWAY, "ai_failed", message.into()),
            Self::Internal(error) => {
                tracing::error!(%error, "database error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal",
                    "Auf dem Server ist ein Fehler aufgetreten.".into(),
                )
            }
        };
        (
            status,
            json!({ "error": { "code": code, "message": message } }),
        )
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, body) = self.into_parts();
        (status, Json(body)).into_response()
    }
}
