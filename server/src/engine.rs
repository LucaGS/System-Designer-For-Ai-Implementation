//! Runs the rules, the export and the tools for AIs. They are written in TypeScript, because the
//! editor needs the same code, see web/src/engine.ts.

use std::{
    collections::HashMap,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

use anyhow::Context as _;
use jsonschema::Validator;
use rquickjs::{CatchResultExt, Context, Function, Object, Runtime};
use serde::Deserialize;
use serde_json::Value;
use tokio::sync::Semaphore;

const MEMORY_LIMIT: usize = 512 * 1024 * 1024;
const STACK_LIMIT: usize = 1024 * 1024;
const TIME_LIMIT: Duration = Duration::from_secs(10);
/// More calls at once wait, so that one busy program cannot take all memory.
const MAX_PARALLEL_CALLS: usize = 4;

#[derive(Clone)]
pub struct Engine(Arc<Inner>);

struct Inner {
    source: String,
    tools: Vec<Tool>,
    validators: HashMap<String, Validator>,
    calls: Arc<Semaphore>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tool {
    pub name: String,
    pub title: String,
    pub description: String,
    pub input_schema: Value,
    pub read_only: bool,
}

pub struct Outcome {
    /// Missing if the call changed nothing.
    pub design: Option<Value>,
    pub result: Value,
}

/// Why a call failed, written for the AI that made it.
pub struct Failure(pub String);

#[derive(Deserialize)]
struct Answer {
    design: Option<Value>,
    result: Option<Value>,
    error: Option<String>,
}

impl Engine {
    /// `file` is what `npm run build` creates in web/dist-engine.
    pub fn load(file: &Path) -> anyhow::Result<Self> {
        let source = std::fs::read_to_string(file).with_context(|| {
            format!("cannot read {}, run `npm run build` in web", file.display())
        })?;
        let tools: Vec<Tool> = serde_json::from_str(&run(&source, "tools", &[])?)?;
        let validators = tools
            .iter()
            .map(|tool| {
                let validator = jsonschema::validator_for(&tool.input_schema)
                    .map_err(|error| anyhow::anyhow!("schema of {}: {error}", tool.name))?;
                Ok((tool.name.clone(), validator))
            })
            .collect::<anyhow::Result<_>>()?;
        Ok(Self(Arc::new(Inner {
            source,
            tools,
            validators,
            calls: Arc::new(Semaphore::new(MAX_PARALLEL_CALLS)),
        })))
    }

    pub fn tools(&self) -> &[Tool] {
        &self.0.tools
    }

    /// The files and tasks that Claude Code gets from a design.
    pub async fn release(&self, design: &Value) -> Result<Value, Failure> {
        let outcome = self.answer("release", vec![design.to_string()]).await?;
        Ok(outcome.result)
    }

    pub async fn call(&self, design: &Value, name: &str, args: &Value) -> Result<Outcome, Failure> {
        let validator = self
            .0
            .validators
            .get(name)
            .ok_or_else(|| Failure(format!("Es gibt kein Werkzeug {name}.")))?;
        if let Err(error) = validator.validate(args) {
            return Err(Failure(format!(
                "Die Angaben passen nicht zum Schema, Stelle „{}“: {error}",
                error.instance_path()
            )));
        }
        let input = vec![design.to_string(), name.to_owned(), args.to_string()];
        self.answer("call", input).await
    }

    async fn answer(&self, function: &'static str, input: Vec<String>) -> Result<Outcome, Failure> {
        let engine = self.0.clone();
        let permit = engine.calls.clone().acquire_owned().await;
        let answer = tokio::task::spawn_blocking(move || {
            // Held by the task itself: it keeps running when the client disconnects.
            let _permit = permit;
            let answer = run(&engine.source, function, &input)?;
            Ok::<Answer, anyhow::Error>(serde_json::from_str(&answer)?)
        })
        .await
        .unwrap_or_else(|error| std::panic::resume_unwind(error.into_panic()));
        match answer {
            Ok(Answer {
                error: Some(error), ..
            }) => Err(Failure(error)),
            Ok(Answer { design, result, .. }) => Ok(Outcome {
                design,
                result: result.unwrap_or_default(),
            }),
            Err(error) => {
                tracing::error!(%error, function, "engine failed");
                Err(Failure("Im Werkzeug ist ein Fehler aufgetreten.".into()))
            }
        }
    }
}

/// Every call gets a fresh engine, so nothing of one design can end up in another.
fn run(source: &str, function: &str, args: &[String]) -> anyhow::Result<String> {
    let runtime = Runtime::new()?;
    runtime.set_memory_limit(MEMORY_LIMIT);
    runtime.set_max_stack_size(STACK_LIMIT);
    let deadline = Instant::now() + TIME_LIMIT;
    runtime.set_interrupt_handler(Some(Box::new(move || Instant::now() > deadline)));
    let context = Context::full(&runtime)?;
    context.with(|ctx| {
        let result = (|| {
            ctx.eval::<(), _>(source)?;
            let engine: Object = ctx.globals().get("engine")?;
            let function: Function = engine.get(function)?;
            match args {
                [] => function.call::<_, String>(()),
                [design] => function.call((design.as_str(),)),
                [design, name, args] => {
                    function.call((design.as_str(), name.as_str(), args.as_str()))
                }
                _ => unreachable!("functions of the engine take none, one or three arguments"),
            }
        })();
        result
            .catch(&ctx)
            .map_err(|error| anyhow::anyhow!("{error}"))
    })
}
