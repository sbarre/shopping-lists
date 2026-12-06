use laravel::auth::Authenticate;
use laravel_mcp::{Mcp, tool};

use crate::http::middleware::ApiKeys;
use crate::mcp::{KeyHolder, account, lists};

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
        .tool(
            tool("list_lists", lists::list_lists)
                .description("The lists you can see, newest first, with their item counts.")
                .read_only(),
        )
        .tool(
            tool("get_list", lists::get_list)
                .description("A list with its items.")
                .read_only(),
        )
        .tool(tool("create_list", lists::create_list).description(
            "Create a list. Lists are shared with everyone unless shared is false; then only you and visible_to \
             (user ids) see it. groups and stores (ids) are the ones the list offers for tagging and filtering.",
        ))
        .tool(
            tool("update_list", lists::update_list)
                .description("Change a list. visible_to, groups and stores replace the current sets; [] clears them."),
        )
        .tool(
            tool("delete_list", lists::delete_list)
                .description("Delete a list and its entries. Its items stay in the catalogue.")
                .destructive(),
        )
        .http("/api/mcp")
        .http_middleware(Authenticate::via::<ApiKeys>());
}
