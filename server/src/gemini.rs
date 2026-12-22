//! The part of the Gemini API that the AI in the app needs.
//! https://ai.google.dev/api/generate-content

use std::time::Duration;

use reqwest::{Client, StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::time::sleep;

pub const DEFAULT_URL: &str = "https://generativelanguage.googleapis.com";
/// Good at long work with tools, and also available without billing.
pub const DEFAULT_MODEL: &str = "gemini-3.8-flash";

const MAX_OUTPUT_TOKENS: u32 = 32_000;
const TIMEOUT: Duration = Duration::from_secs(300);
/// Waiting times before a request is sent again when Google is busy.
const RETRY_DELAYS: [Duration; 2] = [Duration::from_secs(2), Duration::from_secs(10)];

#[derive(Clone)]
pub struct Gemini {
    client: Client,
    key: String,
    model: String,
    base_url: String,
}

pub enum Error {
    /// The key is missing rights or is wrong.
    Key,
    UnknownModel,
    /// Too many requests or no credit.
    Quota,
    Rejected,
    Unreachable,
}

#[derive(Default)]
pub struct Usage {
    pub input_tokens: i64,
    pub output_tokens: i64,
}

/// One message of the model.
pub struct Reply {
    /// Has to be sent back unchanged, because it carries signatures of what the model thought.
    pub content: Value,
    pub text: String,
    pub calls: Vec<Call>,
    /// For example `STOP`, `MAX_TOKENS` or `SAFETY`.
    pub finish_reason: String,
    pub usage: Usage,
}

pub struct Call {
    pub id: Option<String>,
    pub name: String,
    pub args: Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
struct Response {
    candidates: Vec<Candidate>,
    prompt_feedback: PromptFeedback,
    usage_metadata: UsageMetadata,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Candidate {
    content: Value,
    finish_reason: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct PromptFeedback {
    block_reason: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct UsageMetadata {
    prompt_token_count: i64,
    candidates_token_count: i64,
    thoughts_token_count: i64,
}

impl Gemini {
    pub fn new(key: String, model: String, base_url: String) -> anyhow::Result<Self> {
        Ok(Self {
            client: Client::builder().timeout(TIMEOUT).build()?,
            key,
            model,
            base_url,
        })
    }

    /// `tools` are function declarations, `contents` everything that was said so far.
    pub async fn generate(
        &self,
        system: &str,
        tools: &Value,
        contents: &[Value],
    ) -> Result<Reply, Error> {
        let url = format!(
            "{}/v1beta/models/{}:generateContent",
            self.base_url, self.model
        );
        let body = json!({
            "systemInstruction": { "parts": [{ "text": system }] },
            "contents": contents,
            "tools": [{ "functionDeclarations": tools }],
            "generationConfig": { "maxOutputTokens": MAX_OUTPUT_TOKENS },
            // Google does not have to keep designs for its logs.
            "store": false,
        });
        let mut delays = RETRY_DELAYS.iter();
        loop {
            let error = match self.send(&url, &body).await {
                Ok(response) => return Ok(read(response)),
                Err(error) => error,
            };
            match (&error, delays.next()) {
                (Error::Unreachable | Error::Quota, Some(delay)) => sleep(*delay).await,
                _ => return Err(error),
            }
        }
    }

    async fn send(&self, url: &str, body: &Value) -> Result<Response, Error> {
        let unreachable = |error: reqwest::Error| {
            tracing::error!(%error, "Gemini API is not reachable");
            Error::Unreachable
        };
        let response = self
            .client
            .post(url)
            .header("x-goog-api-key", &self.key)
            .json(body)
            .send()
            .await
            .map_err(unreachable)?;
        let status = response.status();
        if status.is_success() {
            return response.json().await.map_err(unreachable);
        }
        let detail = response.text().await.unwrap_or_default();
        tracing::error!(%status, detail, "Gemini API request failed");
        Err(match status {
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Error::Key,
            // A wrong key is a bad request for this API.
            StatusCode::BAD_REQUEST if detail.contains("API_KEY_INVALID") => Error::Key,
            StatusCode::NOT_FOUND => Error::UnknownModel,
            StatusCode::TOO_MANY_REQUESTS | StatusCode::PAYMENT_REQUIRED => Error::Quota,
            status if status.is_server_error() => Error::Unreachable,
            _ => Error::Rejected,
        })
    }
}

fn read(response: Response) -> Reply {
    let usage = Usage {
        input_tokens: response.usage_metadata.prompt_token_count,
        output_tokens: response.usage_metadata.candidates_token_count
            + response.usage_metadata.thoughts_token_count,
    };
    let candidate = response.candidates.into_iter().next().unwrap_or(Candidate {
        finish_reason: response.prompt_feedback.block_reason,
        ..Candidate::default()
    });
    let mut text = String::new();
    let mut calls = Vec::new();
    for part in candidate.content["parts"].as_array().into_iter().flatten() {
        if let Some(call) = part.get("functionCall") {
            calls.push(Call {
                id: call["id"].as_str().map(Into::into),
                name: call["name"].as_str().unwrap_or_default().into(),
                args: call.get("args").cloned().unwrap_or_else(|| json!({})),
            });
        } else if part["thought"] != json!(true) {
            text.push_str(part["text"].as_str().unwrap_or_default());
        }
    }
    Reply {
        content: candidate.content,
        text,
        calls,
        finish_reason: candidate.finish_reason,
        usage,
    }
}
