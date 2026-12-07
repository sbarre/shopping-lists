pub mod account;
pub mod catalogue;
pub mod items;
pub mod lists;
pub mod recipes;
pub mod tags;

use laravel::auth::Authenticated;
use laravel_mcp::{Middleware, Next, Request, Response};

use crate::models::User;

/// Acts as the user whose API key the request carries.
pub struct KeyHolder;

impl Middleware for KeyHolder {
    async fn handle(&self, mut request: Request, next: Next) -> laravel::Result<Response> {
        if request.principal::<User>().is_none() {
            // shortcut: looks the key up a second time after the HTTP guard, because the MCP request doesn't carry the guard's user; fine at household scale.
            let user = match request.bearer_token() {
                Some(key) => User::first_where(User::api_key.eq(key) & User::active()).await?,
                None => None,
            };
            let Some(user) = user else {
                return Err(laravel::abort_with(401, "Send your API key."));
            };
            request.set_principal(user);
        }

        next.run(request).await
    }
}

/// The user the request acts as, as handlers receive them.
pub fn caller(request: &Request) -> laravel::Result<Authenticated<User>> {
    request
        .principal::<User>()
        .cloned()
        .map(Authenticated)
        .ok_or_else(|| laravel::abort_with(401, "Send your API key."))
}

/// What a missing or invisible record looks like, the same for both.
pub fn not_found() -> laravel::Error {
    laravel::abort_with(404, "Not Found")
}
