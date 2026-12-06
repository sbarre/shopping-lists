use app::models::User;
use laravel::testing::prelude::*;

async fn new_list(app: &Application, user: &User, body: serde_json::Value) -> i64 {
    let list = app.post("/api/lists").acting_as(user).json(body).await;
    list.assert_created();

    list.json()["id"].as_i64().expect("list id")
}

async fn new_item(app: &Application, user: &User, list_id: i64, name: &str) -> i64 {
    let item = app
        .post(format!("/api/lists/{list_id}/items"))
        .acting_as(user)
        .json(json!({ "name": name }))
        .await;
    item.assert_created();

    item.json()["id"].as_i64().expect("item id")
}

fn summaries(response: &laravel::testing::TestResponse) -> Vec<String> {
    response
        .json()
        .as_array()
        .expect("events")
        .iter()
        .map(|event| {
            format!(
                "{} {} {} on {}",
                event["actor"]["name"].as_str().unwrap_or("?"),
                event["action"].as_str().expect("action"),
                event["item"]["name"].as_str().expect("item name"),
                event["list"]["name"].as_str().expect("list name"),
            )
        })
        .collect()
}

#[laravel::test]
async fn activity_spans_every_visible_list_newest_first(app: Application) -> laravel::Result<()> {
    let sam = laravel::model::create!(User {
        name: "Sam",
        email: "sam@example.com",
        password: "password"
    })
    .await?;
    let alex = laravel::model::create!(User {
        name: "Alex",
        email: "alex@example.com",
        password: "password"
    })
    .await?;

    let weekly = new_list(&app, &sam, json!({ "name": "Weekly" })).await;
    let party = new_list(&app, &alex, json!({ "name": "Party" })).await;

    let milk = new_item(&app, &sam, weekly, "Milk").await;
    new_item(&app, &alex, party, "Crisps").await;

    app.patch(format!("/api/lists/{weekly}/items/{milk}"))
        .acting_as(&alex)
        .json(json!({ "purchased": true }))
        .await
        .assert_ok();

    // Taking an item off its list keeps its activity.
    app.delete(format!("/api/lists/{weekly}/items/{milk}"))
        .acting_as(&sam)
        .await
        .assert_no_content();

    app.get("/api/events").await.assert_unauthorized();

    let activity = app.get("/api/events").acting_as(&sam).await;
    activity.assert_ok();
    assert_eq!(
        summaries(&activity),
        [
            "Sam deleted Milk on Weekly",
            "Alex updated Milk on Weekly",
            "Alex created Crisps on Party",
            "Sam created Milk on Weekly",
        ]
    );
    assert_eq!(activity.json()[0]["item"]["id"].as_i64(), Some(milk));
    assert_eq!(activity.json()[0]["list"]["id"].as_i64(), Some(weekly));

    app.get("/activity").await.assert_redirect_to("/login");
    app.get("/activity")
        .acting_as(&sam)
        .await
        .assert_inertia()
        .component("Activity")
        .equals("events.0.action", "deleted")
        .equals("events.0.item.name", "Milk")
        .equals("events.3.actor.name", "Sam");

    Ok(())
}

#[laravel::test]
async fn activity_respects_list_visibility(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let outsider = User::factory().create().await?;

    let secret = new_list(&app, &owner, json!({ "name": "Secret", "shared": false })).await;
    let shared = new_list(&app, &owner, json!({ "name": "Shared" })).await;
    let gift = new_item(&app, &owner, secret, "Gift").await;
    new_item(&app, &owner, shared, "Bread").await;

    // Even after the item is off the list, a restricted list's activity stays private.
    app.delete(format!("/api/lists/{secret}/items/{gift}"))
        .acting_as(&owner)
        .await
        .assert_no_content();

    let seen = app.get("/api/events").acting_as(&outsider).await;
    seen.assert_ok();
    assert_eq!(summaries(&seen), [format!("{} created Bread on Shared", owner.name)]);

    // Deleting a list makes its activity unreachable for everyone.
    app.delete(format!("/api/lists/{shared}"))
        .acting_as(&owner)
        .await
        .assert_no_content();

    let remaining = app.get("/api/events").acting_as(&owner).await;
    assert_eq!(
        remaining.json().as_array().expect("events").len(),
        2,
        "only the secret list's two events"
    );

    Ok(())
}

#[laravel::test]
async fn activity_pages_back_in_hundreds(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let list = new_list(&app, &user, json!({ "name": "Weekly" })).await;
    let item = new_item(&app, &user, list, "Milk").await;

    // One creation plus 104 toggles: 105 events.
    for purchased in (0..104).map(|n| n % 2 == 0) {
        app.patch(format!("/api/lists/{list}/items/{item}"))
            .acting_as(&user)
            .json(json!({ "purchased": purchased }))
            .await
            .assert_ok();
    }

    let first = app.get("/api/events").acting_as(&user).await;
    first.assert_ok();
    let first_page = first.json();
    let first_page = first_page.as_array().expect("events");
    assert_eq!(first_page.len(), 100);

    let oldest_shown = first_page[99]["id"].as_i64().expect("event id");
    let older = app
        .get(format!("/api/events?before={oldest_shown}"))
        .acting_as(&user)
        .await;
    older.assert_ok();
    let older_page = older.json();
    let older_page = older_page.as_array().expect("events");
    assert_eq!(older_page.len(), 5);
    assert!(older_page.iter().all(|event| event["id"].as_i64() < Some(oldest_shown)));
    assert_eq!(older_page[4]["action"], "created");

    Ok(())
}
