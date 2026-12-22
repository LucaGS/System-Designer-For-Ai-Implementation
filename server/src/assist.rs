//! The AI in the app. It builds on a copy of the design with the same tools as the MCP server, and
//! the user decides in the editor whether to keep the result. See docs/ki-und-mcp.md.

use std::{convert::Infallible, time::Duration};

use axum::{
    Extension, Json,
    extract::{Path, State},
    response::sse::{Event, KeepAlive, Sse},
};
use futures_util::{Stream, stream};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgPool, types::Json as Jsonb};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::{
    AppState,
    auth::User,
    designs,
    engine::{Engine, Failure},
    error::ApiError,
    gemini::{Call, Error, Gemini, Usage},
    sharing::{self, Access},
};

/// Enough to build a large design, and an end for a model that goes round in circles.
const MAX_ROUNDS: usize = 40;
/// About 130,000 tokens, which are sent again in every round.
const MAX_DESIGN_BYTES: usize = 400_000;
const MAX_CHAT_BYTES: usize = 60_000;
/// Proxies close connections on which nothing happens for a while.
const PING_INTERVAL: Duration = Duration::from_secs(15);
const ASK_USER: &str = "ask_user";

/// Access to the AI. Missing without an API key.
#[derive(Clone)]
pub struct Assistant {
    gemini: Gemini,
    daily_limit: i64,
}

impl Assistant {
    pub fn new(
        key: String,
        model: String,
        base_url: String,
        daily_limit: i64,
    ) -> anyhow::Result<Self> {
        Ok(Self {
            gemini: Gemini::new(key, model, base_url)?,
            daily_limit,
        })
    }
}

#[derive(Deserialize)]
pub struct Ask {
    message: String,
    /// The version that the editor shows.
    version: i64,
    /// What was said before, from old to new.
    #[serde(default)]
    history: Vec<Turn>,
    /// ID of what the user looks at.
    #[serde(default)]
    place: String,
}

#[derive(Deserialize)]
struct Turn {
    role: Role,
    text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Role {
    User,
    Assistant,
}

#[derive(Serialize)]
struct Answer {
    reply: String,
    questions: Vec<Value>,
    /// The changed copy. Missing if the AI changed nothing.
    design: Option<Value>,
    /// The calls that led to it, to repeat them on a design that was edited in the meantime.
    calls: Vec<Value>,
}

/// Answers with an event stream, because building a design takes minutes. It has any number of
/// `step` events with what the AI is doing, and then one `answer` or `error`.
pub async fn ask(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
    Json(ask): Json<Ask>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, ApiError> {
    sharing::require(&state, &user, id, Access::Editor).await?;
    let assistant = state.assistant.clone().ok_or(ApiError::AiMissing)?;
    let Jsonb(design): Jsonb<Value> =
        sqlx::query_scalar("select document from designs where id = $1 and version = $2")
            .bind(id)
            .bind(ask.version)
            .fetch_optional(&state.pool)
            .await?
            .ok_or(ApiError::Conflict)?;
    let contents = open_conversation(&design, ask)?;
    let request_id = reserve(&state.pool, user.id, assistant.daily_limit).await?;

    let (events, receiver) = mpsc::channel(8);
    tokio::spawn(async move {
        let work = work(
            &state,
            &assistant.gemini,
            request_id,
            design,
            contents,
            &events,
        );
        // Without a listener, nobody would see the answer that is being paid for.
        let result = tokio::select! {
            result = work => result,
            () = events.closed() => return,
        };
        let event = match result {
            Ok(answer) => Event::default()
                .event("answer")
                .data(json!(answer).to_string()),
            Err(error) => Event::default()
                .event("error")
                .data(error.body().to_string()),
        };
        let _ = events.send(event).await;
    });
    let events = stream::unfold(receiver, |mut receiver| async {
        let event = receiver.recv().await?;
        Some((Ok(event), receiver))
    });
    Ok(Sse::new(events).keep_alive(KeepAlive::new().interval(PING_INTERVAL)))
}

fn open_conversation(design: &Value, ask: Ask) -> Result<Vec<Value>, ApiError> {
    let mut design = design.clone();
    if let Some(design) = design.as_object_mut() {
        // Only the editor needs these.
        design.remove("views");
        design.remove("counters");
    }
    let design = design.to_string();
    if design.len() > MAX_DESIGN_BYTES {
        return Err(ApiError::AiTooLarge("Der Entwurf ist für die KI zu groß."));
    }
    let chat: usize = ask.history.iter().map(|turn| turn.text.len()).sum();
    if chat + ask.message.len() + ask.place.len() > MAX_CHAT_BYTES {
        return Err(ApiError::AiTooLarge(
            "Das Gespräch ist zu lang. Beginne ein neues, der Entwurf bleibt erhalten.",
        ));
    }
    let current = format!(
        "<entwurf>\n{design}\n</entwurf>\n<geoeffnet>{}</geoeffnet>\n<nachricht>\n{}\n</nachricht>",
        ask.place, ask.message
    );
    let past = ask.history.into_iter().map(|Turn { role, text }| {
        let role = match role {
            Role::User => "user",
            Role::Assistant => "model",
        };
        json!({ "role": role, "parts": [{ "text": text }] })
    });
    Ok(past
        .chain([json!({ "role": "user", "parts": [{ "text": current }] })])
        .collect())
}

/// Counts the request before it runs, so that many at once cannot get around the limit.
async fn reserve(pool: &PgPool, user_id: Uuid, daily_limit: i64) -> Result<Uuid, ApiError> {
    let mut transaction = pool.begin().await?;
    sqlx::query("select 1 from users where id = $1 for update")
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
    let id = sqlx::query_scalar(
        "insert into ai_requests (user_id)
         select $1 where (
             select count(*) from ai_requests
             where user_id = $1 and created_at > now() - interval '24 hours'
         ) < $2
         returning id",
    )
    .bind(user_id)
    .bind(daily_limit)
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or(ApiError::AiLimit)?;
    transaction.commit().await?;
    Ok(id)
}

/// Lets the model call tools until it has nothing left to do.
async fn work(
    state: &AppState,
    gemini: &Gemini,
    request_id: Uuid,
    original: Value,
    mut contents: Vec<Value>,
    events: &mpsc::Sender<Event>,
) -> Result<Answer, ApiError> {
    let system = concat!(
        include_str!("ai_guide.md"),
        "\n",
        include_str!("assist_prompt.md")
    );
    let tools = declarations(&state.engine);
    let mut draft = Draft {
        engine: &state.engine,
        design: original,
        changed: false,
        questions: Vec::new(),
        calls: Vec::new(),
    };
    let mut total = Usage::default();
    let mut failed_calls = 0;

    for round in 0..MAX_ROUNDS {
        let reply = match gemini.generate(system, &tools, &contents).await {
            Ok(reply) => reply,
            Err(error) => {
                if round == 0 {
                    // A question that was never answered does not count.
                    sqlx::query("delete from ai_requests where id = $1")
                        .bind(request_id)
                        .execute(&state.pool)
                        .await?;
                }
                return Err(explain(error));
            }
        };
        total.input_tokens += reply.usage.input_tokens;
        total.output_tokens += reply.usage.output_tokens;
        sqlx::query("update ai_requests set input_tokens = $2, output_tokens = $3 where id = $1")
            .bind(request_id)
            .bind(total.input_tokens)
            .bind(total.output_tokens)
            .execute(&state.pool)
            .await?;

        if reply.calls.is_empty() {
            match reply.finish_reason.as_str() {
                "STOP" if !reply.text.trim().is_empty() || draft.changed => {}
                "MALFORMED_FUNCTION_CALL" | "STOP" if failed_calls < 2 => {
                    failed_calls += 1;
                    continue;
                }
                "MAX_TOKENS" => {
                    return Err(ApiError::Ai(
                        "Die Antwort wurde zu lang. Frage nach einem kleineren Teil des Entwurfs.",
                    ));
                }
                "SAFETY" | "PROHIBITED_CONTENT" | "BLOCKLIST" => {
                    return Err(ApiError::Ai(
                        "Die KI hat diese Anfrage abgelehnt. Formuliere sie anders.",
                    ));
                }
                reason => {
                    tracing::error!(reason, "Gemini gave no answer");
                    return Err(ApiError::Ai(
                        "Die KI hat keine verwendbare Antwort gegeben. Versuche es noch einmal.",
                    ));
                }
            }
            // The tools keep the form of a design, this makes sure that it can be saved.
            designs::validate(state, &draft.design)?;
            tracing::info!(
                rounds = round + 1,
                total.input_tokens,
                total.output_tokens,
                "AI request"
            );
            return Ok(Answer {
                reply: reply.text.trim().into(),
                questions: draft.questions,
                design: draft.changed.then_some(draft.design),
                calls: draft.calls,
            });
        }

        contents.push(reply.content);
        let mut results = Vec::new();
        for call in reply.calls {
            let title = state
                .engine
                .tools()
                .iter()
                .find(|tool| tool.name == call.name);
            if let Some(tool) = title {
                let _ = events
                    .send(
                        Event::default()
                            .event("step")
                            .data(json!(tool.title).to_string()),
                    )
                    .await;
            }
            results.push(draft.answer(call).await);
        }
        contents.push(json!({ "role": "user", "parts": results }));
    }
    Err(ApiError::Ai(
        "Die KI ist nicht fertig geworden. Teile die Aufgabe in kleinere Schritte.",
    ))
}

/// The copy of the design on which the AI works.
struct Draft<'a> {
    engine: &'a Engine,
    design: Value,
    changed: bool,
    questions: Vec<Value>,
    calls: Vec<Value>,
}

impl Draft<'_> {
    async fn answer(&mut self, Call { id, name, args }: Call) -> Value {
        let response = if name == ASK_USER {
            self.questions
                .extend(args["questions"].as_array().into_iter().flatten().cloned());
            json!({ "result": "Der Nutzer sieht die Fragen, sobald du fertig bist." })
        } else {
            match self.engine.call(&self.design, &name, &args).await {
                Ok(outcome) => {
                    if let Some(design) = outcome.design {
                        self.design = design;
                        self.changed = true;
                        self.calls.push(json!({ "name": name, "args": args }));
                    }
                    json!({ "result": outcome.result })
                }
                Err(Failure(message)) => json!({ "error": message }),
            }
        };
        let mut result = json!({ "name": name, "response": response });
        if let Some(id) = id {
            result["id"] = json!(id);
        }
        json!({ "functionResponse": result })
    }
}

fn declarations(engine: &Engine) -> Value {
    let mut list: Vec<Value> = engine
        .tools()
        .iter()
        .map(|tool| {
            let mut declaration = json!({ "name": tool.name, "description": tool.description });
            // An object without properties is not a valid parameter for Gemini.
            if tool.input_schema["properties"]
                .as_object()
                .is_some_and(|all| !all.is_empty())
            {
                declaration["parametersJsonSchema"] = tool.input_schema.clone();
            }
            declaration
        })
        .collect();
    list.push(json!({
        "name": ASK_USER,
        "description": "Stellt dem Nutzer Fragen, die er nach deiner Antwort beantwortet.",
        "parametersJsonSchema": {
            "type": "object",
            "properties": {
                "questions": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "question": { "type": "string" },
                            "options": {
                                "type": "array",
                                "items": { "type": "string" },
                                "description": "Zwei bis vier mögliche Antworten, die empfohlene zuerst",
                            },
                            "blocking": {
                                "type": "boolean",
                                "description": "Ob ohne Antwort keine sinnvolle Umsetzung möglich ist",
                            },
                        },
                        "required": ["question", "options", "blocking"],
                    },
                },
            },
            "required": ["questions"],
        },
    }));
    Value::Array(list)
}

fn explain(error: Error) -> ApiError {
    ApiError::Ai(match error {
        Error::Key => {
            "Der Schlüssel für die Gemini API ist ungültig oder gesperrt. Prüfe GEMINI_API_KEY auf dem Server."
        }
        Error::UnknownModel => {
            "Das eingestellte Gemini-Modell gibt es nicht. Prüfe GEMINI_MODEL auf dem Server."
        }
        Error::Quota => {
            "Das Kontingent der Gemini API ist gerade ausgeschöpft. Versuche es später noch einmal oder aktiviere bei Google die Abrechnung."
        }
        Error::Rejected => {
            "Die Gemini API hat die Anfrage nicht angenommen. Der Grund steht im Protokoll des Servers."
        }
        Error::Unreachable => "Die KI ist gerade nicht erreichbar. Versuche es gleich noch einmal.",
    })
}
