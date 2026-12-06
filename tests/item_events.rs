use app::models::User;
use laravel::prelude::*;
use laravel::testing::prelude::*;

async fn new_list(app: &Application, user: &User, body: serde_json::Value) -> i64 {
    let list = app.post("/api/lists").acting_as(user).json(body).await;
    list.assert_created();

    list.json()["id"].as_i64().expect("list id")
}

async fn add(app: &Application, user: &User, list_id: i64, name: &str) -> i64 {
    let item = app
        .post(format!("/api/lists/{list_id}/items"))
        .acting_as(user)
        .json(json!({ "name": name }))
        .await;
    item.assert_successful();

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
async fn item_changes_are_audited_newest_first(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let member = User::factory().create().await?;
    let list_id = new_list(&app, &owner, json!({ "name": "Weekly groceries" })).await;
    let item_id = add(&app, &owner, list_id, "Milk").await;
    let item = format!("/api/lists/{list_id}/items/{item_id}");

    // A purchase toggle by a different user, then a rename + quantity change.
    app.patch(&item)
        .acting_as(&member)
        .json(json!({ "purchased": true }))
        .await
        .assert_ok();

    app.patch(&item)
        .acting_as(&owner)
        .json(json!({ "name": "Oat milk", "quantity": "1.5", "notes": "Unsweetened" }))
        .await
        .assert_ok();

    // A no-op patch records nothing.
    app.patch(&item)
        .acting_as(&owner)
        .json(json!({ "name": "Oat milk" }))
        .await
        .assert_ok();

    let events = app.get(format!("/api/items/{item_id}/events")).acting_as(&owner).await;
    events.assert_ok();
    assert_eq!(actions_of(&events), ["updated", "updated", "created"]);

    let body = events.json();

    let edit = &body[0];
    assert_eq!(edit["changes"]["name"], json!({ "from": "Milk", "to": "Oat milk" }));
    assert_eq!(edit["changes"]["quantity"], json!({ "from": "1", "to": "1.5" }));
    assert_eq!(edit["changes"]["notes"], json!({ "from": null, "to": "Unsweetened" }));
    assert_eq!(edit["list"], json!({ "id": list_id, "name": "Weekly groceries" }));

    // The purchase toggle is visible with its actor and before → after state.
    let toggle = &body[1];
    assert_eq!(toggle["actor"], json!({ "id": member.id, "name": member.name }));
    assert_eq!(toggle["changes"]["purchased"], json!({ "from": false, "to": true }));

    // Putting it on the list records the entry's initial values with the item's.
    let creation = &body[2];
    assert_eq!(creation["actor_id"].as_i64(), Some(owner.id));
    assert_eq!(
        creation["changes"],
        json!({ "name": "Milk", "quantity": "1", "purchased": false, "notes": null, "groups": [], "stores": [] })
    );
    assert!(creation["at"].as_str().is_some(), "events carry a timestamp");

    Ok(())
}

#[laravel::test]
async fn history_spans_the_lists_the_caller_can_see(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let outsider = User::factory().create().await?;
    let shared = new_list(&app, &owner, json!({ "name": "Weekly" })).await;
    let secret = new_list(&app, &owner, json!({ "name": "Secret", "shared": false })).await;

    let milk = add(&app, &owner, shared, "Milk").await;
    add(&app, &owner, secret, "Milk").await;

    app.patch(format!("/api/lists/{secret}/items/{milk}"))
        .acting_as(&owner)
        .json(json!({ "purchased": true }))
        .await
        .assert_ok();

    let owners = app.get(format!("/api/items/{milk}/events")).acting_as(&owner).await;
    let lists: Vec<_> = owners
        .json()
        .as_array()
        .expect("events")
        .iter()
        .map(|event| event["list"]["name"].as_str().expect("list name").to_string())
        .collect();
    assert_eq!(lists, ["Secret", "Secret", "Weekly"]);

    // The outsider sees Milk on Weekly, and none of what happened on Secret.
    let outsiders = app.get(format!("/api/items/{milk}/events")).acting_as(&outsider).await;
    outsiders.assert_ok();
    assert_eq!(actions_of(&outsiders), ["created"]);
    assert_eq!(outsiders.json()[0]["list"]["name"], "Weekly");

    // An item only on lists they can't see doesn't exist for them.
    let gift = add(&app, &owner, secret, "Gift").await;

    app.get(format!("/api/items/{gift}/events"))
        .acting_as(&outsider)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn removing_an_item_from_a_list_records_its_final_state(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let list_id = new_list(&app, &user, json!({ "name": "Weekly" })).await;
    let item_id = add(&app, &user, list_id, "Milk").await;

    app.patch(format!("/api/lists/{list_id}/items/{item_id}"))
        .acting_as(&user)
        .json(json!({ "purchased": true }))
        .await
        .assert_ok();

    app.delete(format!("/api/lists/{list_id}/items/{item_id}"))
        .acting_as(&user)
        .await
        .assert_no_content();

    let events = app.get(format!("/api/items/{item_id}/events")).acting_as(&user).await;
    events.assert_ok();
    assert_eq!(actions_of(&events), ["deleted", "updated", "created"]);
    assert_eq!(events.json()[0]["actor_id"].as_i64(), Some(user.id));
    assert_eq!(events.json()[0]["changes"]["name"], "Milk");
    assert_eq!(events.json()[0]["changes"]["purchased"], true);

    Ok(())
}

#[laravel::test]
async fn events_outlive_their_actor(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let helper = User::factory().create().await?;
    let list_id = new_list(&app, &owner, json!({ "name": "Weekly" })).await;
    let item_id = add(&app, &owner, list_id, "Milk").await;

    app.patch(format!("/api/lists/{list_id}/items/{item_id}"))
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
