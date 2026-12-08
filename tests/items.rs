use app::models::{Group, Store, User};
use laravel::testing::prelude::*;

async fn new_list(app: &Application, user: &User, body: serde_json::Value) -> i64 {
    let created = app.post("/api/lists").acting_as(user).json(body).await;
    created.assert_created();

    created.json()["id"].as_i64().expect("list id")
}

async fn shared_list(app: &Application, user: &User) -> i64 {
    new_list(app, user, json!({ "name": "Weekly groceries" })).await
}

async fn add(app: &Application, user: &User, list_id: i64, body: serde_json::Value) -> laravel::testing::TestResponse {
    app.post(format!("/api/lists/{list_id}/items"))
        .acting_as(user)
        .json(body)
        .await
}

fn names_of(response: &laravel::testing::TestResponse) -> Vec<String> {
    response
        .json()
        .as_array()
        .expect("array of items")
        .iter()
        .map(|item| item["name"].as_str().expect("name").to_string())
        .collect()
}

#[laravel::test]
async fn items_can_be_added_updated_and_removed(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let group = laravel::model::create!(Group { name: "Dairy" }).await?;
    let list_id = shared_list(&app, &user).await;

    let created = add(
        &app,
        &user,
        list_id,
        json!({ "name": "Milk", "quantity": "2.5", "groups": [group.id] }),
    )
    .await;
    let item_id = created.json()["id"].as_i64().expect("item id");
    created.assert_created().assert_exact_json(json!({
        "id": item_id,
        "list_id": list_id,
        "name": "Milk",
        "quantity": "2.5",
        "purchased": false,
        "notes": null,
        "groups": [{ "id": group.id, "name": "Dairy" }],
        "stores": [],
    }));

    let item = format!("/api/lists/{list_id}/items/{item_id}");

    app.patch(&item)
        .acting_as(&user)
        .json(json!({ "purchased": true }))
        .await
        .assert_ok()
        .assert_json(json!({ "purchased": true }));

    // The purchase toggle is idempotent: toggling to the current state is a no-op.
    app.patch(&item)
        .acting_as(&user)
        .json(json!({ "purchased": true }))
        .await
        .assert_ok()
        .assert_json(json!({ "purchased": true }));

    app.delete(&item).acting_as(&user).await.assert_no_content();

    app.get(format!("/api/lists/{list_id}/items"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json(json!([]));

    Ok(())
}

#[laravel::test]
async fn adding_a_known_name_reuses_the_item_instead_of_duplicating_it(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let dairy = laravel::model::create!(Group { name: "Dairy" }).await?;
    let bakery = laravel::model::create!(Group { name: "Bakery" }).await?;
    let weekly = shared_list(&app, &user).await;
    let costco = new_list(&app, &user, json!({ "name": "Costco" })).await;

    let milk = add(&app, &user, weekly, json!({ "name": "Milk", "groups": [dairy.id] })).await;
    milk.assert_created();
    let milk_id = milk.json()["id"].as_i64().expect("item id");

    // Another list, any case and spacing: the same item, with its own tags kept.
    add(&app, &user, costco, json!({ "name": "  milk ", "groups": [bakery.id] }))
        .await
        .assert_created()
        .assert_json(json!({
            "id": milk_id,
            "list_id": costco,
            "name": "Milk",
            "quantity": "1",
            "purchased": false,
            "groups": [{ "id": dairy.id, "name": "Dairy" }],
        }));

    // Already on the list: it's marked to buy again, with any quantity sent.
    app.patch(format!("/api/lists/{weekly}/items/{milk_id}"))
        .acting_as(&user)
        .json(json!({ "purchased": true }))
        .await
        .assert_ok();

    add(&app, &user, weekly, json!({ "name": "MILK", "quantity": "3" }))
        .await
        .assert_ok()
        .assert_json(json!({ "id": milk_id, "purchased": false, "quantity": "3" }));

    // Still to buy and no quantity: nothing changes, and still no duplicate.
    add(&app, &user, weekly, json!({ "name": "Milk" }))
        .await
        .assert_ok()
        .assert_json(json!({ "quantity": "3", "purchased": false }));

    let weekly_items = app.get(format!("/api/lists/{weekly}/items")).acting_as(&user).await;
    assert_eq!(names_of(&weekly_items), ["Milk"]);

    let catalogue = app.get("/api/items").acting_as(&user).await;
    assert_eq!(names_of(&catalogue), ["Milk"]);

    Ok(())
}

#[laravel::test]
async fn everything_about_an_item_is_shared_across_its_lists(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let corner = laravel::model::create!(Store { name: "Corner Shop" }).await?;
    let weekly = shared_list(&app, &user).await;
    let costco = new_list(&app, &user, json!({ "name": "Costco" })).await;

    let milk = add(&app, &user, weekly, json!({ "name": "Milk" })).await;
    let milk_id = milk.json()["id"].as_i64().expect("item id");
    add(&app, &user, costco, json!({ "name": "Milk" }))
        .await
        .assert_created();

    app.patch(format!("/api/lists/{weekly}/items/{milk_id}"))
        .acting_as(&user)
        .json(json!({
            "purchased": true,
            "quantity": "2",
            "notes": "  The blue one  ",
            "name": "Whole milk",
            "stores": [corner.id],
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "name": "Whole milk", "quantity": "2", "purchased": true, "notes": "The blue one" }));

    app.get(format!("/api/lists/{costco}/items"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json(json!([{
            "id": milk_id,
            "list_id": costco,
            "name": "Whole milk",
            "quantity": "2",
            "purchased": true,
            "notes": "The blue one",
            "stores": [{ "id": corner.id, "name": "Corner Shop" }],
        }]));

    // Re-adding marks it to buy everywhere and keeps the notes; blank notes clear them.
    add(&app, &user, weekly, json!({ "name": "Whole milk" }))
        .await
        .assert_ok()
        .assert_json(json!({ "quantity": "2", "purchased": false, "notes": "The blue one" }));
    app.get(format!("/api/lists/{costco}/items?purchased=false"))
        .acting_as(&user)
        .await
        .assert_json(json!([{ "id": milk_id }]));

    // Taken off one list and put on another, it keeps its quantity and notes.
    app.delete(format!("/api/lists/{costco}/items/{milk_id}"))
        .acting_as(&user)
        .await
        .assert_no_content();
    add(&app, &user, costco, json!({ "name": "Whole milk" }))
        .await
        .assert_created()
        .assert_json(json!({ "quantity": "2", "notes": "The blue one" }));

    let cleared = app
        .patch(format!("/api/lists/{weekly}/items/{milk_id}"))
        .acting_as(&user)
        .json(json!({ "notes": "   " }))
        .await;
    cleared.assert_ok();
    assert_eq!(cleared.json()["notes"], serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn renaming_to_another_items_name_is_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let list_id = shared_list(&app, &user).await;

    let milk = add(&app, &user, list_id, json!({ "name": "Milk" })).await;
    let milk_id = milk.json()["id"].as_i64().expect("item id");
    let eggs = add(&app, &user, list_id, json!({ "name": "Eggs" })).await;
    let eggs_id = eggs.json()["id"].as_i64().expect("item id");

    app.patch(format!("/api/lists/{list_id}/items/{eggs_id}"))
        .acting_as(&user)
        .json(json!({ "name": "MILK" }))
        .await
        .assert_invalid(&["name"]);

    // Changing the case of its own name is fine.
    app.patch(format!("/api/lists/{list_id}/items/{milk_id}"))
        .acting_as(&user)
        .json(json!({ "name": "milk" }))
        .await
        .assert_ok()
        .assert_json(json!({ "name": "milk" }));

    Ok(())
}

#[laravel::test]
async fn removing_takes_an_item_off_one_list_only(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let weekly = shared_list(&app, &user).await;
    let costco = new_list(&app, &user, json!({ "name": "Costco" })).await;
    let other = new_list(&app, &user, json!({ "name": "Party" })).await;

    let milk = add(&app, &user, weekly, json!({ "name": "Milk" })).await;
    let milk_id = milk.json()["id"].as_i64().expect("item id");
    add(&app, &user, costco, json!({ "name": "Milk" }))
        .await
        .assert_created();

    app.delete(format!("/api/lists/{weekly}/items/{milk_id}"))
        .acting_as(&user)
        .await
        .assert_no_content();

    let weekly_items = app.get(format!("/api/lists/{weekly}/items")).acting_as(&user).await;
    assert!(names_of(&weekly_items).is_empty());

    let costco_items = app.get(format!("/api/lists/{costco}/items")).acting_as(&user).await;
    assert_eq!(names_of(&costco_items), ["Milk"]);

    // An item that isn't on a list can't be changed through it.
    for list in [weekly, other] {
        app.patch(format!("/api/lists/{list}/items/{milk_id}"))
            .acting_as(&user)
            .json(json!({ "purchased": true }))
            .await
            .assert_not_found();

        app.delete(format!("/api/lists/{list}/items/{milk_id}"))
            .acting_as(&user)
            .await
            .assert_not_found();
    }

    Ok(())
}

#[laravel::test]
async fn items_are_listed_alphabetically_ignoring_case(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let list_id = shared_list(&app, &user).await;

    for name in ["Milk", "bread", "Apples", "cheese"] {
        add(&app, &user, list_id, json!({ "name": name }))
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
    add(&app, &user, list_id, json!({ "name": "Bread" }))
        .await
        .assert_created()
        .assert_json(json!({ "quantity": "1" }));

    add(&app, &user, list_id, json!({ "name": "Nothing", "quantity": 0 }))
        .await
        .assert_invalid(&["quantity"]);

    add(&app, &user, list_id, json!({ "name": "Ghost", "groups": [999_999] }))
        .await
        .assert_invalid(&["groups.0"]);

    add(&app, &user, list_id, json!({ "name": "   " }))
        .await
        .assert_invalid(&["name"]);

    let bread = add(&app, &user, list_id, json!({ "name": "Bread" })).await.json()["id"].clone();
    app.patch(format!("/api/lists/{list_id}/items/{bread}"))
        .acting_as(&user)
        .json(json!({ "notes": "x".repeat(1001) }))
        .await
        .assert_invalid(&["notes"]);

    Ok(())
}

#[laravel::test]
async fn item_filters_pass_through_items_untagged_as_far_as_the_list_is_concerned(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let corner = laravel::model::create!(Store { name: "Corner store" }).await?;
    let mega = laravel::model::create!(Store { name: "Mega store" }).await?;
    let elsewhere = laravel::model::create!(Store { name: "Elsewhere" }).await?;
    let list_id = new_list(
        &app,
        &user,
        json!({ "name": "Weekly groceries", "stores": [corner.id, mega.id] }),
    )
    .await;

    for (name, stores) in [
        ("Milk", vec![corner.id]),
        ("Eggs", vec![]),
        ("Soda", vec![mega.id]),
        ("Gum", vec![elsewhere.id]),
    ] {
        add(&app, &user, list_id, json!({ "name": name, "stores": stores }))
            .await
            .assert_created();
    }

    // Gum's only store isn't one this list offers, so here it counts as untagged.
    let corner_items = app
        .get(format!("/api/lists/{list_id}/items?store={}", corner.id))
        .acting_as(&user)
        .await;
    corner_items.assert_ok();
    assert_eq!(names_of(&corner_items), ["Eggs", "Gum", "Milk"]);

    app.get(format!("/api/lists/{list_id}/items?purchased=true"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json(json!([]));

    Ok(())
}

#[laravel::test]
async fn items_of_restricted_lists_are_invisible(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let outsider = User::factory().create().await?;
    let list_id = new_list(&app, &owner, json!({ "name": "Secret snacks", "shared": false })).await;

    let item = add(&app, &owner, list_id, json!({ "name": "Chocolate" })).await;
    item.assert_created();
    let item_id = item.json()["id"].as_i64().expect("item id");

    app.get(format!("/api/lists/{list_id}/items"))
        .acting_as(&outsider)
        .await
        .assert_not_found();

    add(&app, &outsider, list_id, json!({ "name": "Crisps" }))
        .await
        .assert_not_found();

    app.patch(format!("/api/lists/{list_id}/items/{item_id}"))
        .acting_as(&outsider)
        .json(json!({ "purchased": true }))
        .await
        .assert_not_found();

    app.delete(format!("/api/lists/{list_id}/items/{item_id}"))
        .acting_as(&outsider)
        .await
        .assert_not_found();

    Ok(())
}
