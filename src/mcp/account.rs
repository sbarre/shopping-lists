use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel_mcp::{Request, ToolResult};
use serde_json::{Value, json};

use crate::http::handlers::users;
use crate::mcp::caller;

pub async fn whoami(request: Request) -> ToolResult<Value> {
    let Authenticated(user) = caller(&request)?;

    Ok(json!({ "id": user.id, "name": user.name, "email": user.email }))
}

pub async fn list_users(request: Request) -> ToolResult<Value> {
    let Json(users) = users::index(caller(&request)?).await?;

    Ok(json!({ "users": users }))
}
