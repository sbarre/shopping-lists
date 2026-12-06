use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::PathBuf;

use laravel::Application;
use laravel::config::logging::Destination;
use laravel::console::{Commands, Console, clap};
use laravel::container::Inject;
use laravel::str::Str as _;
use serde_json::{Map, Value};

use crate::server::Outcome;
use crate::{Method, Request, Servers, Transport};

pub(crate) fn register(commands: &mut Commands) {
    commands
        .add::<Start>()
        .add::<List>()
        .add::<Tools>()
        .add::<Call>()
        .add::<Inspect>()
        .add::<MakeTool>()
        .add::<MakeResource>()
        .add::<MakePrompt>()
        .add::<MakeMiddleware>();
}

/// Serve an MCP server over standard input and output, for a client that starts the application.
#[derive(clap::Parser)]
#[command(name = "mcp:start")]
struct Start {
    /// The server to serve.
    server: String,
}

#[laravel::console::command(long_running)]
impl Start {
    async fn handle(self, app: &Application, servers: Inject<Servers>) -> laravel::Result<()> {
        // Standard output carries the protocol's messages, so a log line there would corrupt them.
        if app
            .config()
            .logging
            .channels
            .iter()
            .any(|channel| matches!(channel.destination, Destination::Stdout))
        {
            return Err(laravel::Error::msg(
                "`mcp:start` writes MCP messages to standard output, so the `stdout` log channel can't be used with \
                 it: log to `stderr` or `daily` instead",
            ));
        }

        let server = servers.find(&self.server)?;
        crate::protocol::serve(std::sync::Arc::clone(server), app.clone(), rmcp::transport::stdio()).await
    }
}

/// List the application's MCP servers.
#[derive(clap::Parser)]
#[command(name = "mcp:list")]
struct List;

#[laravel::console::command]
impl List {
    async fn handle(self, servers: Inject<Servers>, console: &mut Console) {
        if servers.names().next().is_none() {
            console.warn("The application defines no MCP servers.");
            return;
        }

        console.table(
            ["Server", "Title", "Version", "Tools", "Resources", "Prompts", "HTTP"],
            servers.iter().map(|server| {
                let (tools, resources, prompts) = server.counts();
                [
                    server.name().to_owned(),
                    server.title_or_name().to_owned(),
                    server.version_number().to_owned(),
                    tools.to_string(),
                    resources.to_string(),
                    prompts.to_string(),
                    server.http_path().unwrap_or("").to_owned(),
                ]
            }),
        );
    }
}

/// List the tools of an MCP server.
#[derive(clap::Parser)]
#[command(name = "mcp:tools")]
struct Tools {
    /// The server whose tools to list.
    server: String,
}

#[laravel::console::command]
impl Tools {
    async fn handle(self, servers: Inject<Servers>, console: &mut Console) -> laravel::Result<()> {
        let server = servers.find(&self.server)?;
        console.table(
            ["Tool", "Description", "Hints"],
            server.tool_definitions().map(|tool| {
                let hints = tool.annotations.as_ref().map_or_else(Vec::new, |annotations| {
                    [
                        (annotations.read_only_hint, "read-only"),
                        (annotations.destructive_hint, "destructive"),
                        (annotations.idempotent_hint, "idempotent"),
                        (annotations.open_world_hint, "open-world"),
                    ]
                    .into_iter()
                    .filter_map(|(hint, name)| (hint == Some(true)).then_some(name))
                    .collect()
                });
                [
                    tool.name.to_string(),
                    tool.description.as_deref().unwrap_or("").to_owned(),
                    hints.join(", "),
                ]
            }),
        );
        Ok(())
    }
}

/// Call a tool of an MCP server and print its result, without an MCP client.
#[derive(clap::Parser)]
#[command(name = "mcp:call")]
struct Call {
    /// The server that has the tool.
    server: String,
    /// The tool to call.
    tool: String,
    /// The tool's arguments, as a JSON object.
    #[arg(long, value_name = "JSON", default_value = "{}")]
    input: String,
}

#[laravel::console::command]
impl Call {
    async fn handle(self, servers: Inject<Servers>, console: &mut Console) -> laravel::Result<u8> {
        let arguments: Map<String, Value> = serde_json::from_str(&self.input)
            .map_err(|error| laravel::Error::msg(format!("`--input` must be a JSON object: {error}")))?;
        let server = servers.find(&self.server)?;
        let mut request = Request::new(server.shared_name(), Method::CallTool(self.tool), Transport::Local);
        request.arguments = arguments;

        let Outcome::Tool(result) = server.handle(request).await?.0 else {
            return Err(laravel::Error::msg(
                "the server answered the tool call with another kind of response",
            ));
        };
        let printed = result.structured_content.clone().unwrap_or_else(|| {
            Value::String(
                result
                    .content
                    .iter()
                    .filter_map(|content| content.as_text().map(|text| text.text.as_str()))
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
        });
        match printed {
            Value::String(text) => console.line(text),
            other => console.line(serde_json::to_string_pretty(&other).unwrap_or_default()),
        }

        if result.is_error == Some(true) {
            console.error("The tool failed.");
            return Ok(1);
        }
        Ok(0)
    }
}

/// Open an MCP server in the MCP Inspector, which runs through `npx`.
#[derive(clap::Parser)]
#[command(name = "mcp:inspect")]
struct Inspect {
    /// The server to inspect.
    server: String,
}

#[laravel::console::command(long_running)]
impl Inspect {
    async fn handle(self, servers: Inject<Servers>, console: &mut Console) -> laravel::Result<u8> {
        servers.find(&self.server)?;
        let binary = std::env::current_exe()
            .map_err(|error| laravel::Error::msg(format!("the application's binary can't be found: {error}")))?;
        console.info(format!(
            "Starting the MCP Inspector for `{}`. It starts `{} mcp:start {}`.",
            self.server,
            binary.display(),
            self.server
        ));

        let status = tokio::process::Command::new("npx")
            .args(["--yes", "@modelcontextprotocol/inspector"])
            .arg(&binary)
            .args(["mcp:start", &self.server])
            .status()
            .await
            .map_err(|error| laravel::Error::msg(format!("`npx` couldn't start the MCP Inspector: {error}")))?;

        Ok(u8::try_from(status.code().unwrap_or(1)).unwrap_or(1))
    }
}

/// Create an MCP tool.
#[derive(clap::Parser)]
#[command(name = "make:mcp-tool")]
struct MakeTool {
    /// The tool's name, such as `FindUser`, or `users/FindUser` to put it in the `users` module.
    name: String,
}

#[laravel::console::command]
impl MakeTool {
    async fn handle(self, console: &mut Console) -> laravel::Result<()> {
        make(console, Stub::Tool, &self.name)
    }
}

/// Create an MCP resource.
#[derive(clap::Parser)]
#[command(name = "make:mcp-resource")]
struct MakeResource {
    /// The resource's name, such as `Guidelines`, or `engineering/Guidelines` to put it in the
    /// `engineering` module.
    name: String,
}

#[laravel::console::command]
impl MakeResource {
    async fn handle(self, console: &mut Console) -> laravel::Result<()> {
        make(console, Stub::Resource, &self.name)
    }
}

/// Create an MCP prompt.
#[derive(clap::Parser)]
#[command(name = "make:mcp-prompt")]
struct MakePrompt {
    /// The prompt's name, such as `ReviewCode`, or `engineering/ReviewCode` to put it in the
    /// `engineering` module.
    name: String,
}

#[laravel::console::command]
impl MakePrompt {
    async fn handle(self, console: &mut Console) -> laravel::Result<()> {
        make(console, Stub::Prompt, &self.name)
    }
}

/// Create MCP middleware.
#[derive(clap::Parser)]
#[command(name = "make:mcp-middleware")]
struct MakeMiddleware {
    /// The middleware's name, such as `Authenticate`.
    name: String,
}

#[laravel::console::command]
impl MakeMiddleware {
    async fn handle(self, console: &mut Console) -> laravel::Result<()> {
        make(console, Stub::Middleware, &self.name)
    }
}

#[derive(Clone, Copy)]
enum Stub {
    Tool,
    Resource,
    Prompt,
    Middleware,
}

impl Stub {
    fn directory(self) -> &'static str {
        match self {
            Self::Tool => "tools",
            Self::Resource => "resources",
            Self::Prompt => "prompts",
            Self::Middleware => "middleware",
        }
    }

    fn contents(self, studly: &str, snake: &str) -> String {
        let template = match self {
            Self::Tool => include_str!("stubs/tool.rs.stub"),
            Self::Resource => include_str!("stubs/resource.rs.stub"),
            Self::Prompt => include_str!("stubs/prompt.rs.stub"),
            Self::Middleware => include_str!("stubs/middleware.rs.stub"),
        };

        template.replace("{{ Name }}", studly).replace("{{ name }}", snake)
    }
}

/// Write the stub for `name`, such as `FindUser` to `src/mcp/tools/find_user.rs`, or
/// `users/FindUser` to `src/users/mcp/tools/find_user.rs`.
fn make(console: &mut Console, stub: Stub, name: &str) -> laravel::Result<()> {
    let (domain, name) = match name.rsplit_once('/') {
        Some((domain, name)) => (Some(domain), name),
        None => (None, name),
    };
    let studly = name.studly();
    let snake = name.snake();
    let module_name = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !module_name(&snake)
        || !domain.is_none_or(|domain| domain.split('/').map(str::snake).all(|part| module_name(&part)))
    {
        return Err(laravel::Error::msg(format!(
            "`{name}` isn't a valid name: use letters and digits, such as `FindUser` or `users/FindUser`"
        )));
    }

    let mut path = PathBuf::from("src");
    for part in domain.into_iter().flat_map(|domain| domain.split('/')) {
        path.push(part.snake());
    }
    path.push("mcp");
    path.push(stub.directory());
    path.push(format!("{snake}.rs"));

    let file = laravel::config().app.base_path.join(&path);
    let write = || {
        fs::create_dir_all(file.parent().expect("the path has a directory"))?;
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&file)?
            .write_all(stub.contents(&studly, &snake).as_bytes())
    };
    write().map_err(|error| laravel::Error::msg(format!("failed to write `{}`: {error}", path.display())))?;

    console.success(format!("Created `{}`.", path.display()));
    console.info(format!(
        "Declare it with `pub mod {snake};` in its parent module, then add `{studly}` to a server in `src/routes/mcp.rs`."
    ));
    Ok(())
}
