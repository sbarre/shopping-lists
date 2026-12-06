use std::future::Future;
use std::marker::PhantomData;
use std::sync::Arc;

use futures_util::future::BoxFuture;
use rmcp::model::{GetPromptResult, PromptArgument, PromptMessage, Role};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::Request;
use crate::extract::{Handler, JsonObject, decode, input_schema};

/// A message template that a client offers its user, such as "review this code", with the
/// arguments the user fills in.
///
/// Clients send prompt arguments as strings, so give [`Arguments`](Self::Arguments) `String` and
/// `Option<String>` fields. Its doc comments describe each argument to the user.
///
/// ```
/// use laravel_mcp::{Message, Prompt, Request};
/// use schemars::JsonSchema;
/// use serde::Deserialize;
///
/// #[derive(Deserialize, JsonSchema)]
/// pub struct ReviewCodeArguments {
///     /// The code to review.
///     pub code: String,
/// }
///
/// pub struct ReviewCode;
///
/// impl Prompt for ReviewCode {
///     type Arguments = ReviewCodeArguments;
///
///     const NAME: &'static str = "review_code";
///     const DESCRIPTION: &'static str = "Review code against the team's conventions.";
///
///     async fn handle(&self, arguments: ReviewCodeArguments, request: &Request) -> laravel::Result<Vec<Message>> {
///         Ok(vec![Message::user(format!("Review this code:\n\n{}", arguments.code))])
///     }
/// }
/// ```
pub trait Prompt: Send + Sync + 'static {
    /// The prompt's arguments. Use `()` for a prompt without arguments.
    type Arguments: DeserializeOwned + JsonSchema + Send + 'static;

    /// The prompt's name, unique in its server.
    const NAME: &'static str;
    /// What the prompt does.
    const DESCRIPTION: &'static str;
    /// A name for people, shown by clients instead of [`NAME`](Self::NAME).
    const TITLE: Option<&'static str> = None;

    /// Build the prompt's messages.
    ///
    /// # Errors
    ///
    /// An error fails the request, as a protocol error.
    fn handle(
        &self,
        arguments: Self::Arguments,
        request: &Request,
    ) -> impl Future<Output = laravel::Result<Vec<Message>>> + Send;
}

/// A message of a [`Prompt`].
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    role: Role,
    text: String,
}

impl Message {
    /// A message from the user.
    pub fn user(text: impl Into<String>) -> Self {
        Self {
            role: Role::User,
            text: text.into(),
        }
    }

    /// A message from the assistant, such as the start of an answer for the model to continue.
    pub fn assistant(text: impl Into<String>) -> Self {
        Self {
            role: Role::Assistant,
            text: text.into(),
        }
    }

    /// The message's text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether the user sends the message, rather than the assistant.
    #[must_use]
    pub fn is_user(&self) -> bool {
        self.role == Role::User
    }
}

/// What a function prompt returns: a [`Message`], several, or text that the user sends.
pub trait IntoMessages {
    /// The messages.
    fn into_messages(self) -> Vec<Message>;
}

impl IntoMessages for Vec<Message> {
    fn into_messages(self) -> Vec<Message> {
        self
    }
}

impl IntoMessages for Message {
    fn into_messages(self) -> Vec<Message> {
        vec![self]
    }
}

impl IntoMessages for String {
    fn into_messages(self) -> Vec<Message> {
        vec![Message::user(self)]
    }
}

impl IntoMessages for &'static str {
    fn into_messages(self) -> Vec<Message> {
        vec![Message::user(self)]
    }
}

/// Builds a prompt from an async function. Its arguments are the same as a
/// [function tool](crate::tool)'s: take the prompt's arguments as [`Input<T>`](crate::Input).
///
/// ```
/// use laravel_mcp::{Input, Mcp, prompt};
/// use schemars::JsonSchema;
/// use serde::Deserialize;
///
/// #[derive(Deserialize, JsonSchema)]
/// pub struct Topic {
///     /// What to explain.
///     pub topic: String,
/// }
///
/// pub async fn explain(input: Input<Topic>) -> laravel::Result<String> {
///     Ok(format!("Explain {} to a new teammate.", input.topic))
/// }
///
/// pub fn register(mcp: &mut Mcp) {
///     mcp.server("engineering").prompt(prompt("explain", explain).description("Explain a topic."));
/// }
/// ```
pub fn prompt<H, Args>(name: &'static str, handler: H) -> FunctionPrompt<H, Args>
where
    H: Handler<Args>,
    H::Output: IntoMessages,
    Args: 'static,
{
    FunctionPrompt {
        name,
        title: None,
        description: None,
        handler,
        args: PhantomData,
    }
}

/// A prompt built from an async function by [`prompt`].
#[must_use]
pub struct FunctionPrompt<H, Args> {
    name: &'static str,
    title: Option<String>,
    description: Option<String>,
    handler: H,
    args: PhantomData<fn() -> Args>,
}

impl<H, Args> std::fmt::Debug for FunctionPrompt<H, Args> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FunctionPrompt")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl<H, Args> FunctionPrompt<H, Args> {
    /// What the prompt does.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// A name for people, shown by clients instead of the prompt's name.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }
}

/// A type that [`Server::prompt`](crate::Server::prompt) accepts: a [`Prompt`] or a
/// [`FunctionPrompt`].
pub trait IntoPrompt {
    #[doc(hidden)]
    fn into_prompt(self) -> RegisteredPrompt;
}

impl<P: Prompt> IntoPrompt for P {
    fn into_prompt(self) -> RegisteredPrompt {
        let prompt = Arc::new(self);
        let get: GetFn = Arc::new(move |request| {
            let prompt = Arc::clone(&prompt);
            Box::pin(async move {
                let arguments = decode::<P::Arguments>(request.arguments())?;
                prompt.handle(arguments, request).await
            })
        });

        RegisteredPrompt::new(
            P::NAME,
            P::TITLE.map(str::to_owned),
            Some(P::DESCRIPTION.to_owned()),
            &input_schema::<P::Arguments>(),
            get,
        )
    }
}

impl<H, Args> IntoPrompt for FunctionPrompt<H, Args>
where
    H: Handler<Args>,
    H::Output: IntoMessages,
    Args: 'static,
{
    fn into_prompt(self) -> RegisteredPrompt {
        let handler = Arc::new(self.handler);
        let get: GetFn = Arc::new(move |request| {
            let handler = Arc::clone(&handler);
            Box::pin(async move { handler.call(request).await.map(IntoMessages::into_messages) })
        });
        let schema = H::input_schema().unwrap_or_default();

        RegisteredPrompt::new(self.name, self.title, self.description, &schema, get)
    }
}

type GetFn = Arc<dyn for<'a> Fn(&'a Request) -> BoxFuture<'a, laravel::Result<Vec<Message>>> + Send + Sync>;

/// A prompt as its server holds it.
#[doc(hidden)]
#[derive(Clone)]
pub struct RegisteredPrompt {
    pub(crate) definition: rmcp::model::Prompt,
    get: GetFn,
}

impl std::fmt::Debug for RegisteredPrompt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("RegisteredPrompt").field(&self.definition.name).finish()
    }
}

impl RegisteredPrompt {
    fn new(name: &str, title: Option<String>, description: Option<String>, schema: &JsonObject, get: GetFn) -> Self {
        let arguments = arguments(schema);
        let mut definition = rmcp::model::Prompt::new(name, description, (!arguments.is_empty()).then_some(arguments));
        if let Some(title) = title {
            definition = definition.with_title(title);
        }

        Self { definition, get }
    }

    pub(crate) fn name(&self) -> &str {
        &self.definition.name
    }

    pub(crate) async fn get(&self, request: &Request) -> laravel::Result<GetPromptResult> {
        let messages = (self.get)(request)
            .await?
            .into_iter()
            .map(|message| PromptMessage::new_text(message.role, message.text))
            .collect();
        let mut result = GetPromptResult::new(messages);
        if let Some(description) = &self.definition.description {
            result = result.with_description(description.clone());
        }

        Ok(result)
    }
}

/// The prompt arguments that an input schema describes: one per property, with its description,
/// and required when the schema requires it.
fn arguments(schema: &JsonObject) -> Vec<PromptArgument> {
    let required: Vec<&str> = schema
        .get("required")
        .and_then(Value::as_array)
        .map(|names| names.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let Some(properties) = schema.get("properties").and_then(Value::as_object) else {
        return Vec::new();
    };

    properties
        .iter()
        .map(|(name, property)| {
            let mut argument = PromptArgument::new(name).with_required(required.contains(&name.as_str()));
            if let Some(description) = property.get("description").and_then(Value::as_str) {
                argument = argument.with_description(description);
            }
            argument
        })
        .collect()
}
