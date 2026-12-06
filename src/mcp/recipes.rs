use laravel::http::{Created, NoContent};
use laravel::prelude::*;
use laravel::validation::Validate;
use laravel_mcp::{Input, Request, ToolResult, Validated};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::http::handlers::recipe_to_buy;
use crate::http::handlers::recipes::{self, RecipeInput};
use crate::mcp::{caller, not_found};
use crate::models::Recipe;

#[derive(Deserialize, JsonSchema)]
pub struct RecipeId {
    /// The recipe's id.
    recipe: i64,
}

#[derive(Deserialize, JsonSchema)]
pub struct UpdateRecipeArgs {
    /// The recipe's id.
    recipe: i64,
    #[serde(flatten)]
    input: RecipeInput,
}

async fn find(id: i64) -> laravel::Result<Recipe> {
    Recipe::find(id).await?.ok_or_else(not_found)
}

pub async fn list_recipes(request: Request) -> ToolResult<Value> {
    let Json(all) = recipes::index(caller(&request)?).await?;

    Ok(json!({ "recipes": all }))
}

pub async fn get_recipe(request: Request, Input(args): Input<RecipeId>) -> ToolResult<Value> {
    let Json(recipe) = recipes::show(caller(&request)?, find(args.recipe).await?).await?;

    Ok(serde_json::to_value(recipe)?)
}

pub async fn create_recipe(request: Request, Validated(input): Validated<RecipeInput>) -> ToolResult<Value> {
    let Created(recipe) = recipes::store(caller(&request)?, Valid(input)).await?;

    Ok(serde_json::to_value(recipe)?)
}

pub async fn update_recipe(request: Request, Input(args): Input<UpdateRecipeArgs>) -> ToolResult<Value> {
    args.input.validate().await?;
    let recipe = find(args.recipe).await?;
    let Json(recipe) = recipes::update(caller(&request)?, recipe, Valid(args.input)).await?;

    Ok(serde_json::to_value(recipe)?)
}

pub async fn delete_recipe(request: Request, Input(args): Input<RecipeId>) -> ToolResult<Value> {
    let NoContent = recipes::destroy(caller(&request)?, find(args.recipe).await?).await?;

    Ok(json!({ "ok": true }))
}

pub async fn add_recipe_to_list(request: Request, Input(args): Input<RecipeId>) -> ToolResult<Value> {
    let Json(entries) = recipe_to_buy::store(caller(&request)?, find(args.recipe).await?).await?;

    Ok(json!({ "items": entries }))
}

pub async fn mark_recipe_bought(request: Request, Input(args): Input<RecipeId>) -> ToolResult<Value> {
    let Json(entries) = recipe_to_buy::destroy(caller(&request)?, find(args.recipe).await?).await?;

    Ok(json!({ "items": entries }))
}
