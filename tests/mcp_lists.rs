use app::models::{List, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel_mcp::testing::InteractsWithMcp;

#[laravel::test]
async fn list_tools_mirror_the_lists_api(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let other = User::factory().create().await?;
    let mcp = app.mcp("lists").acting_as(owner.clone());

    let created = mcp.call_tool("create_list", json!({ "name": "Weekly" })).await;
    created
        .assert_success()
        .assert_json_path("created_by", owner.id)
        .assert_json_path("shared", true);
    let list = created.json()["id"].as_i64().expect("list id");

    mcp.call_tool("update_list", json!({ "list": list, "name": "Groceries" }))
        .await
        .assert_success()
        .assert_json_path("name", "Groceries")
        .assert_json_path("shared", true);

    let lists = mcp.call_tool("list_lists", json!({})).await;
    lists.assert_success();
    assert_eq!(lists.json()["lists"][0]["name"], "Groceries");

    mcp.call_tool("get_list", json!({ "list": list }))
        .await
        .assert_success()
        .assert_json_path("items", json!([]));

    mcp.call_tool(
        "create_list",
        json!({ "name": "X", "shared": true, "visible_to": [other.id] }),
    )
    .await
    .assert_invalid("visible_to");

    mcp.call_tool("delete_list", json!({ "list": list }))
        .await
        .assert_success()
        .assert_json_path("ok", true);
    assert!(List::find(list).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn missing_and_invisible_lists_are_alike(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let outsider = User::factory().create().await?;
    let hidden = create!(List {
        name: "Secret",
        created_by: owner.id,
        shared: false,
    })
    .await?;
    let mcp = app.mcp("lists").acting_as(outsider);

    let invisible = mcp.call_tool("get_list", json!({ "list": hidden.id })).await;
    let missing = mcp.call_tool("get_list", json!({ "list": 999_999 })).await;
    invisible.assert_error();
    missing.assert_error();
    assert_eq!(invisible.text(), "Not Found");
    assert_eq!(missing.text(), invisible.text());

    let renamed = mcp
        .call_tool("update_list", json!({ "list": hidden.id, "name": "Mine" }))
        .await;
    renamed.assert_error();
    assert_eq!(renamed.text(), "Not Found");

    let deleted = mcp.call_tool("delete_list", json!({ "list": hidden.id })).await;
    deleted.assert_error();
    assert_eq!(deleted.text(), "Not Found");
    assert!(List::find(hidden.id).await?.is_some());

    Ok(())
}
