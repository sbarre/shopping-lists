use std::sync::Mutex;

use laravel::Application;
use laravel::container::Inject;
use laravel::foundation::ApplicationBuilder;
use laravel::testing::{MakesConsoleRequests, MakesHttpRequests};
use laravel::validation::Validate;
use laravel_mcp::testing::InteractsWithMcp;
use laravel_mcp::{
    Input, Mcp, McpServiceProvider, Message, Method, Middleware, Next, Prompt, Request, Response, Tool, ToolResult,
    Validated, prompt, resource, tool,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Clone, Serialize, JsonSchema)]
struct User {
    id: u64,
    name: String,
}

struct Users(Vec<User>);

impl Users {
    fn find(&self, id: u64) -> Option<User> {
        self.0.iter().find(|user| user.id == id).cloned()
    }
}

/// The requests the audit middleware saw, with whether each tool call failed.
#[derive(Default)]
struct Audit(Mutex<Vec<String>>);

#[derive(Deserialize, JsonSchema)]
struct FindUserInput {
    /// The user's ID.
    id: u64,
}

struct FindUser;

impl Tool for FindUser {
    type Input = FindUserInput;
    type Output = User;

    const NAME: &'static str = "find_user";
    const DESCRIPTION: &'static str = "Find a user by their ID.";

    async fn handle(&self, input: FindUserInput, request: &Request) -> ToolResult<User> {
        let users = request.resolve::<Users>().await?;

        users
            .find(input.id)
            .ok_or_else(|| laravel::abort_with(404, "No user has that ID."))
    }
}

#[derive(Deserialize, JsonSchema, Validate)]
struct Rename {
    id: u64,
    #[validate(required, min_length(3))]
    name: String,
}

async fn rename_user(input: Validated<Rename>, users: Inject<Users>, request: Request) -> ToolResult<String> {
    let user = users.find(input.id).ok_or_else(|| laravel::abort(404))?;
    let admin = request.principal::<String>().cloned().unwrap_or_default();

    Ok(format!("{admin} renamed {} to {}", user.name, input.name))
}

async fn explode() -> ToolResult<()> {
    Err(laravel::Error::msg("the database password is hunter2"))
}

async fn app_name() -> ToolResult<String> {
    Ok(laravel::config().app.name.clone())
}

async fn ping() -> ToolResult<&'static str> {
    Ok("pong")
}

async fn guidelines() -> laravel::Result<String> {
    Ok("# Guidelines\n\nWrite the test first.".to_owned())
}

#[derive(Deserialize, JsonSchema)]
struct Topic {
    /// What to explain.
    topic: String,
}

async fn explain(input: Input<Topic>) -> laravel::Result<String> {
    Ok(format!("Explain {} to a new teammate.", input.topic))
}

#[derive(Deserialize, JsonSchema)]
struct ReviewCodeArguments {
    /// The code to review.
    code: String,
}

struct ReviewCode;

impl Prompt for ReviewCode {
    type Arguments = ReviewCodeArguments;

    const NAME: &'static str = "review_code";
    const DESCRIPTION: &'static str = "Review code against the conventions.";

    async fn handle(&self, arguments: ReviewCodeArguments, _: &Request) -> laravel::Result<Vec<Message>> {
        Ok(vec![
            Message::user(format!("Review this code:\n{}", arguments.code)),
            Message::assistant("Here is my review:"),
        ])
    }
}

/// Lets through requests that a test authenticated, or that carry the token `secret`.
struct RequireToken;

impl Middleware for RequireToken {
    async fn handle(&self, mut request: Request, next: Next) -> laravel::Result<Response> {
        if !request.is_authenticated() {
            if request.bearer_token() != Some("secret") {
                return Err(laravel::abort_with(401, "Send a valid token."));
            }
            request.set_principal("token holder".to_owned());
        }

        next.run(request).await
    }
}

struct RecordRequests;

impl Middleware for RecordRequests {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let method = request.method().to_string();
        let response = next.run(request).await;
        let failed = response.as_ref().map_or(true, Response::is_error);
        laravel::resolve::<Audit>()
            .await?
            .0
            .lock()
            .unwrap()
            .push(format!("{method} failed={failed}"));

        response
    }
}

fn register(mcp: &mut Mcp) {
    mcp.server("administration")
        .title("Administration")
        .instructions("Manage the application's users.")
        .middleware(RecordRequests)
        .middleware(RequireToken)
        .tool(FindUser)
        .tool(
            tool("rename_user", rename_user)
                .description("Rename a user.")
                .destructive(),
        )
        .tool(tool("explode", explode))
        .tool(tool("app_name", app_name).read_only())
        .http("/mcp/administration");

    mcp.server("engineering")
        .tool(tool("ping", ping).description("Check that the server answers."))
        .resource(
            resource("engineering://guidelines", "guidelines", guidelines)
                .description("The engineering guidelines.")
                .mime_type("text/markdown"),
        )
        .prompt(ReviewCode)
        .prompt(prompt("explain", explain).description("Explain a topic."))
        .http("/mcp/engineering");
}

fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("APP_NAME", "Acme")
        .with_providers(|providers| {
            providers.add(McpServiceProvider::new(register));
        })
        .with_services(|app| {
            app.instance(Users(vec![User {
                id: 1,
                name: "Taylor".to_owned(),
            }]));
            app.instance(Audit::default());
        })
}

fn create() -> Application {
    configure().create()
}

#[laravel::test(app = create)]
async fn a_tool_resolves_services_and_returns_structured_output(app: Application) {
    app.mcp("administration")
        .acting_as("admin".to_owned())
        .call_tool("find_user", json!({ "id": 1 }))
        .await
        .assert_success()
        .assert_json_path("id", 1)
        .assert_json_path("name", "Taylor");
}

#[laravel::test(app = create)]
async fn a_client_error_from_a_tool_is_a_result_the_model_reads(app: Application) {
    app.mcp("administration")
        .acting_as("admin".to_owned())
        .call_tool("find_user", json!({ "id": 99 }))
        .await
        .assert_error()
        .assert_see("No user has that ID.");
}

#[laravel::test(app = create)]
async fn arguments_that_dont_decode_fail_the_call_with_the_reason(app: Application) {
    app.mcp("administration")
        .acting_as("admin".to_owned())
        .call_tool("find_user", json!({ "id": "one" }))
        .await
        .assert_error()
        .assert_see("The arguments are invalid");
}

#[laravel::test(app = create)]
async fn validated_arguments_run_their_rules(app: Application) {
    let mcp = app.mcp("administration").acting_as("admin".to_owned());

    mcp.call_tool("rename_user", json!({ "id": 1, "name": "Ab" }))
        .await
        .assert_invalid("name")
        .assert_dont_see("renamed");
    mcp.call_tool("rename_user", json!({ "id": 1, "name": "Abigail" }))
        .await
        .assert_success()
        .assert_see("admin renamed Taylor to Abigail");
}

#[laravel::test]
async fn a_server_error_is_reported_and_its_message_is_hidden_outside_debug_mode() {
    let app = configure().with_env("APP_DEBUG", "false").create();

    app.mcp("administration")
        .acting_as("admin".to_owned())
        .call_tool("explode", json!({}))
        .await
        .assert_error()
        .assert_see("Server Error")
        .assert_dont_see("hunter2");
}

#[laravel::test(app = create)]
async fn tools_run_inside_the_application(app: Application) {
    app.mcp("administration")
        .acting_as("admin".to_owned())
        .call_tool("app_name", json!({}))
        .await
        .assert_success()
        .assert_see("Acme");
}

#[laravel::test(app = create)]
async fn middleware_authenticate_requests_and_see_their_responses(app: Application) {
    let refused = app
        .mcp("administration")
        .try_call_tool("find_user", json!({ "id": 1 }))
        .await
        .expect_err("the request has no token");
    assert_eq!(refused.status(), 401);

    app.mcp("administration")
        .with_header("Authorization", "Bearer secret")
        .call_tool("rename_user", json!({ "id": 1, "name": "Abigail" }))
        .await
        .assert_see("token holder renamed Taylor to Abigail");
    app.mcp("administration")
        .acting_as("admin".to_owned())
        .call_tool("find_user", json!({ "id": 99 }))
        .await;

    let audit = app.resolve::<Audit>().await;
    assert_eq!(
        *audit.0.lock().unwrap(),
        [
            "tools/call find_user failed=true",
            "tools/call rename_user failed=false",
            "tools/call find_user failed=true",
        ]
    );
}

#[laravel::test(app = create)]
async fn a_missing_tool_fails_the_request(app: Application) {
    let error = app
        .mcp("engineering")
        .try_call_tool("missing", json!({}))
        .await
        .expect_err("the tool doesn't exist");

    assert_eq!(error.status(), 404);
}

#[laravel::test(app = create)]
async fn servers_list_their_tools_resources_and_prompts(app: Application) {
    assert_eq!(
        app.mcp("administration").acting_as(()).tools().await,
        ["find_user", "rename_user", "explode", "app_name"]
    );

    app.mcp("engineering")
        .read_resource("engineering://guidelines")
        .await
        .assert_see("Write the test first.");
    app.mcp("engineering")
        .get_prompt("review_code", json!({ "code": "fn main() {}" }))
        .await
        .assert_see("Review this code:\nfn main() {}")
        .assert_see("Here is my review:");
    app.mcp("engineering")
        .get_prompt("explain", json!({ "topic": "ownership" }))
        .await
        .assert_see("Explain ownership to a new teammate.");
}

#[laravel::test]
async fn duplicate_names_stop_the_application_from_booting() {
    let error = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(McpServiceProvider::new(|mcp| {
                mcp.server("tools")
                    .tool(tool("ping", ping))
                    .tool(tool("ping", ping))
                    .tool(tool("not valid", ping));
            }));
        })
        .create()
        .boot()
        .await
        .expect_err("booting fails")
        .to_string();

    assert!(
        error.contains("the MCP server `tools` has two of the tool `ping`"),
        "{error}"
    );
    assert!(error.contains("the tool name `not valid`"), "{error}");
}

/// A JSON-RPC request to a server's HTTP route, as a Streamable HTTP client sends it.
fn rpc(method: &str, params: &serde_json::Value) -> serde_json::Value {
    json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params })
}

#[laravel::test(app = create)]
async fn a_server_answers_over_http_in_the_request_context(app: Application) {
    let call = |token: &'static str| {
        app.post("/mcp/administration")
            .json(rpc(
                "tools/call",
                &json!({ "name": "find_user", "arguments": { "id": 1 } }),
            ))
            .header("accept", "application/json, text/event-stream")
            .header("authorization", format!("Bearer {token}"))
    };

    let response = call("secret").await;
    response.assert_ok();
    let body = response.json();
    assert_eq!(body["result"]["structuredContent"]["name"], "Taylor", "{body:#}");

    let refused = call("wrong").await.json();
    assert_eq!(refused["error"]["message"], "Send a valid token.", "{refused:#}");

    let initialize = app
        .post("/mcp/engineering")
        .json(rpc(
            "initialize",
            &json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "test", "version": "1.0.0" },
            }),
        ))
        .header("accept", "application/json, text/event-stream")
        .await
        .json();
    assert_eq!(
        initialize["result"]["serverInfo"]["name"], "engineering",
        "{initialize:#}"
    );
    assert!(
        initialize["result"]["capabilities"]["tools"].is_object(),
        "{initialize:#}"
    );
    assert!(
        initialize["result"]["capabilities"]["prompts"].is_object(),
        "{initialize:#}"
    );
}

#[laravel::test(app = create)]
async fn commands_list_servers_and_call_tools(app: Application) {
    app.command("mcp:list")
        .await
        .assert_successful()
        .assert_output_contains("administration")
        .assert_output_contains("/mcp/engineering");
    app.command("mcp:tools administration")
        .await
        .assert_successful()
        .assert_output_contains("rename_user")
        .assert_output_contains("destructive");
    app.command("mcp:call engineering ping")
        .await
        .assert_successful()
        .assert_output_contains("pong");
    app.command("mcp:call administration find_user --input '{\"id\": 1}'")
        .await
        .assert_failed()
        .assert_error_output_contains("Send a valid token.");
    app.command("mcp:call engineering missing")
        .await
        .assert_failed()
        .assert_error_output_contains("The tool `missing` doesn't exist.");
}

#[laravel::test]
async fn make_commands_write_stubs_in_the_module_they_name() {
    let directory = tempfile::tempdir().unwrap();
    let app = configure().for_testing(directory.path()).create();

    app.command("make:mcp-tool users/FindAccount").await.assert_successful();
    app.command("make:mcp-tool users/FindAccount").await.assert_failed();
    app.command("make:mcp-prompt ReviewCode").await.assert_successful();

    let tool = std::fs::read_to_string(directory.path().join("src/users/mcp/tools/find_account.rs")).unwrap();
    assert!(tool.contains("pub struct FindAccount;"), "{tool}");
    assert!(tool.contains(r#"const NAME: &'static str = "find_account";"#), "{tool}");
    let prompt = std::fs::read_to_string(directory.path().join("src/mcp/prompts/review_code.rs")).unwrap();
    assert!(prompt.contains("impl Prompt for ReviewCode"), "{prompt}");
}

#[test]
fn method_names_follow_the_protocol() {
    assert_eq!(Method::CallTool("ping".into()).to_string(), "tools/call ping");
    assert_eq!(Method::ListPrompts.to_string(), "prompts/list");
}
