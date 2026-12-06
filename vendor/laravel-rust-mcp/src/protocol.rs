//! The servers as `rmcp` serves them: the protocol handler, and the stdio and HTTP transports.

use std::sync::Arc;

use laravel::Application;
use laravel::context::Context;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, ErrorCode, GetPromptRequestParams, GetPromptResponse, ListPromptsResult,
    ListResourcesResult, ListToolsResult, PaginatedRequestParams, ReadResourceRequestParams, ReadResourceResponse,
    ServerConfig,
};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use rmcp::{ErrorData, ServerHandler, ServiceExt};
use tower::ServiceExt as _;

use crate::extract::JsonObject;
use crate::server::{Outcome, Response, Server};
use crate::{Client, Method, Request, Transport};

/// One server, as `rmcp` calls it.
#[derive(Clone)]
pub(crate) struct Protocol {
    server: Arc<Server>,
    scope: Scope,
}

/// Where each request runs.
#[derive(Clone)]
enum Scope {
    /// In a new context of the application, as a console command's work runs.
    Application(Application),
    /// In the context of the HTTP request that carried it.
    HttpRequest,
}

impl Protocol {
    async fn dispatch(
        &self,
        method: Method,
        arguments: Option<JsonObject>,
        context: RequestContext<RoleServer>,
    ) -> Result<Outcome, ErrorData> {
        let transport = match self.scope {
            Scope::Application(_) => Transport::Stdio,
            Scope::HttpRequest => Transport::Http,
        };
        let mut request = Request::new(self.server.shared_name(), method, transport);
        request.id = Some(context.id.to_string());
        request.arguments = arguments.unwrap_or_default();
        request.cancellation = context.ct.clone();
        request.client = context.peer.peer_info().map(|info| Client {
            name: info.client_info.name.clone(),
            version: info.client_info.version.clone(),
        });
        let parts = context.extensions.get::<http::request::Parts>();
        if let Some(parts) = parts {
            request.headers = parts.headers.clone();
        }

        let server = Arc::clone(&self.server);
        let run = async move {
            let method = request.method().clone();
            server
                .handle(request)
                .await
                .map(|Response(outcome)| outcome)
                .map_err(|error| protocol_error(&error, &method))
        };
        match &self.scope {
            Scope::Application(app) => app.scope(async move || run.await).await,
            Scope::HttpRequest => {
                let context = parts
                    .and_then(|parts| parts.extensions.get::<Context>())
                    .cloned()
                    .ok_or_else(|| ErrorData::internal_error("the MCP request has no application context", None))?;
                context.scope(run).await
            }
        }
    }
}

/// The protocol error for a request that failed before its tool, resource, or prompt answered,
/// such as one that middleware refused or that names a missing tool.
fn protocol_error(error: &laravel::Error, method: &Method) -> ErrorData {
    let mut data = crate::error::protocol_error(error);
    // A missing tool or prompt is an invalid name; only resources have their own code.
    if data.code == ErrorCode::RESOURCE_NOT_FOUND && !matches!(method, Method::ReadResource(_)) {
        data.code = ErrorCode::INVALID_PARAMS;
    }
    data
}

fn unexpected(method: &str) -> ErrorData {
    ErrorData::internal_error(
        format!("middleware answered `{method}` with another kind of response"),
        None,
    )
}

impl ServerHandler for Protocol {
    fn get_info(&self) -> ServerConfig {
        self.server.info()
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        match self.dispatch(Method::ListTools, None, context).await? {
            Outcome::Tools(tools) => Ok(ListToolsResult::with_all_items(tools)),
            _ => Err(unexpected("tools/list")),
        }
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let method = Method::CallTool(request.name.into_owned());
        match self.dispatch(method, request.arguments, context).await? {
            Outcome::Tool(result) => Ok(result.into()),
            _ => Err(unexpected("tools/call")),
        }
    }

    async fn list_resources(
        &self,
        _: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        match self.dispatch(Method::ListResources, None, context).await? {
            Outcome::Resources(resources) => Ok(ListResourcesResult::with_all_items(resources)),
            _ => Err(unexpected("resources/list")),
        }
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, ErrorData> {
        match self.dispatch(Method::ReadResource(request.uri), None, context).await? {
            Outcome::Resource(result) => Ok(result.into()),
            _ => Err(unexpected("resources/read")),
        }
    }

    async fn list_prompts(
        &self,
        _: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListPromptsResult, ErrorData> {
        match self.dispatch(Method::ListPrompts, None, context).await? {
            Outcome::Prompts(prompts) => Ok(ListPromptsResult::with_all_items(prompts)),
            _ => Err(unexpected("prompts/list")),
        }
    }

    async fn get_prompt(
        &self,
        request: GetPromptRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<GetPromptResponse, ErrorData> {
        match self
            .dispatch(Method::GetPrompt(request.name), request.arguments, context)
            .await?
        {
            Outcome::Prompt(result) => Ok(result.into()),
            _ => Err(unexpected("prompts/get")),
        }
    }
}

/// Serve `server` over `transport` until the client disconnects, running each request in a new
/// context of `app`.
pub(crate) async fn serve<T, E, A>(server: Arc<Server>, app: Application, transport: T) -> laravel::Result<()>
where
    T: rmcp::transport::IntoTransport<RoleServer, E, A>,
    E: std::error::Error + Send + Sync + 'static,
{
    let protocol = Protocol {
        server,
        scope: Scope::Application(app),
    };
    let service = protocol
        .serve(transport)
        .await
        .map_err(|error| laravel::Error::msg(format!("the MCP client didn't initialize: {error}")))?;
    service
        .waiting()
        .await
        .map_err(|error| laravel::Error::msg(format!("the MCP server stopped: {error}")))?;

    Ok(())
}

/// The route handler that serves `server` over Streamable HTTP.
///
/// Requests are stateless and answered with JSON, so any instance of the application can answer
/// any request, as on a serverless platform. Each request runs in the context of its HTTP
/// request, after the route's middleware.
pub(crate) fn http_handler(
    server: Arc<Server>,
) -> impl Fn(axum::extract::Request) -> futures_util::future::BoxFuture<'static, axum::response::Response>
+ Clone
+ Send
+ Sync
+ 'static {
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_sse_keep_alive(None)
        // The application's trusted hosts already decide which hosts it answers.
        .disable_allowed_hosts();
    let service = StreamableHttpService::new(
        move || {
            Ok(Protocol {
                server: Arc::clone(&server),
                scope: Scope::HttpRequest,
            })
        },
        Arc::new(NeverSessionManager::default()),
        config,
    );

    move |mut request: axum::extract::Request| {
        let service = service.clone();
        Box::pin(async move {
            if let Some(context) = Context::current() {
                request.extensions_mut().insert(context);
            }
            match service.oneshot(request).await {
                Ok(response) => response.map(axum::body::Body::new),
                Err(never) => match never {},
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::{Value, json};
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    use crate::{Input, Mcp, tool};

    #[derive(serde::Deserialize, schemars::JsonSchema)]
    struct Greeting {
        /// Who to greet.
        name: String,
    }

    async fn greet(input: Input<Greeting>) -> laravel::Result<String> {
        Ok(format!("Hello {} from {}", input.name, laravel::config().app.name))
    }

    async fn explain(input: Input<Greeting>) -> laravel::Result<String> {
        Ok(format!("Explain {}", input.name))
    }

    /// Drives `mcp:start`'s transport with the newline-delimited JSON-RPC that a client writes to
    /// the application's standard input.
    #[tokio::test]
    async fn a_server_speaks_the_protocol_over_a_stream() {
        let mut mcp = Mcp::default();
        mcp.server("engineering")
            .title("Engineering")
            .instructions("Greets people.")
            .tool(tool("greet", greet).description("Greet someone.").read_only())
            .prompt(crate::prompt("explain", explain));
        let (servers, _, problems) = mcp.finish();
        assert!(problems.is_empty(), "{problems:?}");
        let server = Arc::clone(servers.get("engineering").unwrap());
        let app = laravel::Application::configure()
            .for_testing(env!("CARGO_MANIFEST_DIR"))
            .with_env("APP_NAME", "Acme")
            .create();

        let (client, server_side) = tokio::io::duplex(64 * 1024);
        let (server_read, server_write) = tokio::io::split(server_side);
        let serving = tokio::spawn(super::serve(server, app, (server_read, server_write)));
        let (client_read, mut client_write) = tokio::io::split(client);
        let mut lines = BufReader::new(client_read).lines();
        // Sends a message, and returns the response when it's a request rather than a notification.
        let mut exchange = async |message: Value| -> Value {
            client_write.write_all(format!("{message}\n").as_bytes()).await.unwrap();
            if message.get("id").is_none() {
                return Value::Null;
            }
            let line = lines.next_line().await.unwrap().expect("a response");
            serde_json::from_str(&line).unwrap()
        };

        let initialized = exchange(json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "test", "version": "1.0.0" },
            },
        }))
        .await;
        assert_eq!(
            initialized["result"]["serverInfo"]["title"], "Engineering",
            "{initialized:#}"
        );
        assert_eq!(
            initialized["result"]["instructions"], "Greets people.",
            "{initialized:#}"
        );

        exchange(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).await;

        let tools = exchange(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })).await;
        let greet = &tools["result"]["tools"][0];
        assert_eq!(greet["name"], "greet", "{tools:#}");
        assert_eq!(greet["annotations"]["readOnlyHint"], true, "{tools:#}");
        assert_eq!(greet["inputSchema"]["required"], json!(["name"]), "{tools:#}");
        assert_eq!(
            greet["inputSchema"]["properties"]["name"]["description"], "Who to greet.",
            "{tools:#}"
        );

        let called = exchange(json!({
            "jsonrpc": "2.0", "id": 3, "method": "tools/call",
            "params": { "name": "greet", "arguments": { "name": "Taylor" } },
        }))
        .await;
        assert_eq!(
            called["result"]["content"][0]["text"], "Hello Taylor from Acme",
            "{called:#}"
        );
        assert_ne!(called["result"]["isError"], true, "{called:#}");

        let missing = exchange(json!({
            "jsonrpc": "2.0", "id": 4, "method": "tools/call",
            "params": { "name": "missing", "arguments": {} },
        }))
        .await;
        assert_eq!(missing["error"]["code"], -32602, "{missing:#}");

        let prompts = exchange(json!({ "jsonrpc": "2.0", "id": 5, "method": "prompts/list" })).await;
        assert_eq!(
            prompts["result"]["prompts"][0]["arguments"],
            json!([{ "name": "name", "description": "Who to greet.", "required": true }]),
            "{prompts:#}"
        );

        // The client closing its end of the stream stops the server, as a client quitting does.
        drop(exchange);
        client_write.shutdown().await.unwrap();
        serving.await.unwrap().unwrap();
    }
}
