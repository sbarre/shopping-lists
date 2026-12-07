use app::models::User;
use laravel::testing::prelude::*;

async fn created_id(app: &Application, user: &User, uri: &str, body: serde_json::Value) -> i64 {
    let response = app.post(uri).acting_as(user).json(body).await;
    response.assert_created();

    response.json()["id"].as_i64().expect("id")
}

#[laravel::test]
async fn new_users_lists_and_recipes_are_active(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let list = created_id(&app, &user, "/api/lists", json!({ "name": "Weekly" })).await;
    let recipe = created_id(&app, &user, "/api/recipes", json!({ "name": "Cake", "list": list })).await;

    app.assert_database_has("users", json!({ "id": user.id, "status": 10 }))
        .await;
    app.assert_database_has("lists", json!({ "id": list, "status": 10 }))
        .await;
    app.assert_database_has("recipes", json!({ "id": recipe, "status": 10 }))
        .await;

    Ok(())
}
