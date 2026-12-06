use app::models::User;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_user_can_log_in_and_back_out(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/api/me").await.assert_unauthorized();

    app.post("/api/login")
        .json(json!({ "email": user.email, "password": "wrong-password" }))
        .await
        .assert_status(422);

    let login = app
        .post("/api/login")
        .json(json!({ "email": user.email, "password": "password" }))
        .await;
    login.assert_no_content();

    app.get("/api/me")
        .with_cookies_from(&login)
        .await
        .assert_ok()
        .assert_json(json!({ "name": user.name, "email": user.email, "api_key": user.api_key }));

    let logout = app.post("/api/logout").with_cookies_from(&login).await;
    logout.assert_no_content();

    app.get("/api/me")
        .with_cookies_from(&logout)
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn every_user_gets_their_own_api_key(_app: Application) -> laravel::Result<()> {
    let (alice, bob) = (User::factory().create().await?, User::factory().create().await?);

    assert_eq!(alice.api_key.len(), 40);
    assert_ne!(alice.api_key, bob.api_key);

    Ok(())
}

#[laravel::test]
async fn an_api_key_authenticates_as_its_user(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/api/me")
        .token(&user.api_key)
        .await
        .assert_ok()
        .assert_json(json!({ "id": user.id, "email": user.email }));

    app.post("/api/lists")
        .token(&user.api_key)
        .json(json!({ "name": "Weekly" }))
        .await
        .assert_created()
        .assert_json(json!({ "created_by": user.id }));

    app.get("/api/me").token("not-a-real-key").await.assert_unauthorized();

    Ok(())
}
