use app::models::User;
use laravel::prelude::*;
use laravel::testing::prelude::*;

async fn item_on_new_list(app: &Application, user: &User, shared: bool) -> i64 {
    let mut body = json!({ "name": "Weekly groceries" });

    if !shared {
        body["shared"] = json!(false);
        body["visible_to"] = json!([user.id]);
    }

    let list = app.post("/api/lists").acting_as(user).json(body).await;
    list.assert_created();

    let item = app
        .post(format!(
            "/api/lists/{}/items",
            list.json()["id"].as_i64().expect("list id")
        ))
        .acting_as(user)
        .json(json!({ "name": "Milk" }))
        .await;
    item.assert_created();

    item.json()["id"].as_i64().expect("item id")
}

fn actions_of(response: &laravel::testing::TestResponse) -> Vec<String> {
    let body = response.json();

    body.as_array()
        .expect("array of events")
        .iter()
        .map(|event| event["action"].as_str().expect("action").to_string())
        .collect()
}

#[laravel::test]
async fn item_mutations_are_audited_newest_first(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let member = User::factory().create().await?;

    let item_id = item_on_new_list(&app, &owner, true).await;

    // A purchase toggle by a different user, then a rename + quantity change.
    app.patch(format!("/api/items/{item_id}"))
        .acting_as(&member)
        .json(json!({ "purchased": true }))
        .await
        .assert_ok();

    app.patch(format!("/api/items/{item_id}"))
        .acting_as(&owner)
        .json(json!({ "name": "Oat milk", "quantity": "1.5" }))
        .await
        .assert_ok();

    // A no-op patch records nothing.
    app.patch(format!("/api/items/{item_id}"))
        .acting_as(&owner)
        .json(json!({ "name": "Oat milk" }))
        .await
        .assert_ok();

    let events = app.get(format!("/api/items/{item_id}/events")).acting_as(&owner).await;
    events.assert_ok();
    assert_eq!(actions_of(&events), ["updated", "updated", "created"]);

    let body = events.json();
    let newest = &body[0];

    // The purchase toggle is visible with its actor and before → after state.
    let toggle = &body[1];
    assert_eq!(toggle["actor_id"].as_i64(), Some(member.id));
    assert_eq!(toggle["actor"], json!({ "id": member.id, "name": member.name }));
    assert_eq!(toggle["changes"]["purchased"], json!({ "from": false, "to": true }));

    // The creation event carries the item's initial values.
    let creation = &body[2];
    assert_eq!(creation["actor_id"].as_i64(), Some(owner.id));
    assert_eq!(creation["changes"]["name"], json!("Milk"));
    assert_eq!(creation["changes"]["quantity"], json!("1"));
    assert_eq!(creation["changes"]["purchased"], json!(false));
    assert!(newest["at"].as_str().is_some(), "events carry a timestamp");

    Ok(())
}

#[laravel::test]
async fn the_audit_log_respects_list_visibility(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let member = User::factory().create().await?;
    let outsider = User::factory().create().await?;

    let list = app
        .post("/api/lists")
        .acting_as(&owner)
        .json(json!({ "name": "Secret snacks", "shared": false, "visible_to": [member.id] }))
        .await;
    list.assert_created();
    let list_id = list.json()["id"].as_i64().expect("list id");

    let item = app
        .post(format!("/api/lists/{list_id}/items"))
        .acting_as(&owner)
        .json(json!({ "name": "Chocolate" }))
        .await;
    item.assert_created();
    let item_id = item.json()["id"].as_i64().expect("item id");

    app.get(format!("/api/items/{item_id}/events"))
        .acting_as(&member)
        .await
        .assert_ok();

    // An outsider can't tell the item — or its history — exists.
    app.get(format!("/api/items/{item_id}/events"))
        .acting_as(&outsider)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn deleting_an_item_records_its_final_state(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let item_id = item_on_new_list(&app, &user, true).await;

    app.patch(format!("/api/items/{item_id}"))
        .acting_as(&user)
        .json(json!({ "purchased": true }))
        .await
        .assert_ok();

    app.delete(format!("/api/items/{item_id}"))
        .acting_as(&user)
        .await
        .assert_no_content();

    // The audit log outlives the item: the deletion is still recorded.
    app.assert_database_has(
        "item_events",
        json!({
            "item_id": item_id,
            "action": "deleted",
            "actor_id": user.id,
        }),
    )
    .await;

    app.assert_database_has("item_events", json!({ "item_id": item_id, "action": "updated" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn events_outlive_their_actor(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let helper = User::factory().create().await?;
    let item_id = item_on_new_list(&app, &owner, true).await;

    app.patch(format!("/api/items/{item_id}"))
        .acting_as(&helper)
        .json(json!({ "purchased": true }))
        .await
        .assert_ok();

    helper.delete().await?;

    let events = app.get(format!("/api/items/{item_id}/events")).acting_as(&owner).await;
    events.assert_ok();

    let toggle = &events.json()[0];
    assert_eq!(
        toggle.get("actor"),
        Some(&serde_json::Value::Null),
        "actor is present, and null"
    );
    assert_eq!(toggle["changes"]["purchased"], json!({ "from": false, "to": true }));

    Ok(())
}
