use laravel::auth::Authenticate;
use laravel_mcp::{Mcp, tool};

use crate::http::middleware::ApiKeys;
use crate::mcp::{KeyHolder, account, items, lists};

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
        .tool(
            tool("list_items", items::list_items)
                .description(
                    "A list's items, alphabetically. store and group filters also return items with no store or \
                     group, which can be bought anywhere.",
                )
                .read_only(),
        )
        .tool(tool("add_item", items::add_item).description(
            "Put an item on a list by name. The name is matched in the household catalogue ignoring case, so it \
             never makes a duplicate. An item already on the list is marked to buy again. groups and stores only \
             apply to a new item.",
        ))
        .tool(tool("add_items", items::add_items).description(
            "Put several items on a list in one call, each exactly as add_item does, in order. If any item is \
             invalid, nothing is added.",
        ))
        .tool(tool("update_item", items::update_item).description(
            "Change an item on a list. quantity, purchased and notes are this list's own; name, groups and stores \
             belong to the item and change it on every list. purchased: true marks it bought; notes: null clears \
             the notes.",
        ))
        .tool(
            tool("remove_item", items::remove_item)
                .description("Take an item off a list. It stays in the catalogue and can be added again.")
                .destructive(),
        )
        .http("/api/mcp")
        .http_middleware(Authenticate::via::<ApiKeys>());
}
