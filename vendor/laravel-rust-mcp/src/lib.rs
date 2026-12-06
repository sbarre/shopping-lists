//! # Laravel MCP
//!
//! Serve your Laravel for Rust application to AI agents over the
//! [Model Context Protocol](https://modelcontextprotocol.io). MCP is one more interface to your
//! application, beside HTTP routes, console commands, and queued jobs: tools, resources, and
//! prompts run inside the application, so they use the same services, configuration, database,
//! models, validation, and cache as your handlers.
//!
//! The protocol itself, JSON-RPC, and the transports come from [`rmcp`], the official Rust SDK.
//! This package adds the application's side: defining servers, injecting services, middleware,
//! validation, console commands, and testing.
//!
//! ```no_run
//! use laravel::Application;
//! use laravel::container::Inject;
//! use laravel_mcp::{Input, Mcp, McpServiceProvider, ToolResult, tool};
//! use schemars::JsonSchema;
//! use serde::Deserialize;
//!
//! pub struct Conventions;
//!
//! impl Conventions {
//!     pub fn for_language(&self, language: &str) -> String {
//!         format!("Format {language} with the standard formatter.")
//!     }
//! }
//!
//! #[derive(Deserialize, JsonSchema)]
//! pub struct Language {
//!     /// The programming language, such as `rust`.
//!     pub language: String,
//! }
//!
//! pub async fn get_conventions(input: Input<Language>, conventions: Inject<Conventions>) -> ToolResult<String> {
//!     Ok(conventions.for_language(&input.language))
//! }
//!
//! // src/routes/mcp.rs
//! pub fn register(mcp: &mut Mcp) {
//!     mcp.server("engineering")
//!         .title("Engineering Assistant")
//!         .instructions("Answers questions about our engineering standards.")
//!         .tool(
//!             tool("get_conventions", get_conventions)
//!                 .description("Get the coding conventions for a language.")
//!                 .read_only(),
//!         )
//!         .http("/mcp/engineering");
//! }
//!
//! // src/app.rs
//! Application::configure()
//!     .with_providers(|providers| {
//!         providers.add(McpServiceProvider::new(register));
//!     })
//!     .with_services(|app| {
//!         app.instance(Conventions);
//!     })
//!     .run();
//! ```
//!
//! A local agent starts the application with `mcp:start engineering` and talks to it over
//! standard input and output. A remote agent sends requests to `/mcp/engineering`. The tools are
//! the same either way.
//!
//! See the package's README for the full guide.

pub use schemars;

mod commands;
mod error;
mod extract;
mod middleware;
mod prompt;
mod protocol;
mod provider;
mod request;
mod resource;
mod server;
pub mod testing;
mod tool;

pub use extract::{FromRequest, Handler, Input, JsonObject, Validated};
pub use middleware::{Middleware, Next};
pub use prompt::{FunctionPrompt, IntoMessages, IntoPrompt, Message, Prompt, prompt};
pub use provider::McpServiceProvider;
pub use request::{Client, Method, Request, Transport};
pub use resource::{FunctionResource, IntoResource, Resource, resource};
pub use server::{Mcp, Response, Server, Servers};
pub use tool::{Annotations, FunctionTool, IntoTool, Tool, ToolResult, tool};
