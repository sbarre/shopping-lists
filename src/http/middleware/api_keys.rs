use laravel::auth::{Authenticate, RequestGuard};
use laravel::container::singleton;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::models::User;

#[singleton]
pub struct ApiKeys;

impl RequestGuard for ApiKeys {
    type User = User;

    async fn user(&self, request: &Request) -> laravel::Result<Option<User>> {
        let Some(key) = request.bearer_token() else {
            return Ok(None);
        };

        User::first_where(User::api_key.eq(key) & User::active()).await
    }
}

/// A request carrying a bearer token must authenticate with it (`401` otherwise);
/// one without falls through to the session cookie, as the web UI sends.
#[middleware]
pub async fn authenticate_api_key(request: Request, next: Next) -> laravel::Result<Response> {
    if request.bearer_token().is_none() {
        return Ok(next.run(request).await);
    }

    Authenticate::via::<ApiKeys>().handle(request, next).await
}
