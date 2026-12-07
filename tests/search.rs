use app::models::{Group, Store, User};
use laravel::testing::prelude::*;

async fn create_list(app: &Application, user: &User, body: serde_json::Value) -> i64 {
    let list = app.post("/api/lists").acting_as(user).json(body).await;
    list.assert_created();

    list.json()["id"].as_i64().expect("list id")
}

async fn create_item(app: &Application, user: &User, list_id: i64, body: serde_json::Value) -> i64 {
    let item = app
        .post(format!("/api/lists/{list_id}/items"))
        .acting_as(user)
        .json(body)
        .await;
    item.assert_created();

    item.json()["id"].as_i64().expect("item id")
}

fn names_of(response: &laravel::testing::TestResponse) -> Vec<String> {
    let body = response.json();

    body.as_array()
        .expect("array of items")
        .iter()
        .map(|item| item["name"].as_str().expect("name").to_string())
        .collect()
}

#[laravel::test]
async fn search_matches_names_as_a_case_insensitive_substring(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let bakery = laravel::model::create!(Group { name: "Bakery" }).await?;

    let list_id = create_list(&app, &user, json!({ "name": "Weekly groceries" })).await;

    for name in ["Oat milk", "Semi-skimmed milk", "Sourdough bread", "lemons"] {
        create_item(&app, &user, list_id, json!({ "name": name })).await;
    }
    create_item(&app, &user, list_id, json!({ "name": "Rye", "groups": [bakery.id] })).await;

    let milk = app.get("/api/items?q=milk").acting_as(&user).await;
    milk.assert_ok();
    assert_eq!(names_of(&milk), ["Oat milk", "Semi-skimmed milk"]);

    // Case-insensitive and trimmed.
    let upper = app.get("/api/items?q=MILK").acting_as(&user).await;
    upper.assert_ok();
    assert_eq!(names_of(&upper), ["Oat milk", "Semi-skimmed milk"]);

    let padded = app.get("/api/items?q=%20%20milk%20%20").acting_as(&user).await;
    padded.assert_ok();
    assert_eq!(names_of(&padded), ["Oat milk", "Semi-skimmed milk"]);

    // Names only: group names are not searched.
    let bakery_hits = app.get("/api/items?q=bakery").acting_as(&user).await;
    bakery_hits.assert_ok();
    assert_eq!(bakery_hits.json().as_array().expect("array").len(), 0);

    // Without a query everything visible comes back, alphabetical regardless of case.
    let everything = app.get("/api/items").acting_as(&user).await;
    everything.assert_ok();
    assert_eq!(
        names_of(&everything),
        ["lemons", "Oat milk", "Rye", "Semi-skimmed milk", "Sourdough bread"]
    );

    Ok(())
}

#[laravel::test]
async fn search_returns_catalogue_items_and_honors_store_filters(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let weekly = create_list(&app, &owner, json!({ "name": "Weekly groceries" })).await;
    let corner = laravel::model::create!(Store { name: "Corner Shop" }).await?;
    let mega = laravel::model::create!(Store { name: "MegaMart" }).await?;

    let milk = create_item(&app, &owner, weekly, json!({ "name": "Milk", "stores": [corner.id] })).await;
    create_item(&app, &owner, weekly, json!({ "name": "Oat milk" })).await;
    create_item(&app, &owner, weekly, json!({ "name": "Soy milk", "stores": [mega.id] })).await;

    // The Corner Shop filter passes the store-less item through, per search.md.
    let corner_only = app
        .get(format!("/api/items?q=milk&store={}", corner.id))
        .acting_as(&owner)
        .await;
    corner_only.assert_ok();
    assert_eq!(names_of(&corner_only), ["Milk", "Oat milk"]);

    // Catalogue items carry no list or purchase state.
    corner_only.assert_json(json!([{
        "id": milk,
        "name": "Milk",
        "groups": [],
        "stores": [{ "id": corner.id, "name": "Corner Shop" }],
    }]));
    corner_only.assert_json_missing_path("0.list_id");
    corner_only.assert_json_missing_path("0.purchased");

    Ok(())
}

#[laravel::test]
async fn search_only_sees_items_on_visible_lists_or_on_none(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let member = User::factory().create().await?;
    let outsider = User::factory().create().await?;

    let shared = create_list(&app, &owner, json!({ "name": "Weekly groceries" })).await;
    let secret = create_list(
        &app,
        &owner,
        json!({ "name": "Secret snacks", "shared": false, "visible_to": [member.id] }),
    )
    .await;

    create_item(&app, &owner, shared, json!({ "name": "Milk" })).await;
    let chocolate = create_item(&app, &owner, secret, json!({ "name": "Chocolate" })).await;

    let members = app.get("/api/items?q=choc").acting_as(&member).await;
    members.assert_ok();
    assert_eq!(names_of(&members), ["Chocolate"]);

    // Searching is always 200; invisible items simply never appear.
    let outsiders = app.get("/api/items?q=choc").acting_as(&outsider).await;
    outsiders.assert_ok();
    assert!(names_of(&outsiders).is_empty());

    // Once it's on no list at all, the item is the whole household's again.
    app.delete(format!("/api/lists/{secret}/items/{chocolate}"))
        .acting_as(&owner)
        .await
        .assert_no_content();

    let orphaned = app.get("/api/items?q=choc").acting_as(&outsider).await;
    assert_eq!(names_of(&orphaned), ["Chocolate"]);

    Ok(())
}

#[laravel::test]
async fn an_item_only_on_a_deleted_restricted_list_is_visible_to_everyone(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let outsider = User::factory().create().await?;
    let secret = create_list(&app, &owner, json!({ "name": "Secret", "shared": false })).await;
    create_item(&app, &owner, secret, json!({ "name": "Truffles" })).await;

    app.delete(format!("/api/lists/{secret}"))
        .acting_as(&owner)
        .await
        .assert_no_content();

    // On no list anymore, so in the catalogue for everyone, as before deletion kept entries.
    let found = app.get("/api/items?q=Truff").acting_as(&outsider).await;
    found.assert_ok();
    assert_eq!(names_of(&found), ["Truffles"]);

    Ok(())
}
