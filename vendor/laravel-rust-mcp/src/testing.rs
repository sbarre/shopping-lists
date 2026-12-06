//! Call an application's MCP servers in tests, in the test's process, without a socket or a
//! subprocess.
//!
//! ```no_run
//! use laravel::Application;
//! use laravel_mcp::testing::InteractsWithMcp;
//! use serde_json::json;
//!
//! # async fn test(app: Application) {
//! app.mcp("administration")
//!     .acting_as("admin".to_owned())
//!     .call_tool("find_user", json!({ "id": 1 }))
//!     .await
//!     .assert_success()
//!     .assert_json_path("name", "Taylor");
//! # }
//! ```
//!
//! Requests run through the server's middleware, with the [`Local`](crate::Transport::Local)
//! transport, so a test covers authorization and validation as well as the tool.

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use http::{HeaderName, HeaderValue};
use laravel::Application;
use rmcp::model::{CallToolResult, GetPromptResult, ReadResourceResult, ResourceContents};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::server::{Outcome, Response};
use crate::{Method, Request, Servers, Transport};

/// Adds [`mcp`](Self::mcp) to the application in tests.
pub trait InteractsWithMcp {
    /// Send requests to the MCP server named `server`.
    fn mcp(&self, server: &str) -> TestServer;
}

impl InteractsWithMcp for Application {
    fn mcp(&self, server: &str) -> TestServer {
        TestServer {
            app: self.clone(),
            server: server.to_owned(),
            principal: None,
            headers: http::HeaderMap::new(),
        }
    }
}

/// Requests to one MCP server in a test.
#[must_use]
pub struct TestServer {
    app: Application,
    server: String,
    principal: Option<Arc<dyn Any + Send + Sync>>,
    headers: http::HeaderMap,
}

impl TestServer {
    /// Send the requests as `principal`, as if middleware had authenticated them.
    pub fn acting_as<T: Send + Sync + 'static>(mut self, principal: T) -> Self {
        self.principal = Some(Arc::new(principal));
        self
    }

    /// Send the requests with an HTTP header, such as the `Authorization` header that middleware
    /// check.
    ///
    /// # Panics
    ///
    /// Panics when the name or value isn't a valid header.
    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        self.headers.insert(
            HeaderName::try_from(name).expect("a valid header name"),
            HeaderValue::try_from(value).expect("a valid header value"),
        );
        self
    }

    /// Call the tool `name` with `arguments`, which serialize to a JSON object.
    ///
    /// # Panics
    ///
    /// Panics when the server doesn't exist, when `arguments` isn't an object, or when the request
    /// fails before the tool answers, such as when middleware refuse it or the tool doesn't exist.
    /// Check those with [`try_call_tool`](Self::try_call_tool).
    pub async fn call_tool(&self, name: &str, arguments: impl Serialize) -> TestToolResponse {
        self.try_call_tool(name, arguments)
            .await
            .unwrap_or_else(|error| panic!("calling the MCP tool `{name}` failed: {error}"))
    }

    /// Call the tool `name`, and return the error when the request fails before the tool answers.
    ///
    /// # Errors
    ///
    /// Fails when middleware refuse the request, or the tool doesn't exist.
    ///
    /// # Panics
    ///
    /// Panics when the server doesn't exist, or `arguments` isn't an object.
    pub async fn try_call_tool(&self, name: &str, arguments: impl Serialize) -> laravel::Result<TestToolResponse> {
        let arguments = match serde_json::to_value(arguments).expect("the arguments serialize") {
            Value::Object(arguments) => arguments,
            Value::Null => Map::new(),
            other => panic!("the arguments of an MCP tool must be a JSON object, not `{other}`"),
        };
        match self.send(Method::CallTool(name.to_owned()), arguments).await?.0 {
            Outcome::Tool(result) => Ok(TestToolResponse { result }),
            other => panic!("the server answered a tool call with {other:?}"),
        }
    }

    /// The names of the tools the server lists.
    ///
    /// # Panics
    ///
    /// Panics when the server doesn't exist, or the request fails.
    pub async fn tools(&self) -> Vec<String> {
        match self.expect(Method::ListTools, Map::new()).await {
            Outcome::Tools(tools) => tools.into_iter().map(|tool| tool.name.into_owned()).collect(),
            other => panic!("the server answered `tools/list` with {other:?}"),
        }
    }

    /// Read the resource at `uri`.
    ///
    /// # Panics
    ///
    /// Panics when the server doesn't exist, or the read fails.
    pub async fn read_resource(&self, uri: &str) -> TestResourceResponse {
        match self.expect(Method::ReadResource(uri.to_owned()), Map::new()).await {
            Outcome::Resource(result) => TestResourceResponse { result },
            other => panic!("the server answered `resources/read` with {other:?}"),
        }
    }

    /// Get the prompt `name` with `arguments`, which serialize to a JSON object.
    ///
    /// # Panics
    ///
    /// Panics when the server doesn't exist, or the request fails.
    pub async fn get_prompt(&self, name: &str, arguments: impl Serialize) -> TestPromptResponse {
        let arguments = match serde_json::to_value(arguments).expect("the arguments serialize") {
            Value::Object(arguments) => arguments,
            _ => Map::new(),
        };
        match self.expect(Method::GetPrompt(name.to_owned()), arguments).await {
            Outcome::Prompt(result) => TestPromptResponse { result },
            other => panic!("the server answered `prompts/get` with {other:?}"),
        }
    }

    async fn expect(&self, method: Method, arguments: Map<String, Value>) -> Outcome {
        let description = method.to_string();
        self.send(method, arguments)
            .await
            .unwrap_or_else(|error| panic!("the MCP request `{description}` failed: {error}"))
            .0
    }

    async fn send(&self, method: Method, arguments: Map<String, Value>) -> laravel::Result<Response> {
        let name = self.server.clone();
        let principal = self.principal.clone();
        let headers = self.headers.clone();

        self.app
            .scope(async move || {
                let servers = laravel::resolve::<Servers>()
                    .await
                    .unwrap_or_else(|_| panic!("the application has no MCP servers: add `McpServiceProvider`"));
                let server = servers.find(&name).unwrap_or_else(|error| panic!("{error}"));
                let mut request = Request::new(server.shared_name(), method, Transport::Local);
                request.arguments = arguments;
                request.principal = principal;
                request.headers = headers;

                server.handle(request).await
            })
            .await
    }
}

impl fmt::Debug for TestServer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TestServer")
            .field("server", &self.server)
            .finish_non_exhaustive()
    }
}

/// The result of a tool call in a test.
#[derive(Debug, Clone)]
pub struct TestToolResponse {
    result: CallToolResult,
}

impl TestToolResponse {
    /// Whether the tool failed.
    #[must_use]
    pub fn is_error(&self) -> bool {
        self.result.is_error == Some(true)
    }

    /// The text of the result's content, one block per line.
    #[must_use]
    pub fn text(&self) -> String {
        self.result
            .content
            .iter()
            .filter_map(|content| content.as_text().map(|text| text.text.as_str()))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The structured content of the result, or its text parsed as JSON.
    ///
    /// # Panics
    ///
    /// Panics when the result has neither.
    #[must_use]
    pub fn json(&self) -> Value {
        self.result.structured_content.clone().unwrap_or_else(|| {
            serde_json::from_str(&self.text())
                .unwrap_or_else(|_| panic!("the tool's result isn't JSON:\n{}", self.text()))
        })
    }

    /// Assert that the tool succeeded.
    ///
    /// # Panics
    ///
    /// Panics when the tool failed.
    #[track_caller]
    pub fn assert_success(&self) -> &Self {
        assert!(!self.is_error(), "the tool failed:\n{}", self.text());
        self
    }

    /// Assert that the tool failed.
    ///
    /// # Panics
    ///
    /// Panics when the tool succeeded.
    #[track_caller]
    pub fn assert_error(&self) -> &Self {
        assert!(self.is_error(), "the tool succeeded:\n{}", self.text());
        self
    }

    /// Assert that the result's text contains `text`.
    ///
    /// # Panics
    ///
    /// Panics when it doesn't.
    #[track_caller]
    pub fn assert_see(&self, text: &str) -> &Self {
        assert!(
            self.text().contains(text),
            "the tool's result doesn't contain `{text}`:\n{}",
            self.text()
        );
        self
    }

    /// Assert that the result's text doesn't contain `text`.
    ///
    /// # Panics
    ///
    /// Panics when it does.
    #[track_caller]
    pub fn assert_dont_see(&self, text: &str) -> &Self {
        assert!(
            !self.text().contains(text),
            "the tool's result contains `{text}`:\n{}",
            self.text()
        );
        self
    }

    /// Assert the value at a dot-notation path of the result's JSON, such as `user.name` or
    /// `users.0.id`.
    ///
    /// # Panics
    ///
    /// Panics when the value differs or is missing.
    #[track_caller]
    pub fn assert_json_path(&self, path: &str, expected: impl Serialize) -> &Self {
        let expected = serde_json::to_value(expected).expect("the expected value serializes");
        let json = self.json();
        let actual = descend(&json, path);
        assert!(
            actual == Some(&expected),
            "expected `{path}` of the tool's result to be `{expected}`, but it's {}:\n{json:#}",
            actual.map_or_else(|| "missing".to_owned(), |actual| format!("`{actual}`")),
        );
        self
    }

    /// Assert that the tool failed validation, with an error for `field`.
    ///
    /// # Panics
    ///
    /// Panics when the tool didn't fail, or has no validation error for `field`.
    #[track_caller]
    pub fn assert_invalid(&self, field: &str) -> &Self {
        self.assert_error();
        let json = self.result.structured_content.clone().unwrap_or_default();
        assert!(
            json.get("errors").and_then(|errors| errors.get(field)).is_some(),
            "the tool has no validation error for `{field}`:\n{}",
            self.text()
        );
        self
    }
}

/// The contents of a resource in a test.
#[derive(Debug, Clone)]
pub struct TestResourceResponse {
    result: ReadResourceResult,
}

impl TestResourceResponse {
    /// The resource's text.
    #[must_use]
    pub fn text(&self) -> String {
        self.result
            .contents
            .iter()
            .filter_map(|contents| match contents {
                ResourceContents::TextResourceContents { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Assert that the resource's text contains `text`.
    ///
    /// # Panics
    ///
    /// Panics when it doesn't.
    #[track_caller]
    pub fn assert_see(&self, text: &str) -> &Self {
        assert!(
            self.text().contains(text),
            "the resource doesn't contain `{text}`:\n{}",
            self.text()
        );
        self
    }
}

/// The messages of a prompt in a test.
#[derive(Debug, Clone)]
pub struct TestPromptResponse {
    result: GetPromptResult,
}

impl TestPromptResponse {
    /// The text of the prompt's messages, one per line.
    #[must_use]
    pub fn text(&self) -> String {
        self.result
            .messages
            .iter()
            .filter_map(|message| message.content.as_text().map(|text| text.text.as_str()))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Assert that the prompt's messages contain `text`.
    ///
    /// # Panics
    ///
    /// Panics when they don't.
    #[track_caller]
    pub fn assert_see(&self, text: &str) -> &Self {
        assert!(
            self.text().contains(text),
            "the prompt doesn't contain `{text}`:\n{}",
            self.text()
        );
        self
    }
}

/// The value at a dot-notation `path` of `json`, where a number indexes a list.
fn descend<'a>(json: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.')
        .filter(|segment| !segment.is_empty())
        .try_fold(json, |value, segment| match value {
            Value::Object(object) => object.get(segment),
            Value::Array(items) => items.get(segment.parse::<usize>().ok()?),
            _ => None,
        })
}
