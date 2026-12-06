use std::future::Future;
use std::sync::Arc;

use futures_util::future::BoxFuture;

use crate::server::Response;
use crate::{Request, Server};

/// Runs around every request to a server, such as to authenticate the client, limit its rate,
/// or audit tool calls.
///
/// Call `next.run(request)` to continue to the next middleware and then the tool, resource, or
/// prompt. Return an error to stop the request: the client receives it as a protocol error, so a
/// `401` or `403` fails the request without running the tool.
///
/// MCP middleware run for every transport, including stdio, which has no HTTP request. HTTP
/// middleware on the server's route, added with [`Server::http_middleware`], run before them for
/// HTTP requests only.
///
/// ```
/// use laravel_mcp::{Method, Middleware, Next, Request, Response};
///
/// pub struct Authenticate;
///
/// impl Middleware for Authenticate {
///     async fn handle(&self, mut request: Request, next: Next) -> laravel::Result<Response> {
///         let token = std::env::var("MCP_TOKEN").unwrap_or_default();
///         if request.bearer_token() != Some(token.as_str()) {
///             return Err(laravel::abort_with(401, "Send a valid token."));
///         }
///         request.set_principal("admin".to_owned());
///
///         next.run(request).await
///     }
/// }
///
/// pub struct AuditToolCalls;
///
/// impl Middleware for AuditToolCalls {
///     async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
///         let method = request.method().clone();
///         let response = next.run(request).await?;
///         if let Method::CallTool(tool) = method {
///             tracing::info!(tool, failed = response.is_error(), "MCP tool called");
///         }
///
///         Ok(response)
///     }
/// }
/// ```
pub trait Middleware: Send + Sync + 'static {
    /// Handle the request, usually by passing it to `next`.
    ///
    /// # Errors
    ///
    /// An error stops the request, and the client receives it as a protocol error.
    fn handle(&self, request: Request, next: Next) -> impl Future<Output = laravel::Result<Response>> + Send;
}

pub(crate) trait ErasedMiddleware: Send + Sync + 'static {
    fn handle(&self, request: Request, next: Next) -> BoxFuture<'_, laravel::Result<Response>>;
}

impl<M: Middleware> ErasedMiddleware for M {
    fn handle(&self, request: Request, next: Next) -> BoxFuture<'_, laravel::Result<Response>> {
        Box::pin(Middleware::handle(self, request, next))
    }
}

/// The rest of a server's middleware, then the tool, resource, or prompt.
#[must_use]
pub struct Next {
    server: Arc<Server>,
    index: usize,
}

impl Next {
    pub(crate) fn start(server: Arc<Server>) -> Self {
        Self { server, index: 0 }
    }

    /// Run the rest of the middleware and the request's tool, resource, or prompt.
    ///
    /// # Errors
    ///
    /// Fails when a later middleware fails, or when the request names a tool, resource, or prompt
    /// the server doesn't have. A tool that fails doesn't fail `run`: its error is in the
    /// [`Response`].
    pub async fn run(self, request: Request) -> laravel::Result<Response> {
        let server = self.server;
        match server.middleware.get(self.index) {
            Some(middleware) => {
                let next = Self {
                    server: Arc::clone(&server),
                    index: self.index + 1,
                };
                middleware.handle(request, next).await
            }
            None => server.respond(request).await,
        }
    }
}

impl std::fmt::Debug for Next {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Next")
            .field("server", &self.server.name())
            .field("index", &self.index)
            .finish()
    }
}
