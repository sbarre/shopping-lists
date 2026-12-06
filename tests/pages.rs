use app::models::{Group, Store, User};
use laravel::prelude::*;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_are_sent_to_the_login_page(app: Application) -> laravel::Result<()> {
    app.get("/").await.assert_redirect_to("/login");

    app.get("/login")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/Login")
        .equals("name", laravel::config().app.name.clone());

    Ok(())
}

#[laravel::test]
async fn a_logged_in_user_lands_on_home_and_can_sign_out(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/login").acting_as(&user).await.assert_redirect_to("/");

    app.get("/")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Home")
        .equals("name", laravel::config().app.name.clone());

    let signed_out = app.post("/logout").acting_as(&user).await;
    signed_out.assert_redirect_to("/login");

    app.get("/")
        .with_cookies_from(&signed_out)
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn wrong_credentials_bounce_off_the_login_form(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/login")
        .from("/login")
        .form([
            ("email", user.email.clone()),
            ("password", "wrong-password".to_string()),
        ])
        .await
        .assert_redirect_back_with_errors(&["email"]);

    Ok(())
}

#[laravel::test]
async fn home_lists_the_users_visible_lists(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let member = User::factory().create().await?;
    let outsider = User::factory().create().await?;

    let weekly = app
        .post("/api/lists")
        .acting_as(&owner)
        .json(json!({ "name": "Weekly groceries" }))
        .await;
    weekly.assert_created();
    let weekly_id = weekly.json()["id"].as_i64().expect("list id");

    app.post(format!("/api/lists/{weekly_id}/items"))
        .acting_as(&owner)
        .json(json!({ "name": "Milk" }))
        .await
        .assert_created();

    let secret = app
        .post("/api/lists")
        .acting_as(&owner)
        .json(json!({ "name": "Secret snacks", "shared": false, "visible_to": [member.id] }))
        .await;
    secret.assert_created();

    // Newest first, with each list's item count.
    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .component("Home")
        .has("lists")
        .equals("lists.0.name", "Secret snacks")
        .equals("lists.0.shared", false)
        .equals("lists.1.name", "Weekly groceries")
        .equals("lists.1.shared", true)
        .equals("lists.1.items_count", 1);

    // The outsider only sees the shared list.
    app.get("/")
        .acting_as(&outsider)
        .await
        .assert_inertia()
        .component("Home")
        .equals("lists.0.name", "Weekly groceries")
        .missing("lists.1");

    Ok(())
}

#[laravel::test]
async fn the_list_detail_page_shows_the_lists_items(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let member = User::factory().create().await?;
    let outsider = User::factory().create().await?;

    let list = app
        .post("/api/lists")
        .acting_as(&owner)
        .json(json!({ "name": "Weekly groceries" }))
        .await;
    list.assert_created();
    let list_id = list.json()["id"].as_i64().expect("list id");

    app.post(format!("/api/lists/{list_id}/items"))
        .acting_as(&owner)
        .json(json!({ "name": "Milk", "quantity": "2" }))
        .await
        .assert_created();
    let eggs = app
        .post(format!("/api/lists/{list_id}/items"))
        .acting_as(&owner)
        .json(json!({ "name": "Eggs" }))
        .await;
    eggs.assert_created();

    let group = app
        .post("/api/groups")
        .acting_as(&owner)
        .json(json!({ "name": "Produce" }))
        .await;
    group.assert_created();
    let store = app
        .post("/api/stores")
        .acting_as(&owner)
        .json(json!({ "name": "Co-op" }))
        .await;
    store.assert_created();

    let unoffered = app
        .post("/api/stores")
        .acting_as(&owner)
        .json(json!({ "name": "Elsewhere" }))
        .await;
    unoffered.assert_created();

    let group_id = group.json()["id"].as_i64().expect("group id");
    let store_id = store.json()["id"].as_i64().expect("store id");

    app.patch(format!("/api/lists/{list_id}"))
        .acting_as(&owner)
        .json(json!({ "groups": [group_id], "stores": [store_id] }))
        .await
        .assert_ok();

    app.patch(format!(
        "/api/lists/{list_id}/items/{}",
        eggs.json()["id"].as_i64().expect("item id")
    ))
    .acting_as(&owner)
    .json(json!({ "groups": [group_id], "stores": [store_id] }))
    .await
    .assert_ok();

    // The page carries the items' tags and only the groups and stores this list offers.
    app.get(format!("/lists/{list_id}"))
        .acting_as(&member)
        .await
        .assert_inertia()
        .component("Lists/Show")
        .equals("list.name", "Weekly groceries")
        .equals("items.0.name", "Eggs")
        .equals("items.0.groups.0.name", "Produce")
        .equals("items.0.stores.0.name", "Co-op")
        .equals("items.1.name", "Milk")
        .equals("items.1.quantity", "2")
        .equals("items.1.purchased", false)
        .equals("groups.0.name", "Produce")
        .equals("stores.0.name", "Co-op")
        .missing("stores.1");

    // Guests are sent to log in; restricted lists stay 404 for outsiders.
    app.get(format!("/lists/{list_id}")).await.assert_redirect_to("/login");

    let secret = app
        .post("/api/lists")
        .acting_as(&owner)
        .json(json!({ "name": "Secret snacks", "shared": false, "visible_to": [member.id] }))
        .await;
    secret.assert_created();

    app.get(format!("/lists/{}", secret.json()["id"].as_i64().expect("list id")))
        .acting_as(&outsider)
        .await
        .assert_not_found();

    app.get(format!("/lists/{}", secret.json()["id"].as_i64().expect("list id")))
        .acting_as(&member)
        .await
        .assert_inertia()
        .component("Lists/Show")
        .equals("list.name", "Secret snacks");

    Ok(())
}

#[laravel::test]
async fn the_new_list_page_lists_the_rest_of_the_household(app: Application) -> laravel::Result<()> {
    let owner = laravel::model::create!(User {
        name: "Ada",
        email: "ada@example.com",
        email_verified_at: laravel::now(),
        password: "password",
    })
    .await?;
    laravel::model::create!(User {
        name: "Bo",
        email: "bo@example.com",
        email_verified_at: laravel::now(),
        password: "password",
    })
    .await?;
    laravel::model::create!(User {
        name: "Cy",
        email: "cy@example.com",
        email_verified_at: laravel::now(),
        password: "password",
    })
    .await?;

    // Guests are sent to log in.
    app.get("/lists/new").await.assert_redirect_to("/login");

    laravel::model::create!(Group { name: "Produce" }).await?;
    laravel::model::create!(Store { name: "Co-op" }).await?;

    // The form offers the two *other* users for restrictions, not yourself,
    // and every group and store to choose from.
    app.get("/lists/new")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Lists/Create")
        .has("users")
        .equals("users.0.name", "Bo")
        .equals("users.1.name", "Cy")
        .missing("users.2")
        .equals("groups.0.name", "Produce")
        .equals("stores.0.name", "Co-op");

    Ok(())
}

#[laravel::test]
async fn the_edit_list_page_is_prefilled_and_supports_deletion(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let member = User::factory().create().await?;
    let outsider = User::factory().create().await?;

    let dairy = laravel::model::create!(Group { name: "Dairy" }).await?;
    laravel::model::create!(Group { name: "Bakery" }).await?;
    let costco = laravel::model::create!(Store { name: "Costco" }).await?;

    let list = app
        .post("/api/lists")
        .acting_as(&owner)
        .json(json!({ "name": "Weekly groceries", "groups": [dairy.id], "stores": [costco.id] }))
        .await;
    list.assert_created();
    let list_id = list.json()["id"].as_i64().expect("list id");

    app.get(format!("/lists/{list_id}/edit"))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Lists/Edit")
        .equals("list.name", "Weekly groceries")
        .equals("list.shared", true)
        .has("users")
        .missing("users.2")
        .equals("groups.0.name", "Bakery")
        .equals("groups.1.name", "Dairy")
        .equals("stores.0.name", "Costco")
        .equals("groupIds", json!([dairy.id]))
        .equals("storeIds", json!([costco.id]));

    // Restricting through the API is reflected on the edit page…
    app.patch(format!("/api/lists/{list_id}"))
        .acting_as(&owner)
        .json(json!({ "shared": false, "visible_to": [member.id] }))
        .await
        .assert_ok();

    app.get(format!("/lists/{list_id}/edit"))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("list.shared", false)
        .equals("visibleTo.0", member.id);

    // …and now it's a bare 404 for outsiders. Guests go to log in.
    app.get(format!("/lists/{list_id}/edit"))
        .acting_as(&outsider)
        .await
        .assert_not_found();

    app.get(format!("/lists/{list_id}/edit"))
        .await
        .assert_redirect_to("/login");

    // Deleting through the API removes the page.
    app.delete(format!("/api/lists/{list_id}"))
        .acting_as(&owner)
        .await
        .assert_no_content();

    app.get(format!("/lists/{list_id}/edit"))
        .acting_as(&owner)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn correct_credentials_land_on_home(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/login")
        .form([("email", user.email.clone()), ("password", "password".to_string())])
        .await
        .assert_redirect_to("/");

    Ok(())
}

#[laravel::test]
async fn the_settings_page_lists_groups_and_stores_by_name(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/settings").await.assert_redirect_to("/login");

    for (endpoint, name) in [
        ("/api/groups", "Produce"),
        ("/api/groups", "Dairy"),
        ("/api/groups", "canned goods"),
        ("/api/stores", "Co-op"),
    ] {
        app.post(endpoint)
            .acting_as(&user)
            .json(json!({ "name": name }))
            .await
            .assert_created();
    }

    app.get("/settings")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Settings")
        .equals("groups.0.name", "canned goods")
        .equals("groups.1.name", "Dairy")
        .equals("groups.2.name", "Produce")
        .equals("stores.0.name", "Co-op");

    Ok(())
}

#[laravel::test]
async fn the_store_filter_is_remembered_until_cleared(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let costco = laravel::model::create!(app::models::Store { name: "Costco" }).await?;

    let list = app
        .post("/api/lists")
        .acting_as(&user)
        .json(json!({ "name": "Weekly groceries" }))
        .await;
    let list_page = format!("/lists/{}", list.json()["id"].as_i64().expect("list id"));

    app.put("/store-filter")
        .form([("store", costco.id.to_string())])
        .await
        .assert_redirect_to("/login");

    app.put("/store-filter")
        .acting_as(&user)
        .from(&list_page)
        .form([("store", costco.id.to_string())])
        .await
        .assert_redirect_to(&list_page)
        .assert_cookie("store_filter", &costco.id.to_string());

    app.put("/store-filter")
        .acting_as(&user)
        .from(&list_page)
        .form([("store", "999999")])
        .await
        .assert_redirect_back_with_errors(&["store"]);

    app.get(&list_page)
        .acting_as(&user)
        .cookie("store_filter", costco.id.to_string())
        .await
        .assert_inertia()
        .equals("storeFilter", costco.id);

    app.get(&list_page)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("storeFilter", serde_json::Value::Null);

    app.delete("/store-filter")
        .acting_as(&user)
        .from(&list_page)
        .await
        .assert_redirect_to(&list_page)
        .assert_cookie_expired("store_filter");

    // A store deleted since it was remembered no longer filters anything.
    costco.clone().delete().await?;
    app.get(&list_page)
        .acting_as(&user)
        .cookie("store_filter", costco.id.to_string())
        .await
        .assert_inertia()
        .equals("storeFilter", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn the_group_filter_is_remembered_until_cleared(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let dairy = laravel::model::create!(Group { name: "Dairy" }).await?;

    let list = app
        .post("/api/lists")
        .acting_as(&user)
        .json(json!({ "name": "Weekly groceries" }))
        .await;
    let list_page = format!("/lists/{}", list.json()["id"].as_i64().expect("list id"));

    app.put("/group-filter")
        .form([("group", dairy.id.to_string())])
        .await
        .assert_redirect_to("/login");

    app.put("/group-filter")
        .acting_as(&user)
        .from(&list_page)
        .form([("group", dairy.id.to_string())])
        .await
        .assert_redirect_to(&list_page)
        .assert_cookie("group_filter", &dairy.id.to_string());

    app.put("/group-filter")
        .acting_as(&user)
        .from(&list_page)
        .form([("group", "999999")])
        .await
        .assert_redirect_back_with_errors(&["group"]);

    app.get(&list_page)
        .acting_as(&user)
        .cookie("group_filter", dairy.id.to_string())
        .await
        .assert_inertia()
        .equals("groupFilter", dairy.id)
        .equals("storeFilter", serde_json::Value::Null);

    app.delete("/group-filter")
        .acting_as(&user)
        .from(&list_page)
        .await
        .assert_redirect_to(&list_page)
        .assert_cookie_expired("group_filter");

    // A group deleted since it was remembered no longer filters anything.
    dairy.clone().delete().await?;
    app.get(&list_page)
        .acting_as(&user)
        .cookie("group_filter", dairy.id.to_string())
        .await
        .assert_inertia()
        .equals("groupFilter", serde_json::Value::Null);

    Ok(())
}
