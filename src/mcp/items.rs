use laravel::auth::Authenticated;
use laravel::http::NoContent;
use laravel::prelude::*;
use laravel::validation::Validate;
use laravel_mcp::{Input, Request, ToolResult, Validated};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::http::handlers::items::{self, ItemFilters, NewItem, UpdateItem};
use crate::mcp::{caller, not_found};
use crate::models::{Item, List};

#[derive(Deserialize, JsonSchema)]
pub struct ListItemsArgs {
    /// The list's id.
    list: i64,
    #[serde(flatten)]
    filters: ItemFilters,
}

#[derive(Deserialize, JsonSchema)]
pub struct AddItemArgs {
    /// The list's id.
    list: i64,
    #[serde(flatten)]
    input: NewItem,
}

#[derive(Deserialize, JsonSchema)]
pub struct UpdateItemArgs {
    /// The list's id.
    list: i64,
    /// The item's id.
    item: i64,
    #[serde(flatten)]
    input: UpdateItem,
}

#[laravel::input]
#[validate(authenticated)]
#[derive(JsonSchema)]
pub struct AddItems {
    /// The list's id.
    pub list: i64,
    /// The items to add, in order: 1 to 100.
    #[validate(required, max_items(100))]
    pub items: Vec<NewItem>,
}

#[derive(Deserialize, JsonSchema)]
pub struct ItemOnList {
    /// The list's id.
    list: i64,
    /// The item's id.
    item: i64,
}

pub(crate) async fn find_list(id: i64) -> laravel::Result<List> {
    List::find(id).await?.ok_or_else(not_found)
}

async fn find_item(id: i64) -> laravel::Result<Item> {
    Item::find(id).await?.ok_or_else(not_found)
}

pub async fn list_items(request: Request, Input(args): Input<ListItemsArgs>) -> ToolResult<Value> {
    args.filters.validate().await?;
    let list = find_list(args.list).await?;
    let Json(entries) = items::index(caller(&request)?, list, Query(args.filters)).await?;

    Ok(json!({ "items": entries }))
}

pub async fn add_item(request: Request, Input(args): Input<AddItemArgs>) -> ToolResult<Value> {
    args.input.validate().await?;
    let Authenticated(user) = caller(&request)?;
    let (entry, _) = items::put_on_list(&user, &find_list(args.list).await?, &args.input).await?;

    Ok(serde_json::to_value(entry)?)
}

pub async fn update_item(request: Request, Input(args): Input<UpdateItemArgs>) -> ToolResult<Value> {
    args.input.validate().await?;
    let list = find_list(args.list).await?;
    let item = find_item(args.item).await?;
    let Json(entry) = items::update(caller(&request)?, list, item, Valid(args.input)).await?;

    Ok(serde_json::to_value(entry)?)
}

pub async fn remove_item(request: Request, Input(args): Input<ItemOnList>) -> ToolResult<Value> {
    let list = find_list(args.list).await?;
    let item = find_item(args.item).await?;
    let NoContent = items::destroy(caller(&request)?, list, item).await?;

    Ok(json!({ "ok": true }))
}

pub async fn add_items(request: Request, Validated(input): Validated<AddItems>) -> ToolResult<Value> {
    let Authenticated(user) = caller(&request)?;
    let list = find_list(input.list).await?;
    let mut entries = Vec::with_capacity(input.items.len());

    for item in &input.items {
        entries.push(items::put_on_list(&user, &list, item).await?.0);
    }

    Ok(json!({ "items": entries }))
}
