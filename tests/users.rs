use app::models::User;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_operator_can_create_a_user_once_per_email(app: Application) -> laravel::Result<()> {
    app.command("user:create")
        .expects_question("What is the user's name?", "Sam")
        .expects_question("What is their email address?", "sam@example.com")
        .expects_password("Choose a password", "secret-password")
        .await
        .assert_successful();

    app.post("/api/login")
        .json(json!({ "email": "sam@example.com", "password": "secret-password" }))
        .await
        .assert_no_content();

    app.command("user:create")
        .expects_question("What is the user's name?", "Another Sam")
        .expects_question("What is their email address?", "sam@example.com")
        .await
        .assert_failed();

    app.assert_database_count("users", 1).await;

    Ok(())
}

#[laravel::test]
async fn the_operator_can_set_a_users_password(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.command_args(["user:password", user.email.as_str()])
        .expects_password("Choose a new password", "new-password")
        .await
        .assert_successful();

    app.post("/api/login")
        .json(json!({ "email": user.email, "password": "new-password" }))
        .await
        .assert_no_content();

    app.command("user:password nobody@example.com").await.assert_failed();

    Ok(())
}

async fn new_list(app: &Application, user: &User, body: serde_json::Value) -> i64 {
    let response = app.post("/api/lists").acting_as(user).json(body).await;
    response.assert_created();

    response.json()["id"].as_i64().expect("list id")
}

async fn delete_user(app: &Application, user: &User) {
    app.command_args(["user:delete", user.email.as_str()])
        .expects_confirmation("Delete this user?", true)
        .await
        .assert_successful();
}

#[laravel::test]
async fn deleting_a_user_keeps_their_lists(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let member = User::factory().create().await?;
    let shared = new_list(&app, &owner, json!({ "name": "Household" })).await;
    let with_member = new_list(
        &app,
        &owner,
        json!({ "name": "Secret snacks", "shared": false, "visible_to": [member.id] }),
    )
    .await;
    let alone = new_list(&app, &owner, json!({ "name": "Diary", "shared": false })).await;
    app.post(format!("/api/lists/{alone}/items"))
        .acting_as(&owner)
        .json(json!({ "name": "Birthday present" }))
        .await
        .assert_created();

    delete_user(&app, &owner).await;

    app.assert_database_has("users", json!({ "id": owner.id, "status": -1 }))
        .await;
    // Lists stay, so a list nobody else could see keeps its items private.
    app.assert_database_has("lists", json!({ "id": alone, "status": 10 }))
        .await;
    app.assert_database_has("lists", json!({ "id": shared, "status": 10 }))
        .await;
    app.assert_database_has("lists", json!({ "id": with_member, "status": 10 }))
        .await;
    app.get(format!("/api/lists/{with_member}"))
        .acting_as(&member)
        .await
        .assert_ok();
    let found = app.get("/api/items?q=Birthday").acting_as(&member).await;
    assert_eq!(found.json(), json!([]));

    Ok(())
}

#[laravel::test]
async fn a_deleted_user_cannot_sign_in_or_use_their_key(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let login = app
        .post("/api/login")
        .json(json!({ "email": user.email, "password": "password" }))
        .await;
    login.assert_no_content();

    delete_user(&app, &user).await;

    app.get("/api/me").with_cookies_from(&login).await.assert_unauthorized();
    app.get("/api/me").token(&user.api_key).await.assert_unauthorized();
    app.post("/api/login")
        .json(json!({ "email": user.email, "password": "password" }))
        .await
        .assert_invalid(&["email"]);
    app.command_args(["user:password", user.email.as_str()])
        .await
        .assert_failed();

    Ok(())
}

#[laravel::test]
async fn deleted_users_leave_the_directory_and_list_members(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let member = User::factory().create().await?;
    let list = new_list(
        &app,
        &owner,
        json!({ "name": "Secret snacks", "shared": false, "visible_to": [member.id] }),
    )
    .await;
    let item = app
        .post(format!("/api/lists/{list}/items"))
        .acting_as(&member)
        .json(json!({ "name": "Crisps" }))
        .await;
    item.assert_created();
    let item = item.json()["id"].as_i64().expect("item id");

    delete_user(&app, &member).await;

    app.get("/api/users")
        .acting_as(&owner)
        .await
        .assert_exact_json(json!([{ "id": owner.id, "name": owner.name }]));
    let shown = app.get(format!("/api/lists/{list}")).acting_as(&owner).await;
    assert_eq!(shown.json()["visible_to"], json!([]));
    app.assert_database_has("list_user", json!({ "list_id": list, "user_id": member.id }))
        .await;
    let events = app.get(format!("/api/items/{item}/events")).acting_as(&owner).await;
    assert_eq!(events.json()[0]["actor"], serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn a_deleted_users_email_can_be_used_again(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    delete_user(&app, &user).await;

    app.command("user:create")
        .expects_question("What is the user's name?", "Sam")
        .expects_question("What is their email address?", user.email.as_str())
        .expects_password("Choose a password", "secret-password")
        .await
        .assert_successful();

    Ok(())
}

#[laravel::test]
async fn the_user_directory_lists_everyone_by_name_without_emails(app: Application) -> laravel::Result<()> {
    app.get("/api/users").await.assert_unauthorized();

    let sam = laravel::model::create!(User {
        name: "Sam",
        email: "sam@example.com",
        password: "password",
    })
    .await?;
    let alex = laravel::model::create!(User {
        name: "Alex",
        email: "alex@example.com",
        password: "password",
    })
    .await?;

    app.get("/api/users")
        .acting_as(&sam)
        .await
        .assert_ok()
        .assert_exact_json(json!([
            { "id": alex.id, "name": "Alex" },
            { "id": sam.id, "name": "Sam" },
        ]));

    Ok(())
}

#[laravel::test]
async fn saving_a_list_keeps_its_deleted_members(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let member = User::factory().create().await?;
    let list = new_list(
        &app,
        &owner,
        json!({ "name": "Secret snacks", "shared": false, "visible_to": [member.id] }),
    )
    .await;

    delete_user(&app, &member).await;

    // The edit form only knows active members, so it sends none.
    app.patch(format!("/api/lists/{list}"))
        .acting_as(&owner)
        .json(json!({ "name": "Snacks", "shared": false, "visible_to": [] }))
        .await
        .assert_ok();

    app.assert_database_has("list_user", json!({ "list_id": list, "user_id": member.id }))
        .await;

    Ok(())
}
