# Laravel MCP

Serve your Laravel Rust application to AI agents over the [Model Context Protocol](https://modelcontextprotocol.io).

MCP is an additional interface to your application, beside HTTP routes, console commands, and queued jobs. Tools, resources, and prompts run inside the application, so they use the same services, configuration, database, models, validation, and cache as your handlers. The protocol, JSON-RPC, and transports come from [`rmcp`](https://docs.rs/rmcp), the official Rust SDK for MCP servers.

- [Installation](#installation)
- [Defining servers](#defining-servers)
- [Tools](#tools)
- [Resources](#resources)
- [Prompts](#prompts)
- [Errors](#errors)
- [Middleware](#middleware)
- [Transports](#transports)
- [Commands](#commands)
- [Testing](#testing)

## Installation

```shell
cargo add laravel-rust-mcp schemars serde
```

Define your servers in `src/routes/mcp.rs`, then register the provider in `src/app.rs`:

```rust
use laravel::Application;
use laravel_mcp::McpServiceProvider;

Application::configure()
    .with_providers(|providers| {
        providers.add(McpServiceProvider::new(crate::routes::mcp::register));
    })
```

## Defining servers

An application can define several servers, each with its own tools, resources, prompts, and middleware:

```rust
use laravel_mcp::{Mcp, tool};

pub fn register(mcp: &mut Mcp) {
    mcp.server("engineering")
        .title("Engineering Assistant")
        .version("1.0.0")
        .instructions("Provides engineering standards and architecture.")
        .tool(GetConventions)
        .resource(Guidelines)
        .prompt(ReviewCode)
        .http("/mcp/engineering");

    mcp.server("administration")
        .middleware(Authenticate)
        .tool(FindUser);
}
```

Two tools with the same name, or a name with characters other than letters, digits, `_`, `-`, and `.`, stop the application from booting.

## Tools

A tool is the MCP equivalent of an invokable controller. The simplest is an async function, whose arguments are extractors as a route handler's are:

```rust
use laravel::container::Inject;
use laravel_mcp::{Input, ToolResult, tool};
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Deserialize, JsonSchema)]
pub struct FindUserInput {
    /// The user's ID.
    pub id: u64,
}

pub async fn find_user(input: Input<FindUserInput>, users: Inject<UserService>) -> ToolResult<User> {
    users.find(input.id).await
}

mcp.server("administration").tool(
    tool("find_user", find_user)
        .description("Find a user by their ID.")
        .read_only(),
);
```

| Argument | Receives |
| --- | --- |
| `Input<T>` | The arguments, decoded into `T`. `T`'s JSON Schema becomes the tool's input schema, so its doc comments tell the model what to send. |
| `Validated<T>` | The arguments, decoded and checked against `T`'s `#[validate(..)]` rules. |
| `Inject<T>` | A service from the container. |
| `Request` | The request: its server, transport, headers, principal, and cancellation. |

A tool's output that serializes to an object is sent as structured content, with an output schema. A string is sent as text.

For a tool with its own struct, implement `Tool`:

```rust
use laravel_mcp::{Request, Tool, ToolResult};

pub struct FindUser;

impl Tool for FindUser {
    type Input = FindUserInput;
    type Output = User;

    const NAME: &'static str = "find_user";
    const DESCRIPTION: &'static str = "Find a user by their ID.";

    async fn handle(&self, input: FindUserInput, request: &Request) -> ToolResult<User> {
        request.resolve::<UserService>().await?.find(input.id).await
    }
}
```

`read_only`, `destructive`, `idempotent`, and `open_world` are hints for the client, not security. Authorize calls in middleware or in the tool.

## Resources

A resource is context a model can read at a fixed URI:

```rust
use laravel_mcp::resource;

pub async fn guidelines() -> laravel::Result<String> {
    Ok(std::fs::read_to_string("docs/guidelines.md")?)
}

mcp.server("engineering").resource(
    resource("engineering://guidelines", "guidelines", guidelines).mime_type("text/markdown"),
);
```

Implement `Resource` for a resource with its own struct.

## Prompts

A prompt is a message template a client offers its user. Clients send prompt arguments as strings:

```rust
use laravel_mcp::{Message, Prompt, Request};

#[derive(Deserialize, JsonSchema)]
pub struct ReviewCodeArguments {
    /// The code to review.
    pub code: String,
}

pub struct ReviewCode;

impl Prompt for ReviewCode {
    type Arguments = ReviewCodeArguments;

    const NAME: &'static str = "review_code";
    const DESCRIPTION: &'static str = "Review code against our conventions.";

    async fn handle(&self, arguments: ReviewCodeArguments, _: &Request) -> laravel::Result<Vec<Message>> {
        Ok(vec![Message::user(format!("Review this code:\n\n{}", arguments.code))])
    }
}
```

`prompt(name, function)` builds one from an async function that returns a `String`, a `Message`, or a `Vec<Message>`.

## Errors

A failed tool call is a result the model reads, so it can correct its arguments or tell the user:

- A `4xx` error, such as `laravel::abort_with(404, "No user has that ID.")`, shows its message.
- A validation error lists each field's messages.
- Arguments that don't decode show the reason.
- Any other error is reported through the application's error handler, and the model reads `Server Error` unless `APP_DEBUG` is on.

Resources, prompts, and requests that middleware refuse fail with a protocol error instead.

## Middleware

MCP middleware run for every transport, including stdio, which has no HTTP request:

```rust
use laravel_mcp::{Middleware, Next, Request, Response};

pub struct Authenticate;

impl Middleware for Authenticate {
    async fn handle(&self, mut request: Request, next: Next) -> laravel::Result<Response> {
        let user = match request.bearer_token() {
            Some(token) => User::for_token(token).await?,
            None => None,
        };
        let Some(user) = user else {
            return Err(laravel::abort_with(401, "Send a valid token."));
        };
        request.set_principal(user);

        next.run(request).await
    }
}
```

Tools read the principal with `request.principal::<User>()`. `request.method()` tells middleware which operation and tool a request targets, and the `Response` from `next` tells them whether a tool call failed.

Laravel's HTTP middleware, such as a request guard or rate limit, can also run on a server's HTTP route:

```rust
mcp.server("administration")
    .http("/mcp/administration")
    .http_middleware(Authenticate::via::<ApiTokens>());
```

## Transports

### Local agents over stdio

```shell
./target/release/app mcp:start engineering
```

```json
{
    "mcpServers": {
        "engineering": {
            "command": "/usr/local/bin/app",
            "args": ["mcp:start", "engineering"]
        }
    }
}
```

Standard output carries MCP messages, so `mcp:start` refuses to run when the `stdout` log channel is on. Log to `stderr`, the default, or `daily`.

### Remote agents over HTTP

`http(path)` serves a server over Streamable HTTP. The route runs no middleware group, so it has no session or CSRF check. Requests are stateless and answered with JSON, so any instance of the application can answer any request, behind a load balancer or on AWS Lambda, without sticky sessions. Each request runs in the context of its HTTP request.

Stateless serving means a tool can't ask the client for input mid-call, such as sampling or elicitation.

## Commands

| Command | Does |
| --- | --- |
| `mcp:start <server>` | Serves a server over stdio. |
| `mcp:list` | Lists the servers. |
| `mcp:tools <server>` | Lists a server's tools and their hints. |
| `mcp:call <server> <tool> --input='{..}'` | Calls a tool through its middleware and prints the result. |
| `mcp:inspect <server>` | Opens the server in the MCP Inspector, through `npx`. |
| `make:mcp-tool`, `make:mcp-resource`, `make:mcp-prompt`, `make:mcp-middleware` | Write a stub. `make:mcp-tool users/FindUser` writes `src/users/mcp/tools/find_user.rs`. |

## Testing

Tests call servers in the test's process, through their middleware:

```rust
use laravel_mcp::testing::InteractsWithMcp;
use serde_json::json;

#[laravel::test]
async fn admins_can_find_users(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.mcp("administration")
        .acting_as(admin)
        .call_tool("find_user", json!({ "id": user.id }))
        .await
        .assert_success()
        .assert_json_path("name", &user.name);

    Ok(())
}
```

`acting_as` sets the principal as if middleware had authenticated the request, and `with_header` sends headers that middleware check. `assert_error`, `assert_see`, and `assert_invalid("field")` check failures. `try_call_tool` returns the error of a request that middleware refuse. `tools`, `read_resource`, and `get_prompt` cover the other operations.
