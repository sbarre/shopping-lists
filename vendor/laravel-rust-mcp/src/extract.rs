use std::future::Future;
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use futures_util::future::BoxFuture;
use laravel::container::Inject;
use laravel::validation::Validate;
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::Request;
use crate::error::InvalidArguments;

/// A JSON object, such as a tool's input schema.
pub type JsonObject = Map<String, Value>;

/// A value a function tool, resource, or prompt takes as an argument, built from the request.
///
/// [`Input`] and [`Validated`] decode the arguments, [`Inject`] resolves a service, and
/// [`Request`] is the request itself.
pub trait FromRequest: Sized + Send {
    /// Build the value from the request.
    ///
    /// # Errors
    ///
    /// Fails when the arguments don't decode, or a service can't be resolved.
    fn from_request(request: &Request) -> impl Future<Output = laravel::Result<Self>> + Send;

    /// The JSON Schema of the arguments this value decodes, if it decodes them.
    #[doc(hidden)]
    fn input_schema() -> Option<Arc<JsonObject>> {
        None
    }
}

impl<T: ?Sized + Send + Sync + 'static> FromRequest for Inject<T> {
    async fn from_request(_: &Request) -> laravel::Result<Self> {
        laravel::resolve::<T>().await
    }
}

impl FromRequest for Request {
    async fn from_request(request: &Request) -> laravel::Result<Self> {
        Ok(request.clone())
    }
}

/// The arguments of a tool call or prompt, decoded into `T`.
///
/// `T`'s JSON Schema becomes the tool's input schema, so document its fields: their doc comments
/// tell the model what to send. Arguments that don't decode fail the call with a message the
/// model can correct.
///
/// ```
/// use laravel_mcp::{Input, ToolResult};
/// use schemars::JsonSchema;
/// use serde::Deserialize;
///
/// #[derive(Deserialize, JsonSchema)]
/// pub struct Greeting {
///     /// Who to greet.
///     pub name: String,
/// }
///
/// pub async fn greet(input: Input<Greeting>) -> ToolResult<String> {
///     Ok(format!("Hello, {}!", input.name))
/// }
/// ```
#[derive(Debug, Clone)]
pub struct Input<T>(pub T);

impl<T> Input<T> {
    /// The decoded arguments.
    pub fn into_inner(self) -> T {
        self.0
    }
}

impl<T> Deref for Input<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T> DerefMut for Input<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.0
    }
}

impl<T: DeserializeOwned + JsonSchema + Send + 'static> FromRequest for Input<T> {
    async fn from_request(request: &Request) -> laravel::Result<Self> {
        decode(request.arguments()).map(Input)
    }

    fn input_schema() -> Option<Arc<JsonObject>> {
        Some(input_schema::<T>())
    }
}

/// The arguments of a tool call or prompt, decoded into `T` and checked against its
/// [validation rules](laravel::validation::Validate).
///
/// When a rule fails, the call fails with each field's messages, so the model can correct its
/// arguments and try again.
///
/// ```
/// use laravel::validation::Validate;
/// use laravel_mcp::{ToolResult, Validated};
/// use schemars::JsonSchema;
/// use serde::Deserialize;
///
/// #[derive(Deserialize, JsonSchema, Validate)]
/// pub struct Search {
///     /// What to search for.
///     #[validate(required, min_length(3))]
///     pub query: String,
/// }
///
/// pub async fn search(input: Validated<Search>) -> ToolResult<Vec<String>> {
///     Ok(vec![input.query.clone()])
/// }
/// ```
#[derive(Debug, Clone)]
pub struct Validated<T>(pub T);

impl<T> Validated<T> {
    /// The validated arguments.
    pub fn into_inner(self) -> T {
        self.0
    }
}

impl<T> Deref for Validated<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T: DeserializeOwned + JsonSchema + Validate + Send + Sync + 'static> FromRequest for Validated<T> {
    async fn from_request(request: &Request) -> laravel::Result<Self> {
        let input: T = decode(request.arguments())?;
        input.validate().await?;

        Ok(Validated(input))
    }

    fn input_schema() -> Option<Arc<JsonObject>> {
        Some(input_schema::<T>())
    }
}

/// Decode a tool's or prompt's arguments into `T`. Missing arguments decode as an empty object,
/// or as `null` for a type without fields, such as `()`.
pub(crate) fn decode<T: DeserializeOwned>(arguments: &JsonObject) -> laravel::Result<T> {
    if arguments.is_empty()
        && let Ok(value) = serde_json::from_value(Value::Null)
    {
        return Ok(value);
    }

    serde_json::from_value(Value::Object(arguments.clone()))
        .map_err(|error| laravel::Error::new(422, InvalidArguments(error.to_string())))
}

/// The input schema of `T`, or an object without properties when `T` doesn't describe an object,
/// as `()` doesn't.
pub(crate) fn input_schema<T: JsonSchema + 'static>() -> Arc<JsonObject> {
    rmcp::handler::server::tool::schema_for_input::<T>().unwrap_or_else(|_| empty_schema())
}

pub(crate) fn empty_schema() -> Arc<JsonObject> {
    let mut schema = JsonObject::new();
    schema.insert("type".into(), Value::from("object"));
    schema.insert("properties".into(), Value::Object(JsonObject::new()));

    Arc::new(schema)
}

/// An async function whose arguments implement [`FromRequest`], used as a tool, resource, or
/// prompt.
///
/// It's implemented for functions and closures with up to eight arguments that return a
/// `laravel::Result`.
pub trait Handler<Args>: Send + Sync + 'static {
    /// What the function returns when it succeeds.
    type Output: Send;

    /// Build the arguments from the request and call the function.
    ///
    /// # Errors
    ///
    /// Fails when an argument can't be built, or the function fails.
    fn call<'a>(&'a self, request: &'a Request) -> BoxFuture<'a, laravel::Result<Self::Output>>;

    /// The input schema of the first argument that decodes the request's arguments.
    #[doc(hidden)]
    fn input_schema() -> Option<Arc<JsonObject>>;
}

macro_rules! handler {
    ($($arg:ident),*) => {
        impl<F, Fut, O, $($arg,)*> Handler<($($arg,)*)> for F
        where
            F: Fn($($arg),*) -> Fut + Send + Sync + 'static,
            Fut: Future<Output = laravel::Result<O>> + Send,
            O: Send,
            $($arg: FromRequest + 'static,)*
        {
            type Output = O;

            #[allow(non_snake_case, unused_variables)]
            fn call<'a>(&'a self, request: &'a Request) -> BoxFuture<'a, laravel::Result<O>> {
                Box::pin(async move {
                    $(let $arg = $arg::from_request(request).await?;)*
                    (self)($($arg),*).await
                })
            }

            fn input_schema() -> Option<Arc<JsonObject>> {
                None$(.or_else($arg::input_schema))*
            }
        }
    };
}

handler!();
handler!(A1);
handler!(A1, A2);
handler!(A1, A2, A3);
handler!(A1, A2, A3, A4);
handler!(A1, A2, A3, A4, A5);
handler!(A1, A2, A3, A4, A5, A6);
handler!(A1, A2, A3, A4, A5, A6, A7);
handler!(A1, A2, A3, A4, A5, A6, A7, A8);
