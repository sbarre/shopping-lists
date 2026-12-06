use std::any::Any;
use std::fmt;
use std::sync::Arc;

use http::HeaderMap;
use laravel::container::Inject;
use serde_json::{Map, Value};
use tokio_util::sync::CancellationToken;

/// How a client reached the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    /// Standard input and output, from `mcp:start`: the client started the application as a
    /// subprocess.
    Stdio,
    /// Streamable HTTP, through the route the server registered with
    /// [`Server::http`](crate::Server::http).
    Http,
    /// In the same process, from `mcp:call` or a test.
    Local,
}

/// The MCP operation a request performs.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Method {
    /// `tools/list`.
    ListTools,
    /// `tools/call`, with the tool's name.
    CallTool(String),
    /// `resources/list`.
    ListResources,
    /// `resources/read`, with the resource's URI.
    ReadResource(String),
    /// `prompts/list`.
    ListPrompts,
    /// `prompts/get`, with the prompt's name.
    GetPrompt(String),
}

impl Method {
    /// The operation's name in the protocol, such as `tools/call`.
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::ListTools => "tools/list",
            Self::CallTool(_) => "tools/call",
            Self::ListResources => "resources/list",
            Self::ReadResource(_) => "resources/read",
            Self::ListPrompts => "prompts/list",
            Self::GetPrompt(_) => "prompts/get",
        }
    }

    /// The tool, resource URI, or prompt the operation targets, if it targets one.
    #[must_use]
    pub fn target(&self) -> Option<&str> {
        match self {
            Self::CallTool(name) | Self::ReadResource(name) | Self::GetPrompt(name) => Some(name),
            Self::ListTools | Self::ListResources | Self::ListPrompts => None,
        }
    }
}

impl fmt::Display for Method {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.target() {
            Some(target) => write!(f, "{} {target}", self.as_str()),
            None => f.write_str(self.as_str()),
        }
    }
}

/// The client's name and version, as it introduced itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Client {
    /// The client's name, such as `claude-code`.
    pub name: String,
    /// The client's version.
    pub version: String,
}

/// One MCP request to a server: what [middleware](crate::Middleware), tools, resources, and
/// prompts receive.
///
/// A request runs inside the application, as an HTTP request or a console command does, so
/// [`laravel::resolve`], [`laravel::config()`], models, the cache, and every other helper work
/// in it. Over HTTP, it runs in the context of the HTTP request that carried it.
#[derive(Clone)]
pub struct Request {
    pub(crate) server: Arc<str>,
    pub(crate) method: Method,
    pub(crate) transport: Transport,
    pub(crate) id: Option<String>,
    pub(crate) arguments: Map<String, Value>,
    pub(crate) headers: HeaderMap,
    pub(crate) client: Option<Client>,
    pub(crate) principal: Option<Arc<dyn Any + Send + Sync>>,
    pub(crate) extensions: http::Extensions,
    pub(crate) cancellation: CancellationToken,
}

impl Request {
    pub(crate) fn new(server: Arc<str>, method: Method, transport: Transport) -> Self {
        Self {
            server,
            method,
            transport,
            id: None,
            arguments: Map::new(),
            headers: HeaderMap::new(),
            client: None,
            principal: None,
            extensions: http::Extensions::new(),
            cancellation: CancellationToken::new(),
        }
    }

    /// The name of the server the request is for.
    #[must_use]
    pub fn server(&self) -> &str {
        &self.server
    }

    /// The operation the request performs.
    #[must_use]
    pub fn method(&self) -> &Method {
        &self.method
    }

    /// How the client reached the server.
    #[must_use]
    pub fn transport(&self) -> Transport {
        self.transport
    }

    /// The JSON-RPC ID of the request, for logs. Requests from tests and `mcp:call` have none.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// The arguments of a tool call or prompt, as the client sent them.
    #[must_use]
    pub fn arguments(&self) -> &Map<String, Value> {
        &self.arguments
    }

    /// The HTTP headers of the request. They're empty for other transports.
    #[must_use]
    pub fn headers(&self) -> &HeaderMap {
        &self.headers
    }

    /// The token of an `Authorization: Bearer <token>` header, if the request has one.
    #[must_use]
    pub fn bearer_token(&self) -> Option<&str> {
        let value = self.headers.get(http::header::AUTHORIZATION)?.to_str().ok()?;
        let (scheme, token) = value.split_once(' ')?;

        scheme.eq_ignore_ascii_case("bearer").then(|| token.trim())
    }

    /// The client's name and version, when it introduced itself.
    #[must_use]
    pub fn client(&self) -> Option<&Client> {
        self.client.as_ref()
    }

    /// Who the request acts for, as authentication middleware recorded with
    /// [`set_principal`](Self::set_principal) or a test with
    /// [`acting_as`](crate::testing::TestServer::acting_as).
    ///
    /// Returns `None` when no one authenticated the request, or when the principal is another
    /// type.
    #[must_use]
    pub fn principal<T: Send + Sync + 'static>(&self) -> Option<&T> {
        self.principal.as_deref()?.downcast_ref()
    }

    /// Whether middleware or a test recorded a principal of any type.
    #[must_use]
    pub fn is_authenticated(&self) -> bool {
        self.principal.is_some()
    }

    /// Record who the request acts for, such as the user that a token belongs to.
    pub fn set_principal<T: Send + Sync + 'static>(&mut self, principal: T) {
        self.principal = Some(Arc::new(principal));
    }

    /// Values that middleware attach to the request for the tools, resources, and prompts after
    /// them.
    #[must_use]
    pub fn extensions(&self) -> &http::Extensions {
        &self.extensions
    }

    /// The request's [`extensions`](Self::extensions), to attach values.
    pub fn extensions_mut(&mut self) -> &mut http::Extensions {
        &mut self.extensions
    }

    /// Whether the client cancelled the request. A long-running tool may check this and stop
    /// early.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancellation.is_cancelled()
    }

    /// Completes when the client cancels the request, to race work against it with
    /// `tokio::select!`.
    pub async fn cancelled(&self) {
        self.cancellation.cancelled().await;
    }

    /// Resolve a service from the application's container, as [`laravel::resolve`] does.
    ///
    /// # Errors
    ///
    /// Fails when no service is registered as `T`, or when building it fails.
    pub async fn resolve<T: ?Sized + Send + Sync + 'static>(&self) -> laravel::Result<Inject<T>> {
        laravel::resolve::<T>().await
    }
}

impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Request")
            .field("server", &self.server)
            .field("method", &self.method)
            .field("transport", &self.transport)
            .field("id", &self.id)
            .field("authenticated", &self.is_authenticated())
            .finish_non_exhaustive()
    }
}
