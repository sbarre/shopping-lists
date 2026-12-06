use app::models::{Group, Store, User};
use laravel::testing::prelude::*;

async fn shared_list(app: &Application, user: &User) -> i64 {
    let created = app
        .post("/api/lists")
        .acting_as(user)
        .json(json!({ "name": "Weekly groceries" }))
        .await;

    created.assert_created();

    created.json()["id"].as_i64().expect("list id")
}

#[laravel::test]
async fn items_can_be_added_updated_and_deleted(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let group = laravel::model::create!(Group { name: "Dairy" }).await?;
    let list_id = shared_list(&app, &user).await;

    let created = app
        .post(format!("/api/lists/{list_id}/items"))
        .acting_as(&user)
        .json(json!({
            "name": "Milk",
            "quantity": "2.5",
            "groups": [group.id],
        }))
        .await;
    created.assert_created().assert_json(json!({
        "name": "Milk",
        "quantity": "2.5",
        "purchased": false,
        "groups": [{ "id": group.id, "name": "Dairy" }],
        "stores": [],
    }));

    let item_id = created.json()["id"].as_i64().expect("item id");

    let updated = app
        .patch(format!("/api/items/{item_id}"))
        .acting_as(&user)
        .json(json!({ "purchased": true }))
        .await;
    updated.assert_ok().assert_json(json!({ "purchased": true }));

    // The purchase toggle is idempotent: toggling to the current state is a no-op.
    app.patch(format!("/api/items/{item_id}"))
        .acting_as(&user)
        .json(json!({ "purchased": true }))
        .await
        .assert_ok()
        .assert_json(json!({ "purchased": true }));

    app.delete(format!("/api/items/{item_id}"))
        .acting_as(&user)
        .await
        .assert_no_content();

    app.get(format!("/api/lists/{list_id}/items"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json(json!([]));

    Ok(())
}

#[laravel::test]
async fn items_are_listed_alphabetically_ignoring_case(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let list_id = shared_list(&app, &user).await;

    for name in ["Milk", "bread", "Apples", "cheese"] {
        app.post(format!("/api/lists/{list_id}/items"))
            .acting_as(&user)
            .json(json!({ "name": name }))
            .await
            .assert_created();
    }

    let alphabetical = json!([
        { "name": "Apples" },
        { "name": "bread" },
        { "name": "cheese" },
        { "name": "Milk" },
    ]);

    app.get(format!("/api/lists/{list_id}/items"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json(alphabetical.clone());

    app.get(format!("/api/lists/{list_id}"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json(json!({ "items": alphabetical }));

    Ok(())
}

#[laravel::test]
async fn items_validate_quantity_and_associations(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let list_id = shared_list(&app, &user).await;

    // Quantity defaults to 1 when omitted.
    app.post(format!("/api/lists/{list_id}/items"))
        .acting_as(&user)
        .json(json!({ "name": "Bread" }))
        .await
        .assert_created()
        .assert_json(json!({ "quantity": "1" }));

    app.post(format!("/api/lists/{list_id}/items"))
        .acting_as(&user)
        .json(json!({ "name": "Nothing", "quantity": 0 }))
        .await
        .assert_invalid(&["quantity"]);

    app.post(format!("/api/lists/{list_id}/items"))
        .acting_as(&user)
        .json(json!({ "name": "Ghost", "groups": [999_999] }))
        .await
        .assert_invalid(&["groups.0"]);

    Ok(())
}

#[laravel::test]
async fn item_filters_pass_through_unassociated_items(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let corner_store = laravel::model::create!(Store { name: "Corner store" }).await?;
    let mega_store = laravel::model::create!(Store { name: "Mega store" }).await?;
    let list_id = shared_list(&app, &user).await;

    for (name, stores) in [
        ("Milk", vec![corner_store.id]),
        ("Eggs", vec![]),
        ("Soda", vec![mega_store.id]),
    ] {
        app.post(format!("/api/lists/{list_id}/items"))
            .acting_as(&user)
            .json(json!({ "name": name, "stores": stores }))
            .await
            .assert_created();
    }

    let items = app
        .get(format!("/api/lists/{list_id}/items?store={}", corner_store.id))
        .acting_as(&user)
        .await;
    items.assert_ok();
    let body = items.json();
    let names = body
        .as_array()
        .expect("items array")
        .iter()
        .map(|item| item["name"].as_str().expect("name"))
        .collect::<Vec<_>>();
    assert_eq!(
        names,
        ["Eggs", "Milk"],
        "Corner-store filter shows the store's items plus unassociated items"
    );

    let purchased = app
        .get(format!("/api/lists/{list_id}/items?purchased=true"))
        .acting_as(&user)
        .await;
    purchased.assert_ok().assert_json(json!([]));

    Ok(())
}

#[laravel::test]
async fn items_of_restricted_lists_are_invisible(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let outsider = User::factory().create().await?;

    let created = app
        .post("/api/lists")
        .acting_as(&owner)
        .json(json!({ "name": "Secret snacks", "shared": false }))
        .await;
    created.assert_created();
    let list_id = created.json()["id"].as_i64().expect("list id");

    let item = app
        .post(format!("/api/lists/{list_id}/items"))
        .acting_as(&owner)
        .json(json!({ "name": "Chocolate" }))
        .await;
    item.assert_created();
    let item_id = item.json()["id"].as_i64().expect("item id");

    app.get(format!("/api/lists/{list_id}/items"))
        .acting_as(&outsider)
        .await
        .assert_not_found();

    app.patch(format!("/api/items/{item_id}"))
        .acting_as(&outsider)
        .json(json!({ "purchased": true }))
        .await
        .assert_not_found();

    app.delete(format!("/api/items/{item_id}"))
        .acting_as(&outsider)
        .await
        .assert_not_found();

    Ok(())
}
