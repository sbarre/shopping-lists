use app::models::{Item, ItemEvent, List, Store, User, status};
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
    assert_eq!(List::find(list).await?.expect("kept").status, status::DELETED);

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

async fn weekly(user: &User) -> laravel::Result<List> {
    create!(List {
        name: "Weekly",
        created_by: user.id,
    })
    .await
}

#[laravel::test]
async fn add_item_adds_by_name_and_audits(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let list = weekly(&user).await?;
    let mcp = app.mcp("lists").acting_as(user.clone());

    let added = mcp
        .call_tool("add_item", json!({ "list": list.id, "name": " Milk ", "quantity": 2 }))
        .await;
    added
        .assert_success()
        .assert_json_path("name", "Milk")
        .assert_json_path("quantity", "2")
        .assert_json_path("purchased", false);
    let milk = added.json()["id"].as_i64().expect("item id");

    mcp.call_tool("add_item", json!({ "list": list.id, "name": "milk" }))
        .await
        .assert_success()
        .assert_json_path("id", milk);
    let entries = app
        .get(format!("/api/lists/{}/items", list.id))
        .acting_as(&user)
        .await
        .json();
    assert_eq!(entries.as_array().expect("entries").len(), 1);

    let created = ItemEvent::query()
        .filter(ItemEvent::item_id.eq(milk))
        .filter(ItemEvent::action.eq("created"))
        .first()
        .await?
        .expect("a created event");
    assert_eq!(created.actor_id, user.id);
    assert_eq!(created.list_id, Some(list.id));

    Ok(())
}

#[laravel::test]
async fn list_items_filters_like_the_api(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let corner = create!(Store { name: "Corner" }).await?;
    let mega = create!(Store { name: "Mega" }).await?;
    let mcp = app.mcp("lists").acting_as(user.clone());
    let list = mcp
        .call_tool(
            "create_list",
            json!({ "name": "Weekly", "stores": [corner.id, mega.id] }),
        )
        .await
        .json()["id"]
        .as_i64()
        .expect("list id");

    for (name, stores) in [("Milk", vec![corner.id]), ("Bread", vec![]), ("Eggs", vec![mega.id])] {
        mcp.call_tool("add_item", json!({ "list": list, "name": name, "stores": stores }))
            .await
            .assert_success();
    }

    let at_corner = mcp
        .call_tool("list_items", json!({ "list": list, "store": corner.id }))
        .await;
    at_corner.assert_success();
    let names: Vec<String> = at_corner.json()["items"]
        .as_array()
        .expect("items")
        .iter()
        .map(|entry| entry["name"].as_str().expect("name").to_owned())
        .collect();
    assert_eq!(names, ["Bread", "Milk"]);

    mcp.call_tool("list_items", json!({ "list": list, "store": 999_999 }))
        .await
        .assert_invalid("store");

    Ok(())
}

#[laravel::test]
async fn update_item_changes_only_what_it_names(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let list = weekly(&user).await?;
    let mcp = app.mcp("lists").acting_as(user);
    let milk = mcp
        .call_tool("add_item", json!({ "list": list.id, "name": "Milk" }))
        .await
        .json()["id"]
        .as_i64()
        .expect("item id");

    mcp.call_tool(
        "update_item",
        json!({ "list": list.id, "item": milk, "notes": "blue one" }),
    )
    .await
    .assert_json_path("notes", "blue one");

    mcp.call_tool(
        "update_item",
        json!({ "list": list.id, "item": milk, "purchased": true }),
    )
    .await
    .assert_success()
    .assert_json_path("purchased", true)
    .assert_json_path("notes", "blue one");

    mcp.call_tool("update_item", json!({ "list": list.id, "item": milk, "notes": null }))
        .await
        .assert_success()
        .assert_json_path("notes", serde_json::Value::Null);

    mcp.call_tool("update_item", json!({ "list": list.id, "item": milk, "quantity": 0 }))
        .await
        .assert_invalid("quantity");

    let undecodable = mcp.call_tool("add_item", json!({ "list": "x", "name": "Milk" })).await;
    undecodable.assert_error();
    assert!(
        undecodable.text().starts_with("The arguments are invalid"),
        "{}",
        undecodable.text()
    );

    Ok(())
}

#[laravel::test]
async fn an_item_off_the_list_is_not_found(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let on = weekly(&user).await?;
    let off = weekly(&user).await?;
    let mcp = app.mcp("lists").acting_as(user);
    let milk = mcp
        .call_tool("add_item", json!({ "list": on.id, "name": "Milk" }))
        .await
        .json()["id"]
        .as_i64()
        .expect("item id");

    let updated = mcp
        .call_tool(
            "update_item",
            json!({ "list": off.id, "item": milk, "purchased": true }),
        )
        .await;
    updated.assert_error();
    assert_eq!(updated.text(), "Not Found");

    let removed = mcp
        .call_tool("remove_item", json!({ "list": off.id, "item": milk }))
        .await;
    removed.assert_error();
    assert_eq!(removed.text(), "Not Found");

    Ok(())
}

#[laravel::test]
async fn remove_item_keeps_the_catalogue_item(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let list = weekly(&user).await?;
    let mcp = app.mcp("lists").acting_as(user.clone());
    let milk = mcp
        .call_tool("add_item", json!({ "list": list.id, "name": "Milk" }))
        .await
        .json()["id"]
        .as_i64()
        .expect("item id");

    mcp.call_tool("remove_item", json!({ "list": list.id, "item": milk }))
        .await
        .assert_success()
        .assert_json_path("ok", true);

    let entries = app
        .get(format!("/api/lists/{}/items", list.id))
        .acting_as(&user)
        .await
        .json();
    assert_eq!(entries, json!([]));
    assert!(Item::find(milk).await?.is_some());

    Ok(())
}

async fn entries_on(app: &Application, user: &User, list: &List) -> usize {
    app.get(format!("/api/lists/{}/items", list.id))
        .acting_as(user)
        .await
        .json()
        .as_array()
        .expect("entries")
        .len()
}

#[laravel::test]
async fn add_items_adds_each_in_order(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let list = weekly(&user).await?;

    let added = app
        .mcp("lists")
        .acting_as(user.clone())
        .call_tool(
            "add_items",
            json!({ "list": list.id, "items": [
                { "name": "Milk" },
                { "name": "Eggs", "quantity": 12 },
                { "name": "milk" },
            ] }),
        )
        .await;
    added
        .assert_success()
        .assert_json_path("items.0.name", "Milk")
        .assert_json_path("items.1.quantity", "12");
    let items = added.json()["items"].as_array().expect("items").clone();
    assert_eq!(items.len(), 3);
    assert_eq!(items[2]["id"], items[0]["id"]);
    assert_eq!(entries_on(&app, &user, &list).await, 2);

    Ok(())
}

#[laravel::test]
async fn one_invalid_item_adds_nothing(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let list = weekly(&user).await?;
    let mcp = app.mcp("lists").acting_as(user.clone());

    mcp.call_tool(
        "add_items",
        json!({ "list": list.id, "items": [{ "name": "Milk" }, { "name": "   " }] }),
    )
    .await
    .assert_invalid("items.1.name");

    mcp.call_tool("add_items", json!({ "list": list.id, "items": [] }))
        .await
        .assert_invalid("items");

    let too_many: Vec<_> = (0..101).map(|n| json!({ "name": format!("Thing {n}") })).collect();
    mcp.call_tool("add_items", json!({ "list": list.id, "items": too_many }))
        .await
        .assert_invalid("items");

    assert_eq!(entries_on(&app, &user, &list).await, 0);

    Ok(())
}

#[laravel::test]
async fn add_items_on_an_invisible_list_is_not_found(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let outsider = User::factory().create().await?;
    let hidden = create!(List {
        name: "Secret",
        created_by: owner.id,
        shared: false,
    })
    .await?;

    let refused = app
        .mcp("lists")
        .acting_as(outsider)
        .call_tool("add_items", json!({ "list": hidden.id, "items": [{ "name": "Milk" }] }))
        .await;
    refused.assert_error();
    assert_eq!(refused.text(), "Not Found");
    assert_eq!(Item::query().filter(Item::name.eq("Milk")).count().await?, 0);

    Ok(())
}
