use laravel::auth::Authenticate;
use laravel_mcp::{Mcp, tool};

use crate::http::middleware::ApiKeys;
use crate::mcp::{KeyHolder, account, catalogue, items, lists, recipes, tags};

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
                     group, which can be bought anywhere. recipe keeps only that recipe's items.",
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
        .tool(
            tool("search_items", catalogue::search_items)
                .description(
                    "Search the household catalogue by name: a case-insensitive substring. store and group filters \
                     also return items with no store or group.",
                )
                .read_only(),
        )
        .tool(
            tool("get_item_history", catalogue::get_item_history)
                .description("An item's changes on the lists you can see, newest first, with who made them.")
                .read_only(),
        )
        .tool(
            tool("get_activity", catalogue::get_activity)
                .description(
                    "Recent changes across the lists you can see, newest first, 100 at a time; pass before (an \
                     event id) for older ones.",
                )
                .read_only(),
        )
        .tool(
            tool("list_groups", tags::list_groups)
                .description("Every group (a category such as an aisle), alphabetically.")
                .read_only(),
        )
        .tool(tool("create_group", tags::create_group).description("Create a group. Names are unique."))
        .tool(tool("rename_group", tags::rename_group).description("Rename a group."))
        .tool(
            tool("delete_group", tags::delete_group)
                .description("Delete a group. Items and lists keep existing and only lose it.")
                .destructive(),
        )
        .tool(
            tool("list_stores", tags::list_stores)
                .description("Every store, alphabetically.")
                .read_only(),
        )
        .tool(tool("create_store", tags::create_store).description("Create a store. Names are unique."))
        .tool(tool("rename_store", tags::rename_store).description("Rename a store."))
        .tool(
            tool("delete_store", tags::delete_store)
                .description("Delete a store. Items and lists keep existing and only lose it.")
                .destructive(),
        )
        .tool(
            tool("list_recipes", recipes::list_recipes)
                .description("The recipes you can see, alphabetically, with their list and how many items they have.")
                .read_only(),
        )
        .tool(
            tool("get_recipe", recipes::get_recipe)
                .description("A recipe with its list and items.")
                .read_only(),
        )
        .tool(tool("create_recipe", recipes::create_recipe).description(
            "A named set of items bought together, on one list. items are names, matched in the catalogue like \
             add_item; new ones go on the list already bought.",
        ))
        .tool(
            tool("update_recipe", recipes::update_recipe)
                .description("Replace a recipe's name, description, list, and items."),
        )
        .tool(
            tool("delete_recipe", recipes::delete_recipe)
                .description("Delete a recipe. Its items stay on the list and in the catalogue.")
                .destructive(),
        )
        .tool(
            tool("add_recipe_to_list", recipes::add_recipe_to_list)
                .description("Mark all the recipe's items to buy on its list."),
        )
        .tool(
            tool("mark_recipe_bought", recipes::mark_recipe_bought)
                .description("Mark the recipe's items bought on its list; nothing is taken off."),
        )
        .http("/api/mcp")
        .http_middleware(Authenticate::via::<ApiKeys>());
}
