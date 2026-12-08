use app::models::User;
use laravel::testing::prelude::*;

async fn new_list(app: &Application, user: &User, body: serde_json::Value) -> i64 {
    let response = app.post("/api/lists").acting_as(user).json(body).await;
    response.assert_created();

    response.json()["id"].as_i64().expect("list id")
}

async fn add(app: &Application, user: &User, list: i64, name: &str) -> i64 {
    let response = app
        .post(format!("/api/lists/{list}/items"))
        .acting_as(user)
        .json(json!({ "name": name }))
        .await;
    response.assert_successful();

    response.json()["id"].as_i64().expect("item id")
}

async fn new_recipe(app: &Application, user: &User, body: serde_json::Value) -> i64 {
    let response = app.post("/api/recipes").acting_as(user).json(body).await;
    response.assert_created();

    response.json()["id"].as_i64().expect("recipe id")
}

/// The list's entries as (name, purchased).
async fn entries(app: &Application, user: &User, list: i64) -> Vec<(String, bool)> {
    let response = app.get(format!("/api/lists/{list}/items")).acting_as(user).await;
    response.assert_ok();

    response
        .json()
        .as_array()
        .expect("entries")
        .iter()
        .map(|entry| {
            (
                entry["name"].as_str().expect("name").to_string(),
                entry["purchased"].as_bool().expect("purchased"),
            )
        })
        .collect()
}

fn names_of(value: &serde_json::Value) -> Vec<String> {
    value
        .as_array()
        .expect("array")
        .iter()
        .map(|entry| entry["name"].as_str().expect("name").to_string())
        .collect()
}

fn owned(pairs: &[(&str, bool)]) -> Vec<(String, bool)> {
    pairs.iter().map(|(name, bought)| (name.to_string(), *bought)).collect()
}

#[laravel::test]
async fn saving_a_recipe_puts_its_items_on_its_list_as_bought(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let weekly = new_list(&app, &user, json!({ "name": "Weekly" })).await;
    let milk = add(&app, &user, weekly, "Milk").await;

    let created = app
        .post("/api/recipes")
        .acting_as(&user)
        .json(json!({
            "name": "Pancakes",
            "description": "Sunday mornings",
            "list": weekly,
            "items": ["milk", "Flour", "Eggs", "  flour  "],
        }))
        .await;
    created.assert_created().assert_json(json!({
        "name": "Pancakes",
        "description": "Sunday mornings",
        "list": { "id": weekly, "name": "Weekly" },
    }));

    let body = created.json();
    assert_eq!(names_of(&body["items"]), ["Eggs", "Flour", "Milk"]);
    assert_eq!(
        body["items"][2]["id"].as_i64(),
        Some(milk),
        "an existing item is reused, ignoring case"
    );

    // New items arrive bought; Milk was already to buy and stays so.
    assert_eq!(
        entries(&app, &user, weekly).await,
        owned(&[("Eggs", true), ("Flour", true), ("Milk", false)])
    );

    let flour = body["items"][1]["id"].as_i64().expect("item id");
    let history = app.get(format!("/api/items/{flour}/events")).acting_as(&user).await;
    history.assert_ok();
    assert_eq!(history.json()[0]["action"], "created");
    assert_eq!(history.json()[0]["changes"]["purchased"], true);

    Ok(())
}

#[laravel::test]
async fn saving_a_recipe_leaves_an_existing_item_to_buy_on_other_lists(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let weekly = new_list(&app, &user, json!({ "name": "Weekly" })).await;
    let baking = new_list(&app, &user, json!({ "name": "Baking" })).await;
    add(&app, &user, weekly, "Butter").await;

    new_recipe(
        &app,
        &user,
        json!({ "name": "Cookies", "list": baking, "items": ["Butter", "Sugar"] }),
    )
    .await;

    assert_eq!(entries(&app, &user, weekly).await, owned(&[("Butter", false)]));
    assert_eq!(
        entries(&app, &user, baking).await,
        owned(&[("Butter", false), ("Sugar", true)])
    );

    Ok(())
}

#[laravel::test]
async fn recipes_are_listed_alphabetically_and_validated(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let weekly = new_list(&app, &user, json!({ "name": "Weekly" })).await;

    new_recipe(
        &app,
        &user,
        json!({ "name": "pancakes", "list": weekly, "items": ["Flour", "Eggs"] }),
    )
    .await;
    new_recipe(&app, &user, json!({ "name": "Chili", "list": weekly, "items": [] })).await;

    let index = app.get("/api/recipes").acting_as(&user).await;
    index.assert_ok();
    let body = index.json();
    assert_eq!(names_of(&body), ["Chili", "pancakes"]);
    assert_eq!(body[1]["items_count"], 2);
    assert_eq!(body[1]["list"], json!({ "id": weekly, "name": "Weekly" }));

    for (body, field) in [
        (json!({ "name": "Pancakes", "list": weekly }), "name"),
        (json!({ "name": "", "list": weekly }), "name"),
        (json!({ "name": "Soup" }), "list"),
        (json!({ "name": "Soup", "list": 999_999 }), "list"),
        (
            json!({ "name": "Soup", "list": weekly, "description": "x".repeat(1001) }),
            "description",
        ),
    ] {
        app.post("/api/recipes")
            .acting_as(&user)
            .json(body)
            .await
            .assert_invalid(&[field]);
    }

    Ok(())
}

#[laravel::test]
async fn recipes_follow_their_lists_visibility(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let outsider = User::factory().create().await?;
    let secret = new_list(&app, &owner, json!({ "name": "Secret", "shared": false })).await;
    let recipe = new_recipe(
        &app,
        &owner,
        json!({ "name": "Cake", "list": secret, "items": ["Sugar"] }),
    )
    .await;

    assert!(names_of(&app.get("/api/recipes").acting_as(&outsider).await.json()).is_empty());
    app.get(format!("/api/recipes/{recipe}"))
        .acting_as(&outsider)
        .await
        .assert_not_found();
    app.post(format!("/api/recipes/{recipe}/to-buy"))
        .acting_as(&outsider)
        .await
        .assert_not_found();
    app.delete(format!("/api/recipes/{recipe}"))
        .acting_as(&outsider)
        .await
        .assert_not_found();

    // Nobody can save a recipe onto a list they can't see.
    app.post("/api/recipes")
        .acting_as(&outsider)
        .json(json!({ "name": "Pie", "list": secret }))
        .await
        .assert_invalid(&["list"]);

    // Once its list is gone, the recipe stays, with no list, for everyone.
    app.delete(format!("/api/lists/{secret}"))
        .acting_as(&owner)
        .await
        .assert_no_content();

    assert_eq!(
        names_of(&app.get("/api/recipes").acting_as(&outsider).await.json()),
        ["Cake"]
    );
    app.assert_database_has("recipes", json!({ "id": recipe, "list_id": secret }))
        .await;

    let orphan = app.get(format!("/api/recipes/{recipe}")).acting_as(&outsider).await;
    orphan.assert_ok();
    assert_eq!(orphan.json()["list"], serde_json::Value::Null);

    app.post(format!("/api/recipes/{recipe}/to-buy"))
        .acting_as(&outsider)
        .await
        .assert_invalid(&["list"]);

    Ok(())
}

#[laravel::test]
async fn updating_replaces_the_recipe_and_puts_its_items_on_the_new_list(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let weekly = new_list(&app, &user, json!({ "name": "Weekly" })).await;
    let costco = new_list(&app, &user, json!({ "name": "Costco" })).await;
    let recipe = new_recipe(
        &app,
        &user,
        json!({ "name": "Pancakes", "list": weekly, "items": ["Flour", "Eggs"] }),
    )
    .await;

    let updated = app
        .put(format!("/api/recipes/{recipe}"))
        .acting_as(&user)
        .json(json!({ "name": "Crêpes", "description": null, "list": costco, "items": ["Flour", "Butter"] }))
        .await;
    updated.assert_ok().assert_json(json!({
        "name": "Crêpes",
        "description": null,
        "list": { "id": costco, "name": "Costco" },
    }));
    assert_eq!(names_of(&updated.json()["items"]), ["Butter", "Flour"]);

    // The new list gets the items; the old one keeps what it had, Eggs included.
    assert_eq!(
        entries(&app, &user, costco).await,
        owned(&[("Butter", true), ("Flour", true)])
    );
    assert_eq!(
        entries(&app, &user, weekly).await,
        owned(&[("Eggs", true), ("Flour", true)])
    );

    Ok(())
}

#[laravel::test]
async fn a_recipes_items_are_marked_to_buy_and_bought_together(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let weekly = new_list(&app, &user, json!({ "name": "Weekly" })).await;
    add(&app, &user, weekly, "Bread").await;
    let recipe = new_recipe(
        &app,
        &user,
        json!({ "name": "Pancakes", "list": weekly, "items": ["Flour", "Eggs"] }),
    )
    .await;
    let eggs = add(&app, &user, weekly, "Eggs").await;

    // Eggs is taken off the list since; marking to buy puts it back.
    app.delete(format!("/api/lists/{weekly}/items/{eggs}"))
        .acting_as(&user)
        .await
        .assert_no_content();

    let to_buy = app.post(format!("/api/recipes/{recipe}/to-buy")).acting_as(&user).await;
    to_buy.assert_ok();
    assert_eq!(names_of(&to_buy.json()), ["Bread", "Eggs", "Flour"]);
    assert_eq!(
        entries(&app, &user, weekly).await,
        owned(&[("Bread", false), ("Eggs", false), ("Flour", false)])
    );

    // Marking bought leaves Bread, which isn't in the recipe, to buy.
    app.delete(format!("/api/recipes/{recipe}/to-buy"))
        .acting_as(&user)
        .await
        .assert_ok();
    assert_eq!(
        entries(&app, &user, weekly).await,
        owned(&[("Bread", false), ("Eggs", true), ("Flour", true)])
    );

    let history = app.get(format!("/api/items/{eggs}/events")).acting_as(&user).await;
    assert_eq!(
        history.json()[0]["changes"]["purchased"],
        json!({ "from": false, "to": true })
    );

    Ok(())
}

#[laravel::test]
async fn deleting_a_recipe_leaves_its_items_on_the_list(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let weekly = new_list(&app, &user, json!({ "name": "Weekly" })).await;
    let recipe = new_recipe(
        &app,
        &user,
        json!({ "name": "Pancakes", "list": weekly, "items": ["Flour"] }),
    )
    .await;

    app.delete(format!("/api/recipes/{recipe}"))
        .acting_as(&user)
        .await
        .assert_no_content();

    app.get(format!("/api/recipes/{recipe}"))
        .acting_as(&user)
        .await
        .assert_not_found();
    assert_eq!(entries(&app, &user, weekly).await, owned(&[("Flour", true)]));
    assert!(names_of(&app.get("/api/recipes").acting_as(&user).await.json()).is_empty());
    app.get(format!("/lists/{weekly}"))
        .acting_as(&user)
        .await
        .assert_inertia()
        .missing("recipes.0");
    app.get(format!("/api/lists/{weekly}/items?recipe={recipe}"))
        .acting_as(&user)
        .await
        .assert_invalid(&["recipe"]);

    // Only marked deleted, its items kept, so it can be restored.
    app.assert_database_has("recipes", json!({ "id": recipe, "status": -1 }))
        .await;
    app.assert_database_has("item_recipe", json!({ "recipe_id": recipe }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_deleted_recipes_name_can_be_used_again(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let weekly = new_list(&app, &user, json!({ "name": "Weekly" })).await;
    let recipe = new_recipe(&app, &user, json!({ "name": "Pancakes", "list": weekly })).await;

    app.delete(format!("/api/recipes/{recipe}"))
        .acting_as(&user)
        .await
        .assert_no_content();

    new_recipe(&app, &user, json!({ "name": "pancakes", "list": weekly })).await;

    Ok(())
}

#[laravel::test]
async fn home_and_the_recipe_pages_show_visible_recipes(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let outsider = User::factory().create().await?;
    let weekly = new_list(&app, &user, json!({ "name": "Weekly" })).await;
    let secret = new_list(&app, &user, json!({ "name": "Secret", "shared": false })).await;
    let recipe = new_recipe(
        &app,
        &user,
        json!({ "name": "Pancakes", "list": weekly, "items": ["Flour", "Eggs"] }),
    )
    .await;
    let hidden = new_recipe(&app, &user, json!({ "name": "Cake", "list": secret, "items": [] })).await;

    app.get("/")
        .acting_as(&outsider)
        .await
        .assert_inertia()
        .component("Home")
        .equals("recipes.0.name", "Pancakes")
        .equals("recipes.0.list.name", "Weekly")
        .equals("recipes.0.items_count", 2)
        .missing("recipes.1");

    app.get("/recipes/new")
        .acting_as(&outsider)
        .await
        .assert_inertia()
        .component("Recipes/Edit")
        .equals("recipe", serde_json::Value::Null)
        .equals("lists.0.name", "Weekly")
        .missing("lists.1");

    app.get(format!("/recipes/{recipe}"))
        .acting_as(&outsider)
        .await
        .assert_inertia()
        .component("Recipes/Edit")
        .equals("recipe.name", "Pancakes")
        .equals("recipe.items.0.name", "Eggs");

    app.get(format!("/recipes/{hidden}"))
        .acting_as(&outsider)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_list_page_offers_its_recipes_to_filter_by(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let weekly = new_list(&app, &user, json!({ "name": "Weekly" })).await;
    let other = new_list(&app, &user, json!({ "name": "Other" })).await;
    let flour = add(&app, &user, weekly, "Flour").await;
    new_recipe(
        &app,
        &user,
        json!({ "name": "Pancakes", "list": weekly, "items": ["Flour"] }),
    )
    .await;
    new_recipe(&app, &user, json!({ "name": "Bread", "list": weekly, "items": [] })).await;
    new_recipe(
        &app,
        &user,
        json!({ "name": "Cake", "list": other, "items": ["Flour"] }),
    )
    .await;

    app.get(format!("/lists/{weekly}"))
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Lists/Show")
        .equals("recipes.0.name", "Bread")
        .equals("recipes.1.name", "Pancakes")
        .equals("recipes.1.item_ids", json!([flour]))
        .missing("recipes.2");

    Ok(())
}

#[laravel::test]
async fn a_lists_items_can_be_filtered_by_a_visible_recipe(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let owner = User::factory().create().await?;
    let weekly = new_list(&app, &user, json!({ "name": "Weekly" })).await;
    add(&app, &user, weekly, "Flour").await;
    add(&app, &user, weekly, "Eggs").await;
    add(&app, &user, weekly, "Milk").await;
    let pancakes = new_recipe(
        &app,
        &user,
        json!({ "name": "Pancakes", "list": weekly, "items": ["Flour", "Eggs", "Sugar"] }),
    )
    .await;
    let secret = new_list(&app, &owner, json!({ "name": "Secret", "shared": false })).await;
    let cake = new_recipe(
        &app,
        &owner,
        json!({ "name": "Cake", "list": secret, "items": ["Milk"] }),
    )
    .await;

    // Sugar went on the list bought, so "to buy" leaves it out.
    let response = app
        .get(format!("/api/lists/{weekly}/items?recipe={pancakes}&purchased=false"))
        .acting_as(&user)
        .await;
    response.assert_ok();
    assert_eq!(names_of(&response.json()), ["Eggs".to_string(), "Flour".to_string()]);

    // A recipe the user can't see is refused, not ignored, so it never reads as the whole list.
    app.get(format!("/api/lists/{weekly}/items?recipe={cake}"))
        .acting_as(&user)
        .await
        .assert_invalid(&["recipe"]);

    Ok(())
}

#[laravel::test]
async fn a_recipe_can_keep_its_source_url(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let weekly = new_list(&app, &user, json!({ "name": "Weekly" })).await;
    let url = "https://example.com/pancakes";
    let recipe = new_recipe(
        &app,
        &user,
        json!({ "name": "Pancakes", "list": weekly, "source_url": url }),
    )
    .await;

    let shown = app.get(format!("/api/recipes/{recipe}")).acting_as(&user).await;
    assert_eq!(shown.json()["source_url"], url);

    // Only web links, so the page never links to a script.
    app.put(format!("/api/recipes/{recipe}"))
        .acting_as(&user)
        .json(json!({ "name": "Pancakes", "list": weekly, "source_url": "javascript:alert(1)" }))
        .await
        .assert_invalid(&["source_url"]);

    let cleared = app
        .put(format!("/api/recipes/{recipe}"))
        .acting_as(&user)
        .json(json!({ "name": "Pancakes", "list": weekly, "source_url": "" }))
        .await;
    cleared.assert_ok();
    assert_eq!(cleared.json()["source_url"], serde_json::Value::Null);

    Ok(())
}
