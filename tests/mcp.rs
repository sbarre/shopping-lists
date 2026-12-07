use app::models::User;
use laravel::testing::prelude::*;
use laravel_mcp::testing::InteractsWithMcp;
use serde_json::Value;

const ACCEPT: &str = "application/json, text/event-stream";

fn rpc(method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params })
}

#[laravel::test]
async fn requests_without_a_valid_api_key_are_refused(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/api/mcp")
        .json(rpc("tools/list", json!({})))
        .header("accept", ACCEPT)
        .await
        .assert_unauthorized();

    app.post("/api/mcp")
        .token("not-a-key")
        .json(rpc("tools/list", json!({})))
        .header("accept", ACCEPT)
        .await
        .assert_unauthorized();

    let login = app
        .post("/api/login")
        .json(json!({ "email": user.email, "password": "password" }))
        .await;
    login.assert_no_content();

    app.post("/api/mcp")
        .with_cookies_from(&login)
        .json(rpc("tools/list", json!({})))
        .header("accept", ACCEPT)
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn older_clients_initialize(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let initialized = app
        .post("/api/mcp")
        .token(&user.api_key)
        .json(rpc(
            "initialize",
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "test", "version": "1.0.0" },
            }),
        ))
        .header("accept", ACCEPT)
        .await;
    initialized.assert_ok();

    let result = &initialized.json()["result"];
    assert_eq!(result["protocolVersion"], "2025-06-18");
    assert_eq!(result["serverInfo"]["name"], "lists");
    assert_eq!(result["serverInfo"]["title"], "Shopping Lists");
    assert_eq!(result["capabilities"], json!({ "tools": {} }));

    Ok(())
}

#[laravel::test]
async fn current_clients_discover_the_server(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let discovered = app
        .post("/api/mcp")
        .token(&user.api_key)
        .json(rpc(
            "server/discover",
            json!({ "_meta": {
                "io.modelcontextprotocol/protocolVersion": "2026-07-28",
                "io.modelcontextprotocol/clientCapabilities": {},
                "io.modelcontextprotocol/clientInfo": { "name": "test", "version": "1.0.0" },
            } }),
        ))
        .header("accept", ACCEPT)
        .header("mcp-protocol-version", "2026-07-28")
        .header("mcp-method", "server/discover")
        .await;
    discovered.assert_ok();

    let result = &discovered.json()["result"];
    let versions = result["supportedVersions"].as_array().expect("supported versions");
    assert!(versions.contains(&json!("2024-11-05")), "{result:#}");
    assert!(versions.contains(&json!("2026-07-28")), "{result:#}");
    assert_eq!(result["_meta"]["io.modelcontextprotocol/serverInfo"]["name"], "lists");

    Ok(())
}

#[laravel::test]
async fn the_endpoint_is_stateless_json(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/api/mcp")
        .token(&user.api_key)
        .header("accept", ACCEPT)
        .await
        .assert_status(405);
    app.delete("/api/mcp")
        .token(&user.api_key)
        .header("accept", ACCEPT)
        .await
        .assert_status(405);

    let notified = app
        .post("/api/mcp")
        .token(&user.api_key)
        .json(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
        .header("accept", ACCEPT)
        .await;
    notified.assert_status(202);
    assert_eq!(notified.text(), "");

    let pong = app
        .post("/api/mcp")
        .token(&user.api_key)
        .json(rpc("ping", json!({})))
        .header("accept", ACCEPT)
        .await
        .json();
    assert_eq!(pong["result"], json!({}));

    app.post("/api/mcp")
        .token(&user.api_key)
        .json(rpc("tools/list", json!({})))
        .header("accept", "application/json")
        .await
        .assert_status(406);

    let unknown_tool = app
        .post("/api/mcp")
        .token(&user.api_key)
        .json(rpc("tools/call", json!({ "name": "nope", "arguments": {} })))
        .header("accept", ACCEPT)
        .await
        .json();
    assert_eq!(unknown_tool["error"]["code"], -32602);

    let unknown_method = app
        .post("/api/mcp")
        .token(&user.api_key)
        .json(rpc("nope/nope", json!({})))
        .header("accept", ACCEPT)
        .await
        .json();
    assert_eq!(unknown_method["error"]["code"], -32601);

    Ok(())
}

#[laravel::test]
async fn console_calls_without_a_key_are_refused(app: Application) {
    app.command("mcp:call lists whoami")
        .await
        .assert_failed()
        .assert_error_output_contains("Send your API key.");
}

#[laravel::test]
async fn whoami_never_reveals_the_api_key(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.mcp("lists")
        .acting_as(user.clone())
        .call_tool("whoami", json!({}))
        .await
        .assert_success()
        .assert_json_path("id", user.id)
        .assert_json_path("email", &user.email)
        .assert_dont_see(&user.api_key);

    Ok(())
}

#[laravel::test]
async fn list_users_wraps_the_directory(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    User::factory().create().await?;

    let listed = app
        .mcp("lists")
        .acting_as(user)
        .call_tool("list_users", json!({}))
        .await;
    listed.assert_success();

    let users = listed.json()["users"].as_array().expect("users").clone();
    assert_eq!(users.len(), 2);
    for person in users {
        let keys: Vec<&String> = person.as_object().expect("a person").keys().collect();
        assert_eq!(keys, ["id", "name"]);
    }

    Ok(())
}

const TOOLS: [&str; 30] = [
    "add_item",
    "add_items",
    "add_recipe_to_list",
    "create_group",
    "create_list",
    "create_recipe",
    "create_store",
    "delete_group",
    "delete_list",
    "delete_recipe",
    "delete_store",
    "get_activity",
    "get_item_history",
    "get_list",
    "get_recipe",
    "list_groups",
    "list_items",
    "list_lists",
    "list_recipes",
    "list_stores",
    "list_users",
    "mark_recipe_bought",
    "remove_item",
    "rename_group",
    "rename_store",
    "search_items",
    "update_item",
    "update_list",
    "update_recipe",
    "whoami",
];

#[laravel::test]
async fn the_server_offers_exactly_the_specified_tools(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let mut names = app.mcp("lists").acting_as(user.clone()).tools().await;
    names.sort();
    assert_eq!(names, TOOLS);

    let listed = app
        .post("/api/mcp")
        .token(&user.api_key)
        .json(rpc("tools/list", json!({})))
        .header("accept", ACCEPT)
        .await
        .json();
    let tools = listed["result"]["tools"].as_array().expect("tools");
    let hinted = |hint: &str| -> Vec<&str> {
        let mut names: Vec<&str> = tools
            .iter()
            .filter(|tool| tool["annotations"][hint] == true)
            .map(|tool| tool["name"].as_str().expect("name"))
            .collect();
        names.sort();
        names
    };

    assert_eq!(
        hinted("readOnlyHint"),
        [
            "get_activity",
            "get_item_history",
            "get_list",
            "get_recipe",
            "list_groups",
            "list_items",
            "list_lists",
            "list_recipes",
            "list_stores",
            "list_users",
            "search_items",
            "whoami",
        ]
    );
    assert_eq!(
        hinted("destructiveHint"),
        [
            "delete_group",
            "delete_list",
            "delete_recipe",
            "delete_store",
            "remove_item"
        ]
    );

    Ok(())
}

#[laravel::test]
async fn a_deleted_users_key_is_refused(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.command_args(["user:delete", user.email.as_str()])
        .expects_confirmation("Delete this user?", true)
        .await
        .assert_successful();

    app.post("/api/mcp")
        .token(&user.api_key)
        .json(rpc("tools/list", json!({})))
        .header("accept", ACCEPT)
        .await
        .assert_unauthorized();

    Ok(())
}
