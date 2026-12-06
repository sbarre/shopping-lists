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
        .assert_json(json!({ "name": user.name, "email": user.email }));

    let logout = app.post("/api/logout").with_cookies_from(&login).await;
    logout.assert_no_content();

    app.get("/api/me")
        .with_cookies_from(&logout)
        .await
        .assert_unauthorized();

    Ok(())
}
