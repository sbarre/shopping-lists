use std::fmt;
use std::sync::Arc;

use indexmap::IndexMap;
use indexmap::map::Entry;
use laravel::http::{IntoMiddleware, MiddlewareGroup};
use rmcp::model::{
    CallToolResult, GetPromptResult, Implementation, PromptsCapability, ReadResourceResult, ResourcesCapability,
    ServerCapabilities, ServerConfig, ToolsCapability,
};
use serde_json::{Value, json};

use crate::middleware::{ErasedMiddleware, Next};
use crate::prompt::{IntoPrompt, RegisteredPrompt};
use crate::resource::{IntoResource, RegisteredResource};
use crate::tool::{IntoTool, RegisteredTool};
use crate::{Method, Middleware, Request};

/// The MCP servers of an application, which its register function defines.
///
/// ```
/// use laravel_mcp::{Mcp, tool};
///
/// async fn ping() -> laravel::Result<&'static str> {
///     Ok("pong")
/// }
///
/// pub fn register(mcp: &mut Mcp) {
///     mcp.server("engineering")
///         .title("Engineering Assistant")
///         .instructions("Answers questions about our engineering standards.")
///         .tool(tool("ping", ping).description("Check that the server answers."))
///         .http("/mcp/engineering");
/// }
/// ```
#[derive(Default)]
pub struct Mcp {
    servers: IndexMap<String, Server>,
}

impl Mcp {
    /// The server named `name`, created the first time it's named. Each server has its own
    /// tools, resources, prompts, and middleware, so one application can serve several, such as
    /// one for engineering and one for administration.
    pub fn server(&mut self, name: &str) -> &mut Server {
        self.servers.entry(name.to_owned()).or_insert_with(|| Server::new(name))
    }

    pub(crate) fn finish(self) -> (Servers, Vec<HttpRoute>, Vec<String>) {
        let mut problems = Vec::new();
        let mut routes = Vec::new();
        let mut servers = IndexMap::new();
        for (name, mut server) in self.servers {
            if !valid_name(&name) {
                problems.push(format!(
                    "the MCP server name `{name}` can only have letters, digits, `_`, `-`, and `.`"
                ));
            }
            problems.append(&mut server.problems);
            let http = server.http.take();
            let server = Arc::new(server);
            if let Some((path, middleware)) = http {
                routes.push(HttpRoute {
                    path,
                    middleware,
                    server: Arc::clone(&server),
                });
            }
            servers.insert(name, server);
        }

        (Servers(Arc::new(servers)), routes, problems)
    }
}

impl fmt::Debug for Mcp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.servers.keys()).finish()
    }
}

pub(crate) struct HttpRoute {
    pub(crate) path: String,
    pub(crate) middleware: MiddlewareGroup,
    pub(crate) server: Arc<Server>,
}

/// One MCP server: its name and instructions, the tools, resources, and prompts it offers, and
/// the middleware its requests run through.
pub struct Server {
    name: Arc<str>,
    title: Option<String>,
    version: String,
    instructions: Option<String>,
    tools: IndexMap<String, RegisteredTool>,
    resources: IndexMap<String, RegisteredResource>,
    prompts: IndexMap<String, RegisteredPrompt>,
    pub(crate) middleware: Vec<Arc<dyn ErasedMiddleware>>,
    http: Option<(String, MiddlewareGroup)>,
    http_path: Option<String>,
    problems: Vec<String>,
}

impl Server {
    fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            title: None,
            version: "1.0.0".to_owned(),
            instructions: None,
            tools: IndexMap::new(),
            resources: IndexMap::new(),
            prompts: IndexMap::new(),
            middleware: Vec::new(),
            http: None,
            http_path: None,
            problems: Vec::new(),
        }
    }

    /// A name for people, which clients show.
    pub fn title(&mut self, title: impl Into<String>) -> &mut Self {
        self.title = Some(title.into());
        self
    }

    /// The server's version, `1.0.0` unless you set another.
    pub fn version(&mut self, version: impl Into<String>) -> &mut Self {
        self.version = version.into();
        self
    }

    /// How a model should use the server, which clients add to its context.
    pub fn instructions(&mut self, instructions: impl Into<String>) -> &mut Self {
        self.instructions = Some(instructions.into());
        self
    }

    /// Offer a [`Tool`](crate::Tool), or a function tool built with [`tool`](crate::tool).
    ///
    /// Two tools with the same name stop the application from booting.
    pub fn tool(&mut self, tool: impl IntoTool) -> &mut Self {
        let tool = tool.into_tool();
        let name = tool.name().to_owned();
        if !valid_name(&name) {
            self.problems.push(format!(
                "the tool name `{name}` of the MCP server `{}` can only have letters, digits, `_`, `-`, and `.`",
                self.name
            ));
        }
        self.insert("tool", name, tool, |server| &mut server.tools);
        self
    }

    /// Offer a [`Resource`](crate::Resource), or a function resource built with
    /// [`resource`](crate::resource).
    ///
    /// Two resources with the same URI stop the application from booting.
    pub fn resource(&mut self, resource: impl IntoResource) -> &mut Self {
        let resource = resource.into_resource();
        let uri = resource.uri().to_owned();
        self.insert("resource", uri, resource, |server| &mut server.resources);
        self
    }

    /// Offer a [`Prompt`](crate::Prompt), or a function prompt built with
    /// [`prompt`](crate::prompt).
    ///
    /// Two prompts with the same name stop the application from booting.
    pub fn prompt(&mut self, prompt: impl IntoPrompt) -> &mut Self {
        let prompt = prompt.into_prompt();
        let name = prompt.name().to_owned();
        self.insert("prompt", name, prompt, |server| &mut server.prompts);
        self
    }

    /// Run every request to the server through `middleware`, after the middleware added before
    /// it.
    pub fn middleware(&mut self, middleware: impl Middleware) -> &mut Self {
        self.middleware.push(Arc::new(middleware));
        self
    }

    /// Serve the server over Streamable HTTP at `path`, such as `/mcp/engineering`.
    ///
    /// The route runs no middleware group, so it has no session or CSRF check. Requests are
    /// stateless and answered with JSON, so the server runs behind a load balancer or on a
    /// serverless platform without sticky sessions.
    pub fn http(&mut self, path: impl Into<String>) -> &mut Self {
        let path = path.into();
        let middleware = self.http.take().map(|(_, middleware)| middleware).unwrap_or_default();
        self.http_path = Some(path.clone());
        self.http = Some((path, middleware));
        self
    }

    /// Run the server's HTTP route through Laravel's HTTP `middleware`, such as
    /// `Authenticate::via::<ApiTokens>()` or a rate limit. They run before the server's MCP
    /// [`middleware`](Self::middleware), for HTTP requests only.
    ///
    /// # Panics
    ///
    /// Panics when the server has no HTTP route: call [`http`](Self::http) first.
    #[track_caller]
    pub fn http_middleware(&mut self, middleware: impl IntoMiddleware) -> &mut Self {
        let Some((_, group)) = &mut self.http else {
            panic!(
                "the MCP server `{}` has no HTTP route: call `http(..)` before `http_middleware(..)`",
                self.name
            );
        };
        group.append(middleware);
        self
    }

    fn insert<T>(
        &mut self,
        kind: &str,
        key: String,
        value: T,
        map: impl FnOnce(&mut Self) -> &mut IndexMap<String, T>,
    ) {
        let duplicate = match map(self).entry(key) {
            Entry::Vacant(entry) => {
                entry.insert(value);
                None
            }
            Entry::Occupied(entry) => Some(entry.key().clone()),
        };
        if let Some(key) = duplicate {
            self.problems
                .push(format!("the MCP server `{}` has two of the {kind} `{key}`", self.name));
        }
    }

    /// The server's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn shared_name(&self) -> Arc<str> {
        Arc::clone(&self.name)
    }

    pub(crate) fn title_or_name(&self) -> &str {
        self.title.as_deref().unwrap_or(&self.name)
    }

    pub(crate) fn version_number(&self) -> &str {
        &self.version
    }

    pub(crate) fn http_path(&self) -> Option<&str> {
        self.http_path.as_deref()
    }

    pub(crate) fn tool_definitions(&self) -> impl Iterator<Item = &rmcp::model::Tool> {
        self.tools.values().map(|tool| &tool.definition)
    }

    pub(crate) fn counts(&self) -> (usize, usize, usize) {
        (self.tools.len(), self.resources.len(), self.prompts.len())
    }

    /// What the server tells a client when it connects.
    pub(crate) fn info(&self) -> ServerConfig {
        let mut capabilities = ServerCapabilities::default();
        if !self.tools.is_empty() {
            capabilities.tools = Some(ToolsCapability::default());
        }
        if !self.resources.is_empty() {
            capabilities.resources = Some(ResourcesCapability::default());
        }
        if !self.prompts.is_empty() {
            capabilities.prompts = Some(PromptsCapability::default());
        }
        let mut implementation = Implementation::new(self.name.as_ref(), self.version.clone());
        if let Some(title) = &self.title {
            implementation = implementation.with_title(title.clone());
        }
        let info = ServerConfig::new(capabilities).with_server_info(implementation);

        match &self.instructions {
            Some(instructions) => info.with_instructions(instructions.clone()),
            None => info,
        }
    }

    /// Run `request` through the server's middleware, then its tool, resource, or prompt.
    pub(crate) async fn handle(self: &Arc<Self>, request: Request) -> laravel::Result<Response> {
        Next::start(Arc::clone(self)).run(request).await
    }

    /// Answer `request` once it has passed every middleware.
    pub(crate) async fn respond(&self, request: Request) -> laravel::Result<Response> {
        let outcome = match request.method() {
            Method::ListTools => Outcome::Tools(self.tools.values().map(|tool| tool.definition.clone()).collect()),
            Method::CallTool(name) => {
                let tool = self.tools.get(name).ok_or_else(|| missing("tool", name))?;
                let result = match tool.call(&request).await {
                    Ok(result) => result,
                    Err(error) => crate::error::tool_error(&error),
                };
                Outcome::Tool(result)
            }
            Method::ListResources => Outcome::Resources(
                self.resources
                    .values()
                    .map(|resource| resource.definition.clone())
                    .collect(),
            ),
            Method::ReadResource(uri) => {
                let resource = self.resources.get(uri).ok_or_else(|| missing("resource", uri))?;
                Outcome::Resource(resource.read(&request).await?)
            }
            Method::ListPrompts => {
                Outcome::Prompts(self.prompts.values().map(|prompt| prompt.definition.clone()).collect())
            }
            Method::GetPrompt(name) => {
                let prompt = self.prompts.get(name).ok_or_else(|| missing("prompt", name))?;
                Outcome::Prompt(prompt.get(&request).await?)
            }
        };

        Ok(Response(outcome))
    }
}

impl fmt::Debug for Server {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Server")
            .field("name", &self.name)
            .field("tools", &self.tools.keys().collect::<Vec<_>>())
            .field("resources", &self.resources.keys().collect::<Vec<_>>())
            .field("prompts", &self.prompts.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

fn missing(kind: &str, name: &str) -> laravel::Error {
    laravel::abort_with(404, format!("The {kind} `{name}` doesn't exist."))
}

/// Whether `name` is a valid name for a server or tool: letters, digits, `_`, `-`, and `.`, up to
/// 128 characters.
fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '.'))
}

/// The application's MCP servers, by name. Commands and tests take it as
/// `Inject<Servers>`.
#[derive(Clone, Default)]
pub struct Servers(Arc<IndexMap<String, Arc<Server>>>);

impl Servers {
    /// The server named `name`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Arc<Server>> {
        self.0.get(name)
    }

    /// The servers' names, in the order they were defined.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &Arc<Server>> {
        self.0.values()
    }

    /// The server named `name`, or an error that lists the servers there are.
    pub(crate) fn find(&self, name: &str) -> laravel::Result<&Arc<Server>> {
        self.get(name).ok_or_else(|| {
            let names: Vec<&str> = self.names().collect();
            laravel::Error::msg(if names.is_empty() {
                format!("there is no MCP server named `{name}`, and the application defines none")
            } else {
                format!(
                    "there is no MCP server named `{name}`; the servers are `{}`",
                    names.join("`, `")
                )
            })
        })
    }
}

impl fmt::Debug for Servers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.names()).finish()
    }
}

/// The answer to a request, which [middleware](crate::Middleware) receive from `next` and may
/// inspect.
#[derive(Debug, Clone)]
pub struct Response(pub(crate) Outcome);

#[derive(Debug, Clone)]
pub(crate) enum Outcome {
    Tools(Vec<rmcp::model::Tool>),
    Tool(CallToolResult),
    Resources(Vec<rmcp::model::Resource>),
    Resource(ReadResourceResult),
    Prompts(Vec<rmcp::model::Prompt>),
    Prompt(GetPromptResult),
}

impl Response {
    /// Whether the response is a tool call that failed.
    #[must_use]
    pub fn is_error(&self) -> bool {
        matches!(&self.0, Outcome::Tool(result) if result.is_error == Some(true))
    }

    /// The response as the protocol sends it, such as to log it.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let value = match &self.0 {
            Outcome::Tools(tools) => serde_json::to_value(tools),
            Outcome::Tool(result) => serde_json::to_value(result),
            Outcome::Resources(resources) => serde_json::to_value(resources),
            Outcome::Resource(result) => serde_json::to_value(result),
            Outcome::Prompts(prompts) => serde_json::to_value(prompts),
            Outcome::Prompt(result) => serde_json::to_value(result),
        };

        value.unwrap_or_else(|error| json!({ "error": error.to_string() }))
    }
}
