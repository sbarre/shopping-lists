use laravel::auth::Authenticate;
use laravel_mcp::{Mcp, tool};

use crate::http::middleware::ApiKeys;
use crate::mcp::{KeyHolder, account};

pub fn register(mcp: &mut Mcp) {
    mcp.server("lists")
        .title("Shopping Lists")
        .middleware(KeyHolder)
        .tool(
            tool("whoami", account::whoami)
                .description("Who you are acting as: the API key's user.")
                .read_only(),
        )
        .tool(
            tool("list_users", account::list_users)
                .description("Everyone in the household, as { id, name }, for restricting a list.")
                .read_only(),
        )
        .http("/api/mcp")
        .http_middleware(Authenticate::via::<ApiKeys>());
}
