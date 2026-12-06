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

#[laravel::test]
async fn deleting_a_user_is_refused_while_they_own_lists(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let member = User::factory().create().await?;

    app.post("/api/lists")
        .acting_as(&owner)
        .json(json!({ "name": "Secret snacks", "shared": false, "visible_to": [member.id] }))
        .await
        .assert_created();

    app.command_args(["user:delete", owner.email.as_str()])
        .await
        .assert_failed();
    app.assert_model_exists(&owner).await;

    // Members can go: their restrictions disappear with the account.
    app.command_args(["user:delete", member.email.as_str()])
        .expects_confirmation("Delete this user?", true)
        .await
        .assert_successful();
    app.assert_model_missing(&member).await;
    app.assert_database_missing("list_user", json!({ "user_id": member.id }))
        .await;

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
