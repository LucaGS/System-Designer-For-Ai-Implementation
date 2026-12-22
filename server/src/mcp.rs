//! The MCP server, with which AIs outside of the app work on designs. See docs/ki-und-mcp.md.

use std::sync::Arc;

use axum::http::request::Parts;
use rmcp::{
    ErrorData, RoleServer, ServerHandler,
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
        JsonObject, ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
        Tool, ToolAnnotations,
    },
    service::RequestContext,
    transport::streamable_http_server::{
        StreamableHttpServerConfig, StreamableHttpService, session::never::NeverSessionManager,
    },
};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    AppState,
    designs::{self, Change},
    error::ApiError,
    tokens::Caller,
};

const GUIDE: &str = include_str!("ai_guide.md");

pub type Service<S> = StreamableHttpService<S, NeverSessionManager>;

/// Every request stands on its own, so it does not matter which instance of the server answers.
pub fn service<S: ServerHandler + Clone>(server: S) -> Service<S> {
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        // Guards servers without sign-in against other websites. Here every request needs a key.
        .disable_allowed_hosts();
    StreamableHttpService::new(move || Ok(server.clone()), Arc::default(), config)
}

#[derive(Clone)]
pub struct Server {
    pub state: AppState,
}

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(
                "system-designer",
                env!("CARGO_PKG_VERSION"),
            ))
            .with_instructions(GUIDE)
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let caller = caller(&context)?;
        let mut tools = vec![tool(
            "list_designs",
            "Entwürfe auflisten",
            "Nennt alle Entwürfe, auf die der Schlüssel Zugriff hat, mit ID und Recht.",
            json!({ "type": "object", "properties": {} }),
            true,
        )];
        if caller.design_id.is_none() {
            tools.push(tool(
                "create_design",
                "Entwurf anlegen",
                "Legt einen leeren Entwurf an und liefert seine ID.",
                json!({
                    "type": "object",
                    "properties": { "name": { "type": "string", "description": "Name der Software" } },
                    "required": ["name"],
                }),
                false,
            ));
        }
        tools.extend(self.state.engine.tools().iter().map(|item| {
            let mut schema = item.input_schema.clone();
            if caller.design_id.is_none() {
                schema["properties"]["design_id"] =
                    json!({ "type": "string", "description": "ID aus list_designs" });
                if let Some(required) = schema["required"].as_array_mut() {
                    required.insert(0, json!("design_id"));
                }
            }
            tool(
                &item.name,
                &item.title,
                &item.description,
                schema,
                item.read_only,
            )
        }));
        Ok(ListToolsResult::with_all_items(tools))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let caller = caller(&context)?;
        let result = match self.run(&caller, &request.name, request.arguments).await {
            Ok(Value::String(text)) => CallToolResult::success(vec![ContentBlock::text(text)]),
            Ok(value) => CallToolResult::success(vec![ContentBlock::text(value.to_string())]),
            Err(message) => CallToolResult::error(vec![ContentBlock::text(message)]),
        };
        Ok(result.into())
    }
}

impl Server {
    async fn run(
        &self,
        caller: &Caller,
        name: &str,
        args: Option<JsonObject>,
    ) -> Result<Value, String> {
        let state = &self.state;
        let mut args = args.unwrap_or_default();
        match name {
            "list_designs" => {
                let mut list = designs::summaries(state, &caller.user)
                    .await
                    .map_err(explain)?;
                list.retain(|design| caller.design_id.is_none_or(|id| id == design.id));
                return serde_json::to_value(list).map_err(|error| error.to_string());
            }
            "create_design" if caller.design_id.is_none() => {
                let name = args
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .trim();
                if name.is_empty() {
                    return Err("Der Entwurf braucht einen Namen.".into());
                }
                let saved = designs::insert(state, caller.user.id, designs::empty(name))
                    .await
                    .map_err(explain)?;
                return Ok(json!({ "design_id": saved.id }));
            }
            _ => {}
        }
        let given = args.remove("design_id");
        let design_id = match caller.design_id {
            Some(id) => id,
            None => given
                .as_ref()
                .and_then(Value::as_str)
                .and_then(|id| Uuid::parse_str(id).ok())
                .ok_or("design_id fehlt oder ist keine ID. list_designs nennt sie.")?,
        };
        match designs::call_tool(state, &caller.user, design_id, name, &Value::Object(args)).await {
            Ok(Change::Done(result)) => Ok(result),
            Ok(Change::Refused(message)) => Err(message),
            Err(error) => Err(explain(error)),
        }
    }
}

pub fn explain(error: ApiError) -> String {
    let body = error.body();
    body["error"]["message"].as_str().unwrap_or_default().into()
}

pub fn caller(context: &RequestContext<RoleServer>) -> Result<Caller, ErrorData> {
    context
        .extensions
        .get::<Parts>()
        .and_then(|parts| parts.extensions.get::<Caller>())
        .cloned()
        .ok_or_else(|| ErrorData::internal_error("missing caller", None))
}

pub fn tool(name: &str, title: &str, description: &str, schema: Value, read_only: bool) -> Tool {
    let Value::Object(schema) = schema else {
        unreachable!("schemas of tools are objects")
    };
    Tool::new(name.to_owned(), description.to_owned(), Arc::new(schema))
        .with_title(title)
        .with_annotations(
            ToolAnnotations::new()
                .read_only(read_only)
                .destructive(name == "remove_items")
                .open_world(false),
        )
}
