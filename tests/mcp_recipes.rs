use app::models::{List, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel_mcp::testing::InteractsWithMcp;
use serde_json::Value;

/// Each entry under `items` as (name, purchased).
fn entries(result: &Value) -> Vec<(String, bool)> {
    result["items"]
        .as_array()
        .unwrap_or_else(|| panic!("no items in {result:#}"))
        .iter()
        .map(|entry| {
            (
                entry["name"].as_str().expect("name").to_owned(),
                entry["purchased"].as_bool().expect("purchased"),
            )
        })
        .collect()
}

#[laravel::test]
async fn recipe_tools_mirror_the_recipes_api(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let list = create!(List {
        name: "Weekly",
        created_by: user.id,
    })
    .await?;
    let mcp = app.mcp("lists").acting_as(user.clone());

    let created = mcp
        .call_tool(
            "create_recipe",
            json!({ "name": "Pancakes", "list": list.id, "items": ["Flour", "Eggs"] }),
        )
        .await;
    created.assert_success().assert_json_path("name", "Pancakes");
    let recipe = created.json()["id"].clone();

    let on_list = mcp.call_tool("get_list", json!({ "list": list.id })).await.json();
    assert_eq!(
        entries(&on_list),
        [("Eggs".to_owned(), true), ("Flour".to_owned(), true)]
    );

    let to_buy = mcp.call_tool("add_recipe_to_list", json!({ "recipe": recipe })).await;
    to_buy.assert_success();
    assert_eq!(
        entries(&to_buy.json()),
        [("Eggs".to_owned(), false), ("Flour".to_owned(), false)]
    );

    let bought = mcp.call_tool("mark_recipe_bought", json!({ "recipe": recipe })).await;
    bought.assert_success();
    assert_eq!(
        entries(&bought.json()),
        [("Eggs".to_owned(), true), ("Flour".to_owned(), true)]
    );

    let updated = mcp
        .call_tool(
            "update_recipe",
            json!({ "recipe": recipe, "name": "Crêpes", "list": list.id, "items": ["Flour"] }),
        )
        .await;
    updated.assert_success().assert_json_path("name", "Crêpes");
    assert_eq!(updated.json()["items"].as_array().expect("items").len(), 1);

    let in_recipe = mcp
        .call_tool("list_items", json!({ "list": list.id, "recipe": recipe }))
        .await;
    in_recipe.assert_success();
    assert_eq!(entries(&in_recipe.json()), [("Flour".to_owned(), true)]);

    mcp.call_tool("list_items", json!({ "list": list.id, "recipe": 999_999 }))
        .await
        .assert_invalid("recipe");

    mcp.call_tool("get_recipe", json!({ "recipe": recipe }))
        .await
        .assert_success()
        .assert_json_path("items.0.name", "Flour");

    let listed = mcp.call_tool("list_recipes", json!({})).await;
    listed.assert_success();
    assert_eq!(listed.json()["recipes"][0]["name"], "Crêpes");

    mcp.call_tool("delete_recipe", json!({ "recipe": recipe }))
        .await
        .assert_success()
        .assert_json_path("ok", true);
    let gone = mcp.call_tool("get_recipe", json!({ "recipe": recipe })).await;
    gone.assert_error();
    assert_eq!(gone.text(), "Not Found");

    Ok(())
}

#[laravel::test]
async fn a_recipe_whose_list_was_deleted_cannot_be_bought(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let list = create!(List {
        name: "Weekly",
        created_by: user.id,
    })
    .await?;
    let mcp = app.mcp("lists").acting_as(user);
    let recipe = mcp
        .call_tool(
            "create_recipe",
            json!({ "name": "Toast", "list": list.id, "items": ["Bread"] }),
        )
        .await
        .json()["id"]
        .clone();

    mcp.call_tool("delete_list", json!({ "list": list.id }))
        .await
        .assert_success();

    mcp.call_tool("add_recipe_to_list", json!({ "recipe": recipe }))
        .await
        .assert_invalid("list");

    Ok(())
}
