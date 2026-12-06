use app::models::{List, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel_mcp::testing::InteractsWithMcp;
use serde_json::Value;

fn names(result: &Value, key: &str) -> Vec<String> {
    result[key]
        .as_array()
        .unwrap_or_else(|| panic!("no `{key}` in {result:#}"))
        .iter()
        .map(|record| record["name"].as_str().expect("name").to_owned())
        .collect()
}

#[laravel::test]
async fn search_and_history_follow_visibility(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;
    let shared = create!(List {
        name: "Weekly",
        created_by: user.id,
    })
    .await?;
    let hidden = create!(List {
        name: "Secret",
        created_by: other.id,
        shared: false,
    })
    .await?;
    let mcp = app.mcp("lists").acting_as(user.clone());

    let oat = mcp
        .call_tool("add_item", json!({ "list": shared.id, "name": "Oat milk" }))
        .await
        .json()["id"]
        .clone();
    let secret = app
        .mcp("lists")
        .acting_as(other)
        .call_tool("add_item", json!({ "list": hidden.id, "name": "Secret milk" }))
        .await
        .json()["id"]
        .clone();

    let found = mcp.call_tool("search_items", json!({ "q": "MILK" })).await;
    found.assert_success();
    assert_eq!(names(&found.json(), "items"), ["Oat milk"]);

    mcp.call_tool("get_item_history", json!({ "item": oat }))
        .await
        .assert_success()
        .assert_json_path("events.0.action", "created");
    let invisible = mcp.call_tool("get_item_history", json!({ "item": secret })).await;
    invisible.assert_error();
    assert_eq!(invisible.text(), "Not Found");

    let activity = mcp.call_tool("get_activity", json!({})).await.json();
    let events = activity["events"].as_array().expect("events");
    assert!(!events.is_empty(), "{activity:#}");
    let oldest = events.last().expect("an event")["id"].clone();
    mcp.call_tool("get_activity", json!({ "before": oldest }))
        .await
        .assert_json_path("events", json!([]));

    Ok(())
}

#[laravel::test]
async fn groups_and_stores_round_trip(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let mcp = app.mcp("lists").acting_as(user);

    for (noun, plural) in [("group", "groups"), ("store", "stores")] {
        let created = mcp
            .call_tool(&format!("create_{noun}"), json!({ "name": "Produce" }))
            .await;
        created.assert_success().assert_json_path("name", "Produce");
        let produce = created.json()["id"].clone();

        mcp.call_tool(&format!("create_{noun}"), json!({ "name": "Produce" }))
            .await
            .assert_invalid("name");

        mcp.call_tool(&format!("rename_{noun}"), json!({ noun: produce, "name": "Produce" }))
            .await
            .assert_success();

        mcp.call_tool(&format!("create_{noun}"), json!({ "name": "Dairy" }))
            .await
            .assert_success();
        mcp.call_tool(&format!("rename_{noun}"), json!({ noun: produce, "name": "Dairy" }))
            .await
            .assert_invalid("name");

        let listed = mcp.call_tool(&format!("list_{plural}"), json!({})).await;
        listed.assert_success();
        assert_eq!(names(&listed.json(), plural), ["Dairy", "Produce"]);

        mcp.call_tool(&format!("delete_{noun}"), json!({ noun: produce }))
            .await
            .assert_success()
            .assert_json_path("ok", true);
    }

    Ok(())
}
