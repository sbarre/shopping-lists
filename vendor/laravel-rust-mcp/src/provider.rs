use std::sync::{Arc, Mutex};

use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;

use crate::server::Mcp;
use crate::{commands, protocol};

/// Adds the application's MCP servers, their HTTP routes, and the `mcp:*` and `make:mcp-*`
/// commands.
///
/// Give it the function that defines the servers, usually `register` in `src/routes/mcp.rs`:
///
/// ```no_run
/// use laravel::Application;
/// use laravel_mcp::{Mcp, McpServiceProvider};
///
/// pub fn register(mcp: &mut Mcp) {
///     mcp.server("engineering").title("Engineering Assistant");
/// }
///
/// Application::configure()
///     .with_providers(|providers| {
///         providers.add(McpServiceProvider::new(register));
///     })
///     .run();
/// ```
pub struct McpServiceProvider {
    register: Box<dyn Fn(&mut Mcp) + Send + Sync>,
    problems: Mutex<Vec<String>>,
}

impl McpServiceProvider {
    /// A provider for the servers that `register` defines.
    pub fn new(register: impl Fn(&mut Mcp) + Send + Sync + 'static) -> Self {
        Self {
            register: Box::new(register),
            problems: Mutex::new(Vec::new()),
        }
    }
}

impl std::fmt::Debug for McpServiceProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("McpServiceProvider").finish_non_exhaustive()
    }
}

impl ServiceProvider for McpServiceProvider {
    fn register(&self, app: &mut Registrar) {
        let mut mcp = Mcp::default();
        (self.register)(&mut mcp);
        let (servers, routes, problems) = mcp.finish();
        *self.problems.lock().expect("the problems lock isn't poisoned") = problems;

        if !routes.is_empty() {
            app.routing().routes(move |route| {
                for protocol_route in routes {
                    let handler = protocol::http_handler(Arc::clone(&protocol_route.server));
                    route
                        .any(&protocol_route.path, handler)
                        .middleware(protocol_route.middleware);
                }
            });
        }
        app.instance(servers);
        commands::register(app.commands());
    }

    async fn boot(&self, _: &Container) -> laravel::Result<()> {
        let problems = self.problems.lock().expect("the problems lock isn't poisoned");
        if problems.is_empty() {
            return Ok(());
        }

        Err(laravel::Error::msg(problems.join("\n")))
    }
}
