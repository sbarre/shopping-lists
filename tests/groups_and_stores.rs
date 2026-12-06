use app::models::User;
use laravel::prelude::*;
use laravel::testing::prelude::*;

#[laravel::test]
async fn groups_and_stores_support_the_full_crud_shape(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let dairy = app
        .post("/api/groups")
        .acting_as(&user)
        .json(json!({ "name": "Dairy" }))
        .await;
    dairy.assert_created();
    let dairy_id = dairy.json()["id"].as_i64().expect("group id");

    for name in ["Bakery", "canned goods"] {
        app.post("/api/groups")
            .acting_as(&user)
            .json(json!({ "name": name }))
            .await
            .assert_created();
    }

    // Duplicate names are rejected.
    app.post("/api/groups")
        .acting_as(&user)
        .json(json!({ "name": "Dairy" }))
        .await
        .assert_invalid(&["name"]);

    // The index is alphabetical, ignoring case.
    let index = app.get("/api/groups").acting_as(&user).await;
    index.assert_ok();
    let body = index.json();
    let names = body
        .as_array()
        .expect("array of groups")
        .iter()
        .map(|group| group["name"].as_str().expect("name"))
        .collect::<Vec<_>>();
    assert_eq!(names, ["Bakery", "canned goods", "Dairy"]);

    // Renaming works, but not into another record's name.
    app.patch(format!("/api/groups/{dairy_id}"))
        .acting_as(&user)
        .json(json!({ "name": "Chilled" }))
        .await
        .assert_ok()
        .assert_json(json!({ "name": "Chilled" }));

    app.patch(format!("/api/groups/{dairy_id}"))
        .acting_as(&user)
        .json(json!({ "name": "Bakery" }))
        .await
        .assert_invalid(&["name"]);

    // Keeping its own name is not a duplicate.
    app.patch(format!("/api/groups/{dairy_id}"))
        .acting_as(&user)
        .json(json!({ "name": "Chilled" }))
        .await
        .assert_ok();

    // Stores mirror groups exactly.
    let corner = app
        .post("/api/stores")
        .acting_as(&user)
        .json(json!({ "name": "Corner Shop" }))
        .await;
    corner.assert_created();
    let corner_id = corner.json()["id"].as_i64().expect("store id");

    app.post("/api/stores")
        .acting_as(&user)
        .json(json!({ "name": "Corner Shop" }))
        .await
        .assert_invalid(&["name"]);

    app.post("/api/stores")
        .acting_as(&user)
        .json(json!({ "name": "aldi" }))
        .await
        .assert_created();

    app.get("/api/stores")
        .acting_as(&user)
        .await
        .assert_json(json!([{ "name": "aldi" }, { "name": "Corner Shop" }]));

    app.patch(format!("/api/stores/{corner_id}"))
        .acting_as(&user)
        .json(json!({ "name": "Corner Shop" }))
        .await
        .assert_ok();

    app.delete(format!("/api/stores/{corner_id}"))
        .acting_as(&user)
        .await
        .assert_no_content();

    Ok(())
}

#[laravel::test]
async fn deleting_a_group_or_store_detaches_it_from_items_and_lists(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let group = app
        .post("/api/groups")
        .acting_as(&user)
        .json(json!({ "name": "Dairy" }))
        .await;
    group.assert_created();
    let group_id = group.json()["id"].as_i64().expect("group id");

    let store = app
        .post("/api/stores")
        .acting_as(&user)
        .json(json!({ "name": "Corner Shop" }))
        .await;
    store.assert_created();
    let store_id = store.json()["id"].as_i64().expect("store id");

    let list = app
        .post("/api/lists")
        .acting_as(&user)
        .json(json!({ "name": "Weekly groceries", "groups": [group_id], "stores": [store_id] }))
        .await;
    list.assert_created();
    let list_id = list.json()["id"].as_i64().expect("list id");

    let item = app
        .post(format!("/api/lists/{list_id}/items"))
        .acting_as(&user)
        .json(json!({ "name": "Milk", "groups": [group_id], "stores": [store_id] }))
        .await;
    item.assert_created();
    let item_id = item.json()["id"].as_i64().expect("item id");

    app.delete(format!("/api/groups/{group_id}"))
        .acting_as(&user)
        .await
        .assert_no_content();

    // The item survives; only the group association is gone. Its store is untouched.
    let show = app.get(format!("/api/lists/{list_id}")).acting_as(&user).await;
    show.assert_ok();
    let body = show.json();
    let items = body["items"].as_array().expect("items");
    assert_eq!(items.len(), 1, "the item survives");
    assert_eq!(items[0]["id"].as_i64(), Some(item_id));
    assert!(
        items[0]["groups"].as_array().expect("groups").is_empty(),
        "the group association is gone"
    );
    assert_eq!(
        items[0]["stores"][0]["name"].as_str(),
        Some("Corner Shop"),
        "the store association is untouched"
    );
    assert!(
        body["groups"].as_array().expect("list groups").is_empty(),
        "the list no longer offers the group"
    );
    assert_eq!(
        body["stores"][0]["name"], "Corner Shop",
        "the list still offers its store"
    );

    // And the item is still fully editable.
    app.patch(format!("/api/lists/{list_id}/items/{item_id}"))
        .acting_as(&user)
        .json(json!({ "purchased": true }))
        .await
        .assert_ok();

    Ok(())
}
