use laravel::http::{Created, NoContent};
use laravel::prelude::*;
use laravel::validation::Validate;
use laravel_mcp::{Input, Request, ToolResult, Validated};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::http::handlers::lists::{self, NewList, UpdateList};
use crate::mcp::{caller, not_found};
use crate::models::List;

#[derive(Deserialize, JsonSchema)]
pub struct ListId {
    /// The list's id.
    list: i64,
}

#[derive(Deserialize, JsonSchema)]
pub struct UpdateListArgs {
    /// The list's id.
    list: i64,
    #[serde(flatten)]
    input: UpdateList,
}

async fn find(id: i64) -> laravel::Result<List> {
    List::find(id).await?.ok_or_else(not_found)
}

pub async fn list_lists(request: Request) -> ToolResult<Value> {
    let Json(lists) = lists::index(caller(&request)?).await?;

    Ok(json!({ "lists": lists }))
}

pub async fn get_list(request: Request, Input(args): Input<ListId>) -> ToolResult<Value> {
    let Json(list) = lists::show(caller(&request)?, find(args.list).await?).await?;

    Ok(list)
}

pub async fn create_list(request: Request, Validated(input): Validated<NewList>) -> ToolResult<Value> {
    let Created(list) = lists::store(caller(&request)?, Valid(input)).await?;

    Ok(serde_json::to_value(list)?)
}

pub async fn update_list(request: Request, Input(args): Input<UpdateListArgs>) -> ToolResult<Value> {
    args.input.validate().await?;
    let Json(list) = lists::update(caller(&request)?, find(args.list).await?, Valid(args.input)).await?;

    Ok(serde_json::to_value(list)?)
}

pub async fn delete_list(request: Request, Input(args): Input<ListId>) -> ToolResult<Value> {
    let NoContent = lists::destroy(caller(&request)?, find(args.list).await?).await?;

    Ok(json!({ "ok": true }))
}
