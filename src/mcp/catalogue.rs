use laravel::prelude::*;
use laravel::validation::Validate;
use laravel_mcp::{Input, Request, ToolResult};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::http::handlers::activity::{self, ActivityPage};
use crate::http::handlers::items::{self, SearchItems};
use crate::mcp::{caller, not_found};
use crate::models::Item;

#[derive(Deserialize, JsonSchema)]
pub struct ItemId {
    /// The item's id.
    item: i64,
}

pub async fn search_items(request: Request, Input(filters): Input<SearchItems>) -> ToolResult<Value> {
    filters.validate().await?;
    let Json(found) = items::search(caller(&request)?, Query(filters)).await?;

    Ok(json!({ "items": found }))
}

pub async fn get_item_history(request: Request, Input(args): Input<ItemId>) -> ToolResult<Value> {
    let item = Item::find(args.item).await?.ok_or_else(not_found)?;
    let Json(events) = items::events(caller(&request)?, item).await?;

    Ok(json!({ "events": events }))
}

pub async fn get_activity(request: Request, Input(page): Input<ActivityPage>) -> ToolResult<Value> {
    page.validate().await?;
    let Json(events) = activity::index(caller(&request)?, Query(page)).await?;

    Ok(json!({ "events": events }))
}
