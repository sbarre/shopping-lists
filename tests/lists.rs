use app::models::{Group, User};
use laravel::testing::prelude::*;

fn visible_to_of(response: &laravel::testing::TestResponse) -> Vec<i64> {
    response.json()["visible_to"]
        .as_array()
        .expect("visible_to users")
        .iter()
        .map(|user| user["id"].as_i64().expect("user id"))
        .collect()
}

fn names_of(response: &laravel::testing::TestResponse) -> Vec<String> {
    let body = response.json();

    body.as_array()
        .expect("array of lists")
        .iter()
        .map(|list| list["name"].as_str().expect("name").to_string())
        .collect()
}

#[laravel::test]
async fn restricted_lists_are_invisible_to_other_users(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let member = User::factory().create().await?;
    let outsider = User::factory().create().await?;

    let created = app
        .post("/api/lists")
        .acting_as(&owner)
        .json(json!({
            "name": "Weekly groceries",
            "shared": false,
            "visible_to": [member.id],
        }))
        .await;
    created
        .assert_created()
        .assert_json(json!({ "name": "Weekly groceries", "shared": false }));

    let list_id = created.json()["id"].as_i64().expect("created list id");

    app.get(format!("/api/lists/{list_id}"))
        .acting_as(&owner)
        .await
        .assert_ok();

    app.get(format!("/api/lists/{list_id}"))
        .acting_as(&member)
        .await
        .assert_ok();

    // The intent requires 404, never 403: an outsider can't tell the list exists.
    app.get(format!("/api/lists/{list_id}"))
        .acting_as(&outsider)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_index_shows_only_visible_lists_with_item_counts(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let member = User::factory().create().await?;
    let outsider = User::factory().create().await?;

    let shared = app
        .post("/api/lists")
        .acting_as(&owner)
        .json(json!({ "name": "Weekly groceries" }))
        .await;
    shared.assert_created();
    let shared_id = shared.json()["id"].as_i64().expect("shared list id");

    let restricted = app
        .post("/api/lists")
        .acting_as(&owner)
        .json(json!({ "name": "Secret snacks", "shared": false, "visible_to": [member.id] }))
        .await;
    restricted.assert_created();

    for name in ["Milk", "Eggs"] {
        app.post(format!("/api/lists/{shared_id}/items"))
            .acting_as(&owner)
            .json(json!({ "name": name }))
            .await
            .assert_created();
    }

    // Newest first.
    let index = app.get("/api/lists").acting_as(&member).await;
    index.assert_ok();
    assert_eq!(names_of(&index), ["Secret snacks", "Weekly groceries"]);

    let body = index.json();
    let weekly_count = body[1]["items_count"].as_i64().expect("items_count");
    assert_eq!(weekly_count, 2, "the index carries each list's item count");

    let outsider_index = app.get("/api/lists").acting_as(&outsider).await;
    outsider_index.assert_ok();
    assert_eq!(names_of(&outsider_index), ["Weekly groceries"]);

    let show = app.get(format!("/api/lists/{shared_id}")).acting_as(&member).await;
    show.assert_ok();
    let show_body = show.json();
    let items = show_body["items"].as_array().expect("items");
    assert_eq!(items.len(), 2, "show carries the list's items");

    Ok(())
}

#[laravel::test]
async fn a_list_can_be_renamed_and_restricted(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let member = User::factory().create().await?;
    let outsider = User::factory().create().await?;

    let created = app
        .post("/api/lists")
        .acting_as(&owner)
        .json(json!({ "name": "Weekly groceries" }))
        .await;
    created.assert_created();
    let list_id = created.json()["id"].as_i64().expect("list id");

    app.patch(format!("/api/lists/{list_id}"))
        .acting_as(&owner)
        .json(json!({ "name": "House groceries" }))
        .await
        .assert_ok()
        .assert_json(json!({ "name": "House groceries" }));

    let restricted = app
        .patch(format!("/api/lists/{list_id}"))
        .acting_as(&owner)
        .json(json!({ "shared": false, "visible_to": [member.id] }))
        .await;
    restricted
        .assert_ok()
        .assert_json(json!({ "shared": false, "visible_to": [{ "name": member.name }] }))
        .assert_json_missing_path("visible_to.0.email");
    assert_eq!(visible_to_of(&restricted), [member.id]);

    // Members can see who else the list is visible to.
    let seen = app.get(format!("/api/lists/{list_id}")).acting_as(&member).await;
    seen.assert_ok();
    assert_eq!(visible_to_of(&seen), [member.id]);

    let index = app.get("/api/lists").acting_as(&member).await;
    assert_eq!(index.json()[0]["visible_to"][0]["id"].as_i64(), Some(member.id));

    app.get(format!("/api/lists/{list_id}"))
        .acting_as(&outsider)
        .await
        .assert_not_found();

    // visible_to alongside shared = true is a validation error.
    app.patch(format!("/api/lists/{list_id}"))
        .acting_as(&owner)
        .json(json!({ "shared": true, "visible_to": [member.id] }))
        .await
        .assert_invalid(&["visible_to"]);

    app.patch(format!("/api/lists/{list_id}"))
        .acting_as(&owner)
        .json(json!({ "shared": false, "visible_to": [999_999] }))
        .await
        .assert_invalid(&["visible_to.0"]);

    let cleared = app
        .patch(format!("/api/lists/{list_id}"))
        .acting_as(&owner)
        .json(json!({ "visible_to": [] }))
        .await;
    cleared.assert_ok();
    assert!(visible_to_of(&cleared).is_empty());

    Ok(())
}

#[laravel::test]
async fn deleting_a_list_removes_its_items(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let group = laravel::model::create!(Group { name: "Dairy" }).await?;

    let created = app
        .post("/api/lists")
        .acting_as(&user)
        .json(json!({ "name": "Weekly groceries" }))
        .await;
    created.assert_created();
    let list_id = created.json()["id"].as_i64().expect("list id");

    let item = app
        .post(format!("/api/lists/{list_id}/items"))
        .acting_as(&user)
        .json(json!({ "name": "Milk", "groups": [group.id] }))
        .await;
    item.assert_created();
    let item_id = item.json()["id"].as_i64().expect("item id");

    app.delete(format!("/api/lists/{list_id}"))
        .acting_as(&user)
        .await
        .assert_no_content();

    app.get(format!("/api/lists/{list_id}"))
        .acting_as(&user)
        .await
        .assert_not_found();

    app.patch(format!("/api/items/{item_id}"))
        .acting_as(&user)
        .json(json!({ "purchased": true }))
        .await
        .assert_not_found();

    app.assert_database_missing("items", json!({ "id": item_id })).await;
    app.assert_database_missing("group_item", json!({ "item_id": item_id }))
        .await;

    // The group survives; only its association with the deleted item is gone.
    app.assert_database_has("groups", json!({ "id": group.id, "name": "Dairy" }))
        .await;

    Ok(())
}
