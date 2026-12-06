use std::future::Future;
use std::marker::PhantomData;
use std::sync::Arc;

use futures_util::future::BoxFuture;
use rmcp::model::{CallToolResult, ContentBlock, ToolAnnotations};
use schemars::JsonSchema;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::Request;
use crate::extract::{Handler, JsonObject, decode, empty_schema, input_schema};

/// What a tool returns: its output, or the error that the model reads instead.
///
/// A `4xx` error, such as `laravel::abort_with(404, "No user has that ID.")`, shows its message to
/// the model. A validation error lists each field's messages. Any other error is reported, and the
/// model reads `Server Error` unless the application is in debug mode.
pub type ToolResult<T> = laravel::Result<T>;

/// An action that a model can take through a server, such as finding a user or creating an
/// issue: the MCP equivalent of an invokable controller.
///
/// A tool receives its arguments decoded into [`Input`](Self::Input), whose JSON Schema tells the
/// model what to send, and returns its [`Output`](Self::Output). An output that serializes to an
/// object is sent as structured content, with its schema; a string is sent as text.
///
/// ```
/// use laravel_mcp::{Request, Tool, ToolResult};
/// use schemars::JsonSchema;
/// use serde::{Deserialize, Serialize};
///
/// #[derive(Deserialize, JsonSchema)]
/// pub struct FindUserInput {
///     /// The user's ID.
///     pub id: u64,
/// }
///
/// #[derive(Serialize, JsonSchema)]
/// pub struct FindUserOutput {
///     pub id: u64,
///     pub name: String,
/// }
///
/// pub struct FindUser;
///
/// impl Tool for FindUser {
///     type Input = FindUserInput;
///     type Output = FindUserOutput;
///
///     const NAME: &'static str = "find_user";
///     const DESCRIPTION: &'static str = "Find a user by their ID.";
///
///     async fn handle(&self, input: FindUserInput, request: &Request) -> ToolResult<FindUserOutput> {
///         Ok(FindUserOutput { id: input.id, name: "Taylor".into() })
///     }
/// }
/// ```
///
/// For a tool without a struct of its own, use [`tool`] with an async function.
pub trait Tool: Send + Sync + 'static {
    /// The tool's arguments. Use `()` for a tool without arguments.
    type Input: DeserializeOwned + JsonSchema + Send + 'static;
    /// What the tool returns.
    type Output: Serialize + JsonSchema + Send + 'static;

    /// The tool's name, unique in its server, such as `find_user`.
    const NAME: &'static str;
    /// What the tool does, for the model to decide when to call it.
    const DESCRIPTION: &'static str;
    /// A name for people, shown by clients instead of [`NAME`](Self::NAME).
    const TITLE: Option<&'static str> = None;

    /// Hints that clients show or act on, such as whether the tool only reads.
    ///
    /// They are hints for the client, not security: authorize calls in
    /// [middleware](crate::Middleware) or in the tool.
    fn annotations() -> Annotations {
        Annotations::default()
    }

    /// Run the tool.
    ///
    /// # Errors
    ///
    /// An error fails the call. See [`ToolResult`].
    fn handle(&self, input: Self::Input, request: &Request) -> impl Future<Output = ToolResult<Self::Output>> + Send;
}

/// Hints about a tool's behavior, which clients may show or use to ask before calling it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[must_use]
pub struct Annotations {
    read_only: Option<bool>,
    destructive: Option<bool>,
    idempotent: Option<bool>,
    open_world: Option<bool>,
}

impl Annotations {
    /// No hints.
    pub fn new() -> Self {
        Self::default()
    }

    /// The tool doesn't change anything.
    pub fn read_only(mut self) -> Self {
        self.read_only = Some(true);
        self
    }

    /// The tool may delete or overwrite data.
    pub fn destructive(mut self) -> Self {
        self.destructive = Some(true);
        self
    }

    /// Calling the tool again with the same arguments has no further effect.
    pub fn idempotent(mut self) -> Self {
        self.idempotent = Some(true);
        self
    }

    /// The tool reaches outside the application, such as the web.
    pub fn open_world(mut self) -> Self {
        self.open_world = Some(true);
        self
    }

    fn to_rmcp(self, title: Option<&str>) -> Option<ToolAnnotations> {
        if self == Self::default() {
            return None;
        }

        Some(ToolAnnotations::from_raw(
            title.map(str::to_owned),
            self.read_only,
            self.destructive,
            self.idempotent,
            self.open_world,
        ))
    }
}

/// Builds a tool from an async function, the way a route takes a handler.
///
/// The function's arguments are [`Input<T>`](crate::Input) or [`Validated<T>`](crate::Validated)
/// for the arguments, [`Inject<T>`](laravel::container::Inject) for services, and
/// [`Request`]. It returns a [`ToolResult`].
///
/// ```
/// use laravel::container::Inject;
/// use laravel_mcp::{Input, Mcp, ToolResult, tool};
/// use schemars::JsonSchema;
/// use serde::Deserialize;
///
/// pub struct Conventions;
///
/// impl Conventions {
///     pub fn for_language(&self, language: &str) -> String {
///         format!("Format {language} with the standard formatter.")
///     }
/// }
///
/// #[derive(Deserialize, JsonSchema)]
/// pub struct Language {
///     /// The programming language, such as `rust`.
///     pub language: String,
/// }
///
/// pub async fn get_conventions(input: Input<Language>, conventions: Inject<Conventions>) -> ToolResult<String> {
///     Ok(conventions.for_language(&input.language))
/// }
///
/// pub fn register(mcp: &mut Mcp) {
///     mcp.server("engineering").tool(
///         tool("get_conventions", get_conventions)
///             .description("Get the coding conventions for a language.")
///             .read_only(),
///     );
/// }
/// ```
pub fn tool<H, Args>(name: &'static str, handler: H) -> FunctionTool<H, Args>
where
    H: Handler<Args>,
    H::Output: Serialize + JsonSchema + 'static,
    Args: 'static,
{
    FunctionTool {
        name,
        title: None,
        description: None,
        annotations: Annotations::default(),
        handler,
        args: PhantomData,
    }
}

/// A tool built from an async function by [`tool`].
#[must_use]
pub struct FunctionTool<H, Args> {
    name: &'static str,
    title: Option<String>,
    description: Option<String>,
    annotations: Annotations,
    handler: H,
    args: PhantomData<fn() -> Args>,
}

impl<H, Args> std::fmt::Debug for FunctionTool<H, Args> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FunctionTool")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl<H, Args> FunctionTool<H, Args> {
    /// What the tool does, for the model to decide when to call it.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// A name for people, shown by clients instead of the tool's name.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Hint that the tool doesn't change anything.
    pub fn read_only(mut self) -> Self {
        self.annotations = self.annotations.read_only();
        self
    }

    /// Hint that the tool may delete or overwrite data.
    pub fn destructive(mut self) -> Self {
        self.annotations = self.annotations.destructive();
        self
    }

    /// Hint that calling the tool again with the same arguments has no further effect.
    pub fn idempotent(mut self) -> Self {
        self.annotations = self.annotations.idempotent();
        self
    }

    /// Hint that the tool reaches outside the application.
    pub fn open_world(mut self) -> Self {
        self.annotations = self.annotations.open_world();
        self
    }
}

/// A type that [`Server::tool`](crate::Server::tool) accepts: a [`Tool`] or a [`FunctionTool`].
pub trait IntoTool {
    #[doc(hidden)]
    fn into_tool(self) -> RegisteredTool;
}

impl<T: Tool> IntoTool for T {
    fn into_tool(self) -> RegisteredTool {
        let tool = Arc::new(self);
        let call: CallFn = Arc::new(move |request| {
            let tool = Arc::clone(&tool);
            Box::pin(async move {
                let input = decode::<T::Input>(request.arguments())?;
                let output = tool.handle(input, request).await?;

                to_json(&output)
            })
        });

        RegisteredTool::new(
            T::NAME,
            T::TITLE.map(str::to_owned),
            Some(T::DESCRIPTION.to_owned()),
            input_schema::<T::Input>(),
            output_schema::<T::Output>(),
            T::annotations(),
            call,
        )
    }
}

impl<H, Args> IntoTool for FunctionTool<H, Args>
where
    H: Handler<Args>,
    H::Output: Serialize + JsonSchema + 'static,
    Args: 'static,
{
    fn into_tool(self) -> RegisteredTool {
        let handler = Arc::new(self.handler);
        let call: CallFn = Arc::new(move |request| {
            let handler = Arc::clone(&handler);
            Box::pin(async move { to_json(&handler.call(request).await?) })
        });

        RegisteredTool::new(
            self.name,
            self.title,
            self.description,
            H::input_schema().unwrap_or_else(empty_schema),
            output_schema::<H::Output>(),
            self.annotations,
            call,
        )
    }
}

type CallFn = Arc<dyn for<'a> Fn(&'a Request) -> BoxFuture<'a, laravel::Result<Value>> + Send + Sync>;

/// A tool as its server holds it: its definition for `tools/list`, and how to call it.
#[doc(hidden)]
#[derive(Clone)]
pub struct RegisteredTool {
    pub(crate) definition: rmcp::model::Tool,
    call: CallFn,
}

impl std::fmt::Debug for RegisteredTool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("RegisteredTool").field(&self.definition.name).finish()
    }
}

impl RegisteredTool {
    fn new(
        name: &'static str,
        title: Option<String>,
        description: Option<String>,
        input_schema: Arc<JsonObject>,
        output_schema: Option<Arc<JsonObject>>,
        annotations: Annotations,
        call: CallFn,
    ) -> Self {
        let mut definition = rmcp::model::Tool::new_with_raw(name, description.map(Into::into), input_schema);
        if let Some(schema) = output_schema {
            definition = definition.with_raw_output_schema(schema);
        }
        if let Some(annotations) = annotations.to_rmcp(title.as_deref()) {
            definition = definition.with_annotations(annotations);
        }
        if let Some(title) = title {
            definition = definition.with_title(title);
        }

        Self { definition, call }
    }

    pub(crate) fn name(&self) -> &str {
        &self.definition.name
    }

    /// Call the tool. A tool that fails returns the error, which the server turns into a result
    /// the model reads.
    pub(crate) async fn call(&self, request: &Request) -> laravel::Result<CallToolResult> {
        let output = (self.call)(request).await?;

        Ok(match output {
            Value::Object(_) => CallToolResult::structured(output),
            Value::Null => CallToolResult::success(Vec::new()),
            Value::String(text) => CallToolResult::success(vec![ContentBlock::text(text)]),
            other => CallToolResult::success(vec![ContentBlock::text(other.to_string())]),
        })
    }
}

fn to_json(output: &impl Serialize) -> laravel::Result<Value> {
    serde_json::to_value(output)
        .map_err(|error| laravel::Error::msg(format!("the tool's output doesn't serialize: {error}")))
}

/// The output schema of `T`, only when `T` serializes to an object: clients validate structured
/// content against it, and other outputs are sent as text.
fn output_schema<T: JsonSchema + 'static>() -> Option<Arc<JsonObject>> {
    let schema = rmcp::handler::server::tool::schema_for_output::<T>();

    (schema.get("type").and_then(Value::as_str) == Some("object")).then_some(schema)
}
