use laravel::http::{Created, NoContent};
use laravel::prelude::*;
use laravel::validation::Validate;
use laravel_mcp::{Input, Request, ToolResult, Validated};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::http::handlers::groups::{self, NewGroup, UpdateGroup};
use crate::http::handlers::stores::{self, NewStore, UpdateStore};
use crate::mcp::{caller, not_found};
use crate::models::{Group, Store};

#[derive(Deserialize, JsonSchema)]
pub struct GroupId {
    /// The group's id.
    group: i64,
}

#[derive(Deserialize, JsonSchema)]
pub struct RenameGroup {
    /// The group's id.
    group: i64,
    #[serde(flatten)]
    input: UpdateGroup,
}

#[derive(Deserialize, JsonSchema)]
pub struct StoreId {
    /// The store's id.
    store: i64,
}

#[derive(Deserialize, JsonSchema)]
pub struct RenameStore {
    /// The store's id.
    store: i64,
    #[serde(flatten)]
    input: UpdateStore,
}

pub async fn list_groups(request: Request) -> ToolResult<Value> {
    let Json(all) = groups::index(caller(&request)?).await?;

    Ok(json!({ "groups": all }))
}

pub async fn create_group(request: Request, Validated(input): Validated<NewGroup>) -> ToolResult<Value> {
    let Created(group) = groups::store(caller(&request)?, Valid(input)).await?;

    Ok(serde_json::to_value(group)?)
}

pub async fn rename_group(request: Request, Input(args): Input<RenameGroup>) -> ToolResult<Value> {
    args.input.validate().await?;
    let group = Group::find(args.group).await?.ok_or_else(not_found)?;
    let Json(group) = groups::update(caller(&request)?, group, Valid(args.input)).await?;

    Ok(serde_json::to_value(group)?)
}

pub async fn delete_group(request: Request, Input(args): Input<GroupId>) -> ToolResult<Value> {
    let group = Group::find(args.group).await?.ok_or_else(not_found)?;
    let NoContent = groups::destroy(caller(&request)?, group).await?;

    Ok(json!({ "ok": true }))
}

pub async fn list_stores(request: Request) -> ToolResult<Value> {
    let Json(all) = stores::index(caller(&request)?).await?;

    Ok(json!({ "stores": all }))
}

pub async fn create_store(request: Request, Validated(input): Validated<NewStore>) -> ToolResult<Value> {
    let Created(store) = stores::store(caller(&request)?, Valid(input)).await?;

    Ok(serde_json::to_value(store)?)
}

pub async fn rename_store(request: Request, Input(args): Input<RenameStore>) -> ToolResult<Value> {
    args.input.validate().await?;
    let store = Store::find(args.store).await?.ok_or_else(not_found)?;
    let Json(store) = stores::update(caller(&request)?, store, Valid(args.input)).await?;

    Ok(serde_json::to_value(store)?)
}

pub async fn delete_store(request: Request, Input(args): Input<StoreId>) -> ToolResult<Value> {
    let store = Store::find(args.store).await?.ok_or_else(not_found)?;
    let NoContent = stores::destroy(caller(&request)?, store).await?;

    Ok(json!({ "ok": true }))
}
