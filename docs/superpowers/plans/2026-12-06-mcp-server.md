# MCP Server Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Serve the app's API to a user's agent as an MCP server at `POST /api/mcp`, authenticated by the user's API key, with the 30 tools in the spec.

**Architecture:** The vendored `laravel-rust-mcp` package (on `rmcp`) mounts one stateless MCP server, `lists`, at `/api/mcp` behind the existing `ApiKeys` request guard. Each tool decodes its arguments into the API handler's own input type (plus the path ids), validates them with `Validate::validate()`, loads the records the ids name, and calls the existing handler function. Tools never re-implement handler logic.

**Tech Stack:** Rust, Laravel for Rust 0.1.4, `laravel-rust-mcp` 0.1.3 (vendored), `rmcp` 3.12, `schemars` 1; React + Vitest for the Settings change.

**Spec:** `intent/mcp_server.md` (also `intent/models.md` for the API key, `intent/ui.md` screen 7 for Settings).

**Prerequisite:** the API-key change (the `api_key` column and migration, `src/http/middleware/api_keys.rs`, the Settings key section) is committed before Task 1. It's uncommitted at the time of writing.

**Branch:** `mcp-server`, in the main working folder (no worktree).

## Global Constraints

- Endpoint `/api/mcp`. Server name `lists`, title `Shopping Lists`, version left at the package default `1.0.0`.
- Every missing **or invisible** list, item, recipe, group, or store → tool error with text exactly `Not Found`. Look records up with `Model::find(id).await?.ok_or_else(not_found)?`, never `find_or_fail`, whose message names the model and the id.
- Array results are wrapped in an object: `{ "lists": [...] }`, `{ "items": [...] }`, `{ "events": [...] }`, `{ "users": [...] }`, `{ "groups": [...] }`, `{ "stores": [...] }`, `{ "recipes": [...] }`. A handler answering `NoContent` → the tool returns `{ "ok": true }`. Every tool's output type is `serde_json::Value`.
- A tool's arguments are its API input type's fields plus path ids named `list`, `item`, `recipe`, `group`, `store` (`i64`). Use a small args struct with the ids and `#[serde(flatten)] input: <ApiType>`.
- API input types get `#[derive(schemars::JsonSchema)]`. Field hints: `Sometimes<T>` → `#[schemars(with = "Option<T>")]`. `Decimal` and `Option<Decimal>`, and `Sometimes<Decimal>` → `#[schemars(with = "Option<f64>")]`.
- Validate decoded input with `laravel::validation::Validate::validate()`. No rule that reads the HTTP request may remain on an input a tool uses. That rules out `ignore = route(..)` (Task 5 removes the two that exist).
- `readOnlyHint` exactly on: `whoami`, `list_users`, `list_lists`, `get_list`, `list_items`, `search_items`, `get_item_history`, `get_activity`, `list_groups`, `list_stores`, `list_recipes`, `get_recipe`. `destructiveHint` exactly on: `delete_list`, `remove_item`, `delete_group`, `delete_store`, `delete_recipe`.
- `whoami` returns `{ id, name, email }`, never `api_key`.
- Tool tests cover the glue (argument mapping, id lookup, result shape, errors). The handlers' behavior is already covered by the HTTP tests.
- In HTTP tests against `/api/mcp`, call `.json(..)` **before** `.header("accept", "application/json, text/event-stream")`, because `.json` resets `Accept`. Without both types the endpoint answers `406`.
- `cargo clippy --all-targets` and `cargo fmt` clean; `npm run check` and `npm run types:check` clean.
- Triple helix: if a task has to depart from `intent/mcp_server.md`, update the intent in the same commit.

## Review Focus

1. `update_item` / `remove_item` naming an item that exists but isn't on that list → `Not Found`, never `Server Error` (the HTTP route got this from `scope_bindings`). Pinned in Task 3.
2. Flattened `Sometimes` fields keep "absent" apart from `null`: `update_item` with `notes: null` clears notes, and without `notes` keeps them. Pinned in Task 3.
3. Renaming a group or store to its own name succeeds over MCP, where the request-reading `ignore = route(..)` rule can't run. Pinned in Task 5.
4. `add_items` whose second item has a whitespace-only name adds nothing at all. Pinned in Task 4.
5. A missing id and an invisible id give byte-identical `Not Found`. Pinned in Task 2. (Also: a session cookie alone can't use `/api/mcp`, pinned in Task 1.)

---

### Task 1: MCP server foundation, authentication, and account tools

**Files:**
- Create: `vendor/laravel-rust-mcp/` (crate copy)
- Modify: `Cargo.toml`
- Modify: `src/app.rs` (register the provider)
- Modify: `src/http/middleware/mod.rs` (export `ApiKeys`)
- Modify: `src/lib.rs` (`pub mod mcp;`)
- Modify: `src/routes/mod.rs` (`pub mod mcp;`)
- Create: `src/routes/mcp.rs`
- Create: `src/mcp/mod.rs`
- Create: `src/mcp/account.rs`
- Modify: `AGENTS.md` (Project Layout)
- Test: `tests/mcp.rs`

**Interfaces:**
- Produces, in `src/mcp/mod.rs`:
  - `pub struct KeyHolder;`, which implements `laravel_mcp::Middleware`.
  - `pub fn caller(request: &laravel_mcp::Request) -> laravel::Result<Authenticated<User>>`, which takes the principal `User`. It never fails after `KeyHolder`.
  - `pub fn not_found() -> laravel::Error`, which is `laravel::abort_with(404, "Not Found")`.
- Produces, in `src/routes/mcp.rs`: `pub fn register(mcp: &mut laravel_mcp::Mcp)`. Later tasks add `.tool(..)` lines to it.
- Produces, in `src/mcp/account.rs`:
  - `pub async fn whoami(request: Request) -> ToolResult<Value>`
  - `pub async fn list_users(request: Request) -> ToolResult<Value>`
- Consumes: `crate::http::middleware::ApiKeys` (the existing `RequestGuard`), `users::index`.

- [ ] **Step 1: Vendor the package**

```bash
mkdir -p vendor
curl -sL https://crates.io/api/v1/crates/laravel-rust-mcp/0.1.3/download | tar xz -C vendor
mv vendor/laravel-rust-mcp-0.1.3 vendor/laravel-rust-mcp
rm -f vendor/laravel-rust-mcp/{Cargo.lock,Cargo.toml.orig,.cargo_vcs_info.json}
```

In `vendor/laravel-rust-mcp/Cargo.toml`, under `[dependencies.laravel-rust]`, change `version = "=0.1.3"` to `version = "0.1.4"`. Change nothing else.

- [ ] **Step 2: Add the dependencies**

In `Cargo.toml` `[dependencies]`: `laravel-rust-mcp = "0.1.3"` and `schemars = "1"`. Then add:

```toml
[patch.crates-io]
# shortcut: laravel-rust-mcp 0.1.3 requires laravel-rust =0.1.3; this copy only relaxes that to 0.1.4. Delete it and this patch once a release accepts the app's laravel-rust.
laravel-rust-mcp = { path = "vendor/laravel-rust-mcp" }
```

Run: `cargo build`. Expected: builds. `cargo tree -i laravel-rust` shows one `laravel-rust v0.1.4`.

- [ ] **Step 3: Write the failing tests** in `tests/mcp.rs`

```rust
const ACCEPT: &str = "application/json, text/event-stream";
fn rpc(method: &str, params: Value) -> Value { json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }) }

#[laravel::test] async fn requests_without_a_valid_api_key_are_refused(app)
// POST /api/mcp tools/list: no Authorization → assert_unauthorized();
// .token("not-a-key") → assert_unauthorized();
// with_cookies_from(a successful POST /api/login) and no token → assert_unauthorized()

#[laravel::test] async fn older_clients_initialize(app)
// initialize { protocolVersion: "2025-06-18", capabilities: {}, clientInfo } with the key →
// result.protocolVersion == "2025-06-18", result.serverInfo.name == "lists",
// result.serverInfo.title == "Shopping Lists", result.capabilities == { "tools": {} }

#[laravel::test] async fn current_clients_discover_the_server(app)
// server/discover with params._meta {"io.modelcontextprotocol/protocolVersion": "2026-07-28",
// ".../clientCapabilities": {}, ".../clientInfo": {..}} and headers mcp-protocol-version: 2026-07-28,
// mcp-method: server/discover → result.supportedVersions contains "2024-11-05" and "2026-07-28";
// result._meta["io.modelcontextprotocol/serverInfo"].name == "lists"

#[laravel::test] async fn the_endpoint_is_stateless_json(app)
// GET and DELETE /api/mcp with the key → assert_status(405)
// notification {"jsonrpc":"2.0","method":"notifications/initialized"} → assert_status(202), empty body
// ping → result == {}
// tools/list with header("accept", "application/json") only → assert_status(406)
// tools/call name "nope" → error.code == -32602; method "nope/nope" → error.code == -32601

#[laravel::test] async fn console_calls_without_a_key_are_refused(app)
// app.command("mcp:call lists whoami") → exits non-zero, output mentions "Send your API key."

#[laravel::test] async fn whoami_never_reveals_the_api_key(app)
// app.mcp("lists").acting_as(user.clone()).call_tool("whoami", json!({}))
//   .assert_success().assert_json_path("id", user.id).assert_json_path("email", &user.email)
//   .assert_dont_see(&user.api_key)

#[laravel::test] async fn list_users_wraps_the_directory(app)
// two users → call_tool("list_users") json()["users"] has 2 entries, each with only "id" and "name"
```

- [ ] **Step 4: Run them to verify they fail**

Run: `cargo test --test mcp`. Expected: FAIL, because `/api/mcp` doesn't exist (404s) and `app.mcp` has no server `lists`.

- [ ] **Step 5: Implement the server**

`src/routes/mcp.rs`:

```rust
pub fn register(mcp: &mut Mcp) {
    mcp.server("lists")
        .title("Shopping Lists")
        .middleware(KeyHolder)
        .tool(tool("whoami", account::whoami).description("Who you are acting as: the API key's user.").read_only())
        .tool(tool("list_users", account::list_users).description("Everyone in the household, as { id, name }, for restricting a list.").read_only())
        .http("/api/mcp")
        .http_middleware(Authenticate::via::<ApiKeys>());
}
```

- In `src/app.rs`, add `.with_providers(|providers| { providers.add(laravel_mcp::McpServiceProvider::new(routes::mcp::register)); })` to `configure()`.
- Export `ApiKeys` from `src/http/middleware/mod.rs`.
- `KeyHolder::handle`: if `request.principal::<User>()` is `None`, look up `User::first_where(User::api_key.eq(key))` from `request.bearer_token()` and `set_principal` it. With no key or an unknown one, return `Err(laravel::abort_with(401, "Send your API key."))`. Add the comment `// shortcut: looks the key up a second time after the HTTP guard, because the MCP request doesn't carry the guard's user; fine at household scale.`
- `whoami` returns `json!({ "id", "name", "email" })` from `caller(&request)?.0`.
- `list_users` returns `json!({ "users": users::index(caller(&request)?).await?.0 })`.
- In `AGENTS.md` Project Layout, add `src/mcp/` ("MCP tools, by resource, called by `src/routes/mcp.rs`") and `vendor/laravel-rust-mcp/` ("patched copy of the MCP package; see the `[patch]` note in `Cargo.toml`").

- [ ] **Step 6: Run the tests to verify they pass**

Run: `cargo test --test mcp`. Expected: 7 passed. Then run `cargo test`, which must stay all green.

- [ ] **Step 7: Commit**

```bash
git add vendor Cargo.toml Cargo.lock src/app.rs src/lib.rs src/routes src/mcp src/http/middleware/mod.rs AGENTS.md tests/mcp.rs
git commit -m "Serve an MCP server at /api/mcp, authenticated by API key"
```

---

### Task 2: List tools

**Files:**
- Modify: `src/http/handlers/lists.rs` (derive `JsonSchema` on `NewList`, `UpdateList`)
- Create: `src/mcp/lists.rs`
- Modify: `src/routes/mcp.rs`
- Test: `tests/mcp_lists.rs`

**Interfaces:**
- Consumes: `caller`, `not_found` (Task 1); `lists::{index, show, store, update, destroy}`.
- Produces: `list_lists`, `get_list`, `create_list`, `update_list`, `delete_list` in `src/mcp/lists.rs`, each `async fn(request: Request, ..) -> ToolResult<Value>`. Args structs: `ListId { list: i64 }` and `UpdateListArgs { list: i64, #[serde(flatten)] input: UpdateList }`. `create_list` takes `Validated<NewList>`.

- [ ] **Step 1: Write the failing tests**

```rust
#[laravel::test] async fn list_tools_mirror_the_lists_api(app)
// owner creates "Weekly" with create_list {name:"Weekly"} → assert_json_path("created_by", owner.id), ("shared", true)
// update_list {list, name:"Groceries"} → ("name","Groceries"), ("shared", true) unchanged
// list_lists → json()["lists"][0]["name"] == "Groceries"
// get_list {list} → ("items", json!([]))
// create_list {name:"X", shared:true, visible_to:[other.id]} → assert_invalid("visible_to")
// delete_list {list} → assert_json_path("ok", true); List::find(id) is None

#[laravel::test] async fn missing_and_invisible_lists_are_alike(app)
// a restricted list of another user; get_list on it and on 999999 → both assert_error(),
// and their .text() are equal and == "Not Found"; update_list and delete_list on the invisible one also "Not Found"
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test --test mcp_lists`. Expected: FAIL with "The tool `create_list` doesn't exist."

- [ ] **Step 3: Implement**

Derive `JsonSchema` on `NewList` and `UpdateList`, with the `Sometimes` hints from Global Constraints. Each tool loads `List::find(id)…ok_or_else(not_found)?` and calls the handler (`lists::store` returns `Created(list)`, so unwrap `.0`).

Register the tools with these descriptions:
- `list_lists`: "The lists you can see, newest first, with their item counts."
- `get_list`: "A list with its items."
- `create_list`: "Create a list. Lists are shared with everyone unless shared is false; then only you and visible_to (user ids) see it. groups and stores (ids) are the ones the list offers for tagging and filtering."
- `update_list`: "Change a list. visible_to, groups and stores replace the current sets; [] clears them."
- `delete_list`: "Delete a list and its entries. Its items stay in the catalogue." (`.destructive()`)

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test --test mcp_lists && cargo test --test lists`. Expected: PASS.

- [ ] **Step 5: Commit**: `git commit -m "Add MCP list tools"` (the files above).

---

### Task 3: Item tools

**Files:**
- Modify: `src/http/handlers/items.rs`
- Create: `src/mcp/items.rs`
- Modify: `src/routes/mcp.rs`
- Test: `tests/mcp_lists.rs`

**Interfaces:**
- Produces, in `items.rs`: `pub async fn put_on_list(user: &User, list: &List, input: &NewItem) -> laravel::Result<(Entry, bool)>`. It is everything `store` does today: the visibility check, the trim and blank check, find or create, attach or mark to buy, and the audit. The bool is `true` when the item wasn't on the list before. `store` becomes `put_on_list` plus `Created(entry)` / `Json(entry)` by that bool, and its HTTP behavior is unchanged.
- Produces, in `src/mcp/items.rs`: `list_items`, `add_item`, `update_item`, `remove_item`. Args structs:
  - `ListItemsArgs { list, #[serde(flatten)] filters: ItemFilters }`
  - `AddItemArgs { list, #[serde(flatten)] input: NewItem }`
  - `UpdateItemArgs { list, item, #[serde(flatten)] input: UpdateItem }`
  - `ItemOnList { list, item }`
- Consumes: `items::{index, update, destroy}`, plus `Query(filters)` for `index`.

- [ ] **Step 1: Write the failing tests**

```rust
#[laravel::test] async fn add_item_adds_by_name_and_audits(app)
// add_item {list, name:" Milk ", quantity:2} → ("name","Milk"), ("quantity","2"), ("purchased", false)
// add_item {list, name:"milk"} → ("id", same id); GET /api/lists/{list}/items has 1 entry
// ItemEvent for that item: action "created", actor_id == user.id, list_id == list.id

#[laravel::test] async fn list_items_filters_like_the_api(app)
// Milk tagged with store A, Bread untagged, Eggs tagged with store B, all offered by the list
// list_items {list, store:A} → names ["Bread","Milk"] under "items"
// list_items {list, store: 999999} → assert_invalid("store")

#[laravel::test] async fn update_item_changes_only_what_it_names(app)
// set notes "blue one" via update_item; update_item {list,item,purchased:true} → ("purchased",true), ("notes","blue one")
// update_item {list,item,notes:null} → ("notes", Value::Null)
// update_item {list,item,quantity:0} → assert_invalid("quantity")
// add_item {list:"x", name:"Milk"} → assert_error(), text starts with "The arguments are invalid"

#[laravel::test] async fn an_item_off_the_list_is_not_found(app)
// Milk on list A only; update_item and remove_item {list:B, item:milk} → assert_error(), text == "Not Found"

#[laravel::test] async fn remove_item_keeps_the_catalogue_item(app)
// remove_item → ("ok", true); list has 0 entries; Item::find(id) is Some
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test --test mcp_lists`. Expected: the new tests FAIL (unknown tools).

- [ ] **Step 3: Implement**

Extract `put_on_list`. Derive `JsonSchema` on `NewItem`, `UpdateItem` and `ItemFilters`. Validate the flattened input, load `List` and `Item` by id, and call the handler. `update`/`destroy` already answer `404` when the item isn't on the list (through `entry()`), so no extra check is needed.

Descriptions:
- `list_items`: "A list's items, alphabetically. store and group filters also return items with no store or group, which can be bought anywhere."
- `add_item`: "Put an item on a list by name. The name is matched in the household catalogue ignoring case, so it never makes a duplicate. An item already on the list is marked to buy again. groups and stores only apply to a new item."
- `update_item`: "Change an item on a list. quantity, purchased and notes are this list's own; name, groups and stores belong to the item and change it on every list. purchased: true marks it bought; notes: null clears the notes."
- `remove_item`: "Take an item off a list. It stays in the catalogue and can be added again." (`.destructive()`)

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test --test mcp_lists && cargo test --test items`. Expected: PASS.

- [ ] **Step 5: Commit**: `git commit -m "Add MCP item tools"`.

---

### Task 4: `add_items`

**Files:**
- Modify: `src/mcp/items.rs`
- Modify: `src/routes/mcp.rs`
- Test: `tests/mcp_lists.rs`

**Interfaces:**
- Consumes: `items::put_on_list` (Task 3).
- Produces:
  - `#[laravel::input] #[validate(authenticated)] #[derive(JsonSchema)] pub struct AddItems { pub list: i64, #[validate(required, max_items(100))] pub items: Vec<NewItem> }`, whose errors come out as `items.N.field`.
  - `pub async fn add_items(request: Request, Validated(input): Validated<AddItems>) -> ToolResult<Value>`, returning `{ "items": [Entry; items.len()] }` in input order.

- [ ] **Step 1: Write the failing tests**

```rust
#[laravel::test] async fn add_items_adds_each_in_order(app)
// items [{name:"Milk"},{name:"Eggs",quantity:12},{name:"milk"}] → json()["items"] length 3,
// items.0.name "Milk", items.1.quantity "12", items.2.id == items.0.id; the list has 2 entries

#[laravel::test] async fn one_invalid_item_adds_nothing(app)
// items [{name:"Milk"},{name:"   "}] → assert_invalid("items.1.name"); the list has 0 entries
// items [] → assert_invalid("items"); 101 items → assert_invalid("items"); still 0 entries

#[laravel::test] async fn add_items_on_an_invisible_list_is_not_found(app)
// another user's restricted list → text == "Not Found"; no Item named "Milk" exists
```

- [ ] **Step 2: Run them to verify they fail** (`cargo test --test mcp_lists`, unknown tool).

- [ ] **Step 3: Implement**

`Validated` runs every item's rules before anything happens. Then load the list (`not_found`) and call `put_on_list` for each item in order. Description: "Put several items on a list in one call, each exactly as add_item does, in order. If any item is invalid, nothing is added."

- [ ] **Step 4: Run the tests to verify they pass** (`cargo test --test mcp_lists`).

- [ ] **Step 5: Commit**: `git commit -m "Add the add_items MCP tool"`.

---

### Task 5: Catalogue, history, groups, and stores

**Files:**
- Modify: `src/http/handlers/groups.rs`, `src/http/handlers/stores.rs`
- Modify: `src/http/handlers/items.rs` (`SearchItems`), `src/http/handlers/activity.rs` (`ActivityPage`)
- Create: `src/mcp/catalogue.rs` (search, history, activity), `src/mcp/tags.rs` (groups and stores)
- Modify: `src/routes/mcp.rs`
- Test: `tests/mcp_catalogue.rs`

**Interfaces:**
- Changes:
  - `UpdateGroup.name` and `UpdateStore.name` drop `unique(.., ignore = route(..))`, keeping `required, max_length(255)`.
  - `groups::update` / `stores::update` instead `invalid!(name => "The name has already been taken.")` when another record (`id != this.id`) already has that name.
  - The HTTP tests in `tests/groups_and_stores.rs` must still pass unchanged.
- Produces:
  - `search_items` (`SearchItems`), wrapped `{ items }`
  - `get_item_history` (`{ item }`), wrapped `{ events }`
  - `get_activity` (`ActivityPage`), wrapped `{ events }`
  - `list_groups` / `list_stores`, wrapped `{ groups }` / `{ stores }`
  - `create_group` / `create_store` (`Validated<NewGroup>` / `Validated<NewStore>`)
  - `rename_group` / `rename_store`: `{ group | store, #[serde(flatten)] input }`
  - `delete_group` / `delete_store` (`{ group | store }`) → `{ ok: true }`

- [ ] **Step 1: Write the failing tests**

```rust
#[laravel::test] async fn search_and_history_follow_visibility(app)
// "Oat milk" on a shared list, "Secret milk" only on another user's restricted list
// search_items {q:"MILK"} → items names == ["Oat milk"]
// get_item_history {item: oat} → events[0].action == "created"; {item: secret} → text "Not Found"
// get_activity {} → events non-empty; get_activity {before: <oldest id>} → events == []

#[laravel::test] async fn groups_and_stores_round_trip(app)
// create_group {name:"Produce"} → ("name","Produce"); again → assert_invalid("name")
// rename_group {group, name:"Produce"} → assert_success()        // its own name
// create_group "Dairy"; rename_group {group: produce, name:"Dairy"} → assert_invalid("name")
// list_groups → groups names ["Dairy","Produce"]; delete_group → ("ok", true)
// the same four steps for stores
```

- [ ] **Step 2: Run them to verify they fail** (`cargo test --test mcp_catalogue`).

- [ ] **Step 3: Implement**

Do the uniqueness refactor first and run `cargo test --test groups_and_stores` (PASS). Then derive `JsonSchema` on `SearchItems`, `ActivityPage`, `NewGroup`, `UpdateGroup`, `NewStore` and `UpdateStore`, and add the tools.

Descriptions that carry rules:
- `search_items`: "Search the household catalogue by name: a case-insensitive substring. store and group filters also return items with no store or group."
- `get_activity`: "Recent changes across the lists you can see, newest first, 100 at a time; pass before (an event id) for older ones."
- `delete_group` / `delete_store`: "…Items and lists keep existing and only lose it." (`.destructive()`)

- [ ] **Step 4: Run the tests to verify they pass** (`cargo test --test mcp_catalogue && cargo test --test groups_and_stores && cargo test --test search && cargo test --test activity`).

- [ ] **Step 5: Commit**: `git commit -m "Add MCP catalogue, history, group, and store tools"`.

---

### Task 6: Recipe tools and the complete catalogue check

**Files:**
- Modify: `src/http/handlers/recipes.rs`
- Create: `src/mcp/recipes.rs`
- Modify: `src/routes/mcp.rs`
- Test: `tests/mcp_recipes.rs`, `tests/mcp.rs`

**Interfaces:**
- Changes: `recipes::store` returns `laravel::Result<Created<RecipeDetails>>` instead of `Response`. `RecipeInput` derives `JsonSchema`.
- Produces:
  - `list_recipes`, wrapped `{ recipes }`; `get_recipe`, `delete_recipe` (`{ recipe }`)
  - `create_recipe` (`Validated<RecipeInput>`); `update_recipe` (`{ recipe, #[serde(flatten)] input: RecipeInput }`)
  - `add_recipe_to_list` / `mark_recipe_bought` (`{ recipe }`), each wrapped `{ items }`

- [ ] **Step 1: Write the failing tests**

```rust
#[laravel::test] async fn recipe_tools_mirror_the_recipes_api(app)
// create_recipe {name:"Pancakes", list, items:["Flour","Eggs"]} → ("name","Pancakes"); the list has both, purchased == true
// add_recipe_to_list {recipe} → every entry under "items" for Flour/Eggs has purchased false
// mark_recipe_bought {recipe} → both purchased true
// update_recipe {recipe, name:"Crêpes", list, items:["Flour"]} → items length 1
// list_recipes → recipes[0].name "Crêpes"; delete_recipe → ("ok", true)
// recipe whose list was deleted: add_recipe_to_list → assert_invalid("list")

// in tests/mcp.rs:
#[laravel::test] async fn the_server_offers_exactly_the_specified_tools(app)
// app.mcp("lists").tools() sorted == the 30 names in intent/mcp_server.md;
// over HTTP tools/list: the names with annotations.readOnlyHint == true, and with destructiveHint == true,
// equal the two sets in Global Constraints
```

- [ ] **Step 2: Run them to verify they fail** (`cargo test --test mcp_recipes --test mcp`).

- [ ] **Step 3: Implement**

Descriptions:
- `create_recipe`: "A named set of items bought together, on one list. items are names, matched in the catalogue like add_item; new ones go on the list already bought."
- `update_recipe`: "Replace a recipe's name, description, list, and items."
- `add_recipe_to_list`: "Mark all the recipe's items to buy on its list."
- `mark_recipe_bought`: "Mark the recipe's items bought on its list; nothing is taken off."
- `delete_recipe` (`.destructive()`).

- [ ] **Step 4: Run the tests to verify they pass** (`cargo test`, all green, then `cargo clippy --all-targets`, clean).

- [ ] **Step 5: Commit**: `git commit -m "Add MCP recipe tools"`.

---

### Task 7: Show the MCP URL on Settings

**Files:**
- Create: `resources/js/components/ApiKeySection.tsx` (moved out of `Settings.tsx`)
- Modify: `resources/js/pages/Settings.tsx`
- Test: `resources/js/components/ApiKeySection.test.tsx`
- Modify: `intent/ui.md` (screen 7)

**Interfaces:**
- Produces: `export default function ApiKeySection()`. It fetches `/api/me` and shows the key and `${window.location.origin}/api/mcp`, each in its own selectable mono block, labelled "API key" and "MCP server URL".

- [ ] **Step 1: Write the failing test** (pattern: `respondWith` + `vi.stubGlobal('fetch', …)` as in `ItemHistory.test.tsx`)

```tsx
it('shows the API key and the MCP URL to connect an agent', async () => {
    respondWith(new Response(JSON.stringify({ api_key: 'abc123' })));
    render(<ApiKeySection />);
    expect(await screen.findByText('abc123')).toBeTruthy();
    expect(screen.getByText(`${window.location.origin}/api/mcp`)).toBeTruthy();
});
it('shows no key when /api/me fails', async () => { /* 401 → no 'abc123', heading "API key" still shown */ });
```

- [ ] **Step 2: Run it to verify it fails** (`npm test -- ApiKeySection`: the module doesn't exist).

- [ ] **Step 3: Implement**

Move the section from `Settings.tsx` into the component and add the URL block. Update `intent/ui.md` screen 7 so it says the section also shows the MCP server URL.

- [ ] **Step 4: Run the checks** (`npm test && npm run types:check && npm run check`, all pass).

- [ ] **Step 5: Commit**: `git commit -m "Show the MCP server URL beside the API key"`.
