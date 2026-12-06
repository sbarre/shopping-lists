use std::future::Future;
use std::marker::PhantomData;
use std::sync::Arc;

use futures_util::future::BoxFuture;
use rmcp::model::{ReadResourceResult, ResourceContents};

use crate::Request;
use crate::extract::Handler;

/// Context that a model can read, such as a guideline document or a record, at a fixed URI.
///
/// ```
/// use laravel_mcp::{Request, Resource};
///
/// pub struct Guidelines;
///
/// impl Resource for Guidelines {
///     const URI: &'static str = "engineering://guidelines";
///     const NAME: &'static str = "guidelines";
///     const DESCRIPTION: Option<&'static str> = Some("The team's engineering guidelines.");
///     const MIME_TYPE: &'static str = "text/markdown";
///
///     async fn read(&self, request: &Request) -> laravel::Result<String> {
///         Ok("# Guidelines\n\nWrite tests first.".into())
///     }
/// }
/// ```
///
/// For a resource without a struct of its own, use [`resource`] with an async function.
pub trait Resource: Send + Sync + 'static {
    /// The resource's URI, unique in its server, such as `engineering://guidelines`.
    const URI: &'static str;
    /// The resource's name.
    const NAME: &'static str;
    /// A name for people, shown by clients instead of [`NAME`](Self::NAME).
    const TITLE: Option<&'static str> = None;
    /// What the resource holds.
    const DESCRIPTION: Option<&'static str> = None;
    /// The MIME type of the resource's text.
    const MIME_TYPE: &'static str = "text/plain";

    /// Read the resource's text.
    ///
    /// # Errors
    ///
    /// An error fails the read, as a protocol error: `404` reads as a missing resource.
    fn read(&self, request: &Request) -> impl Future<Output = laravel::Result<String>> + Send;
}

/// Builds a resource from an async function that returns its text. Its arguments are the same as
/// a [function tool](crate::tool)'s.
///
/// ```
/// use laravel_mcp::{Mcp, resource};
///
/// pub async fn guidelines() -> laravel::Result<String> {
///     Ok("# Guidelines".into())
/// }
///
/// pub fn register(mcp: &mut Mcp) {
///     mcp.server("engineering").resource(
///         resource("engineering://guidelines", "guidelines", guidelines).mime_type("text/markdown"),
///     );
/// }
/// ```
pub fn resource<H, Args>(uri: &'static str, name: &'static str, handler: H) -> FunctionResource<H, Args>
where
    H: Handler<Args>,
    H::Output: Into<String>,
    Args: 'static,
{
    FunctionResource {
        uri,
        name,
        title: None,
        description: None,
        mime_type: "text/plain".to_owned(),
        handler,
        args: PhantomData,
    }
}

/// A resource built from an async function by [`resource`].
#[must_use]
pub struct FunctionResource<H, Args> {
    uri: &'static str,
    name: &'static str,
    title: Option<String>,
    description: Option<String>,
    mime_type: String,
    handler: H,
    args: PhantomData<fn() -> Args>,
}

impl<H, Args> std::fmt::Debug for FunctionResource<H, Args> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FunctionResource")
            .field("uri", &self.uri)
            .finish_non_exhaustive()
    }
}

impl<H, Args> FunctionResource<H, Args> {
    /// What the resource holds.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// A name for people, shown by clients instead of the resource's name.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// The MIME type of the resource's text, `text/plain` unless you set another.
    pub fn mime_type(mut self, mime_type: impl Into<String>) -> Self {
        self.mime_type = mime_type.into();
        self
    }
}

/// A type that [`Server::resource`](crate::Server::resource) accepts: a [`Resource`] or a
/// [`FunctionResource`].
pub trait IntoResource {
    #[doc(hidden)]
    fn into_resource(self) -> RegisteredResource;
}

impl<R: Resource> IntoResource for R {
    fn into_resource(self) -> RegisteredResource {
        let resource = Arc::new(self);
        let read: ReadFn = Arc::new(move |request| {
            let resource = Arc::clone(&resource);
            Box::pin(async move { resource.read(request).await })
        });

        RegisteredResource::new(
            R::URI,
            R::NAME,
            R::TITLE.map(str::to_owned),
            R::DESCRIPTION.map(str::to_owned),
            R::MIME_TYPE.to_owned(),
            read,
        )
    }
}

impl<H, Args> IntoResource for FunctionResource<H, Args>
where
    H: Handler<Args>,
    H::Output: Into<String>,
    Args: 'static,
{
    fn into_resource(self) -> RegisteredResource {
        let handler = Arc::new(self.handler);
        let read: ReadFn = Arc::new(move |request| {
            let handler = Arc::clone(&handler);
            Box::pin(async move { handler.call(request).await.map(Into::into) })
        });

        RegisteredResource::new(self.uri, self.name, self.title, self.description, self.mime_type, read)
    }
}

type ReadFn = Arc<dyn for<'a> Fn(&'a Request) -> BoxFuture<'a, laravel::Result<String>> + Send + Sync>;

/// A resource as its server holds it.
#[doc(hidden)]
#[derive(Clone)]
pub struct RegisteredResource {
    pub(crate) definition: rmcp::model::Resource,
    read: ReadFn,
}

impl std::fmt::Debug for RegisteredResource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("RegisteredResource").field(&self.definition.uri).finish()
    }
}

impl RegisteredResource {
    fn new(
        uri: &str,
        name: &str,
        title: Option<String>,
        description: Option<String>,
        mime_type: String,
        read: ReadFn,
    ) -> Self {
        let mut definition = rmcp::model::Resource::new(uri, name).with_mime_type(mime_type);
        if let Some(title) = title {
            definition = definition.with_title(title);
        }
        if let Some(description) = description {
            definition = definition.with_description(description);
        }

        Self { definition, read }
    }

    pub(crate) fn uri(&self) -> &str {
        &self.definition.uri
    }

    pub(crate) async fn read(&self, request: &Request) -> laravel::Result<ReadResourceResult> {
        let text = (self.read)(request).await?;
        let mut contents = ResourceContents::text(text, self.uri());
        if let Some(mime_type) = &self.definition.mime_type {
            contents = contents.with_mime_type(mime_type.clone());
        }

        Ok(ReadResourceResult::new(vec![contents]))
    }
}
