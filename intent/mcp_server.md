# MCP server — Intent

An [MCP](https://modelcontextprotocol.io) server so a user can connect their
own agent ("put eggs on the weekly list", "what's left to buy at Costco?")
and manage their lists from it. It's one more client of the API, like the
web UI. Each tool does what one `/api` endpoint does, with the same rules,
the same visibility, and the same audit trail. The one exception is
`add_items`, which does what several `POST /api/lists/{list}/items` calls do.
Nothing an agent can do over MCP is out of reach of the API.

## Connecting

| Method | Path | Behavior |
| --- | --- | --- |
| POST | `/api/mcp` | One JSON-RPC 2.0 request → `200` with its response as `application/json`; a notification → `202` with no body |
| GET, DELETE | `/api/mcp` | `405`: there's no event stream to open and no session to end |

- **Transport:** MCP's Streamable HTTP transport, stateless. Every request
  stands alone: no `Mcp-Session-Id`, no server-sent events, and nothing
  sent to the client unasked. As the transport requires, a request must
  accept both `application/json` and `text/event-stream`, or it gets `406`.
- **Authentication: the API key only.** An agent sends the user's key as
  `Authorization: Bearer <api_key>` (`models.md`) and acts as that user,
  with that user's access. A missing or unknown key gets an HTTP `401`
  before any JSON-RPC handling. Unlike the rest of `/api`, the endpoint
  keeps no session, so a session cookie doesn't sign anyone in here.
- **Protocol versions:** every revision from `2024-11-05` to `2026-07-28`.
  A `2026-07-28` client sends its version and details in each request's
  `_meta`, with the `MCP-Protocol-Version` and `Mcp-Method` headers, and may
  call `server/discover`. Older clients start with `initialize`, which
  answers with the version they asked for. Either way the server introduces
  itself as `lists` ("Shopping Lists") and offers the `tools` capability
  only: no resources, prompts, completions, or logging. `ping` is answered.
- **Tools:** `tools/list` returns every tool below at once, with no cursor.
  `tools/call` runs one.
- Settings' API key section also shows the MCP URL (the app's own
  `/api/mcp` address) to paste into an agent alongside the key (`ui.md`,
  screen 7).

## Tool contract

- **Same behavior as the API.** Each tool's arguments are the matching
  endpoint's body or query, plus the ids its path names (`list`, `item`,
  `recipe`, `group`, `store`), as one JSON object. Its input schema lists
  exactly those fields, and its validation is the endpoint's. Every change
  is audited to the key's user, through the list it was made on, as over
  the API (`models.md`).
- **Results** are the matching endpoint's JSON, as the tool's
  `structuredContent`, repeated as a `text` block. MCP results must be
  objects, so an endpoint that answers with an array is wrapped in an object
  keyed by what it holds: `{ "lists": [...] }`, `{ "items": [...] }`,
  `{ "events": [...] }`, `{ "users": [...] }`, `{ "groups": [...] }`,
  `{ "stores": [...] }`, `{ "recipes": [...] }`. A tool whose endpoint
  answers `204` returns `{ "ok": true }`.
- **Ids, not names,** pick lists, items, groups, stores, recipes, and users,
  as in the API. Agents learn them from the read tools. Items are the
  exception wherever the API already takes names: adding to a list, and a
  recipe's `items`.
- **Descriptions carry the rules an agent needs to use the tool well:** that
  adding is by name and never duplicates, that store and group filters let
  untagged items through, that groups and stores belong to the item on every
  list, and that removing from a list keeps the item in the catalogue.
- **Annotations:** read tools are marked `readOnlyHint`. Every `delete_*`
  and `remove_*` tool is marked `destructiveHint`, so the agent's client can
  ask the user first. The web UI asks before those deletes, and MCP leaves
  that to the client.

### Errors

| Condition | Reported as |
| --- | --- |
| Missing or unknown API key | HTTP `401`, no JSON-RPC response |
| Malformed JSON-RPC, unknown method | JSON-RPC error (`-32700`, `-32600`, `-32601`) |
| Unknown tool | JSON-RPC error `-32602`, naming the tool |
| Arguments that don't decode (a missing id, a string for a number) | Tool result with `isError: true` and the reason |
| Missing or invisible list, item, or recipe (the API's `404`) | Tool result with `isError: true` reading `Not Found` |
| Validation failure (the API's `422`) | Tool result with `isError: true` and `structuredContent` `{ message, errors }`, the API's per-field messages |
| Anything else | Tool result with `isError: true` reading `Server Error`; the error is reported |

Agents can read an `isError` result and correct course, so failures in a
call are tool results, not protocol errors. Missing and invisible things
get the same `Not Found`, never a message naming the record or its id, as
in the API.

## Tools

### Account

| Tool | Mirrors | Input |
| --- | --- | --- |
| `whoami` | `GET /api/me` | — |
| `list_users` | `GET /api/users` | — |

`whoami` returns `{ id, name, email }` and never the API key, so the key
doesn't end up in an agent's transcript.

### Lists

| Tool | Mirrors | Input |
| --- | --- | --- |
| `list_lists` | `GET /api/lists` | — |
| `get_list` | `GET /api/lists/{list}` | `list` |
| `create_list` | `POST /api/lists` | `name`, `shared?`, `visible_to?`, `groups?`, `stores?` |
| `update_list` | `PATCH /api/lists/{list}` | `list`, `name?`, `shared?`, `visible_to?`, `groups?`, `stores?` |
| `delete_list` | `DELETE /api/lists/{list}` | `list` |

### Items on a list

| Tool | Mirrors | Input |
| --- | --- | --- |
| `list_items` | `GET /api/lists/{list}/items` | `list`, `store?`, `group?`, `purchased?`, `recipe?` |
| `add_item` | `POST /api/lists/{list}/items` | `list`, `name`, `quantity?`, `groups?`, `stores?` |
| `add_items` | `POST /api/lists/{list}/items`, once per item | `list`, `items`: an array of `{ name, quantity?, groups?, stores? }` |
| `update_item` | `PATCH /api/lists/{list}/items/{item}` | `list`, `item`, `name?`, `quantity?`, `purchased?`, `notes?`, `groups?`, `stores?` |
| `remove_item` | `DELETE /api/lists/{list}/items/{item}` | `list`, `item` |

Marking an item bought is `update_item` with `purchased: true`. Filters use
the semantics in `models.md`.

`add_items` is for "add milk, eggs, and bread" in one call:

- `items` holds 1 to 100 items, each validated as `add_item`'s arguments.
  Every item is checked before any is added: one invalid item fails the
  call with its errors under its position (`items.2.name`), and nothing is
  added.
- Then each item is added in the order given, exactly as `add_item` would,
  each audited on its own. A name sent twice is added once and then marked
  to buy again, as two `add_item` calls would.
- It returns `{ "items": [...] }`, the entry each item left on the list,
  in the order given.

### Catalogue and history

| Tool | Mirrors | Input |
| --- | --- | --- |
| `search_items` | `GET /api/items` | `q?`, `group?`, `store?` |
| `get_item_history` | `GET /api/items/{item}/events` | `item` |
| `get_activity` | `GET /api/events` | `before?` |

### Groups and stores

| Tool | Mirrors | Input |
| --- | --- | --- |
| `list_groups` / `list_stores` | `GET /api/groups`, `/api/stores` | — |
| `create_group` / `create_store` | `POST /api/groups`, `/api/stores` | `name` |
| `rename_group` / `rename_store` | `PATCH /api/groups/{group}`, `/api/stores/{store}` | `group` / `store`, `name` |
| `delete_group` / `delete_store` | `DELETE /api/groups/{group}`, `/api/stores/{store}` | `group` / `store` |

### Recipes

| Tool | Mirrors | Input |
| --- | --- | --- |
| `list_recipes` | `GET /api/recipes` | — |
| `get_recipe` | `GET /api/recipes/{recipe}` | `recipe` |
| `create_recipe` | `POST /api/recipes` | `name`, `description?`, `source_url?`, `list`, `items` |
| `update_recipe` | `PUT /api/recipes/{recipe}` | `recipe`, `name`, `description?`, `source_url?`, `list`, `items` (replaces all of it) |
| `delete_recipe` | `DELETE /api/recipes/{recipe}` | `recipe` |
| `add_recipe_to_list` | `POST /api/recipes/{recipe}/to-buy` | `recipe` |
| `mark_recipe_bought` | `DELETE /api/recipes/{recipe}/to-buy` | `recipe` |

## Built on

- **`laravel-rust-mcp`**, the Laravel for Rust MCP package, built on
  [`rmcp`](https://github.com/modelcontextprotocol/rust-sdk), the official
  Rust SDK. `rmcp` handles JSON-RPC, the transport, and every protocol
  revision. The package mounts it as a route, runs tools inside the
  application, and turns errors into tool results as the table above says.
  Its published 0.1.3 requires exactly `laravel-rust` 0.1.3, while the app
  runs 0.1.4. Its own tests pass unchanged on 0.1.4 and 0.2.0, so the app
  uses an in-repo copy that differs only in that requirement, until a
  release that accepts the app's version.
- **Tools call the API's handler functions** with the key's user, the
  records their ids name, and validated input, rather than re-implementing
  them. Argument schemas are derived from the handlers' own input types.
  That's what keeps every tool's behavior the endpoint's.
- The package's `mcp:*` console commands come with it. They're tools for
  development: a request that arrives without an API key, such as one over
  `mcp:start`'s standard input, is refused.

## Not here

- **No OAuth.** Agents authenticate with a pasted API key, so clients that
  only connect to remote servers through OAuth can't use this server.
- **No resources, prompts, or subscriptions.** Agents read through tools,
  and nothing is pushed to them when a list changes.
- **No batching beyond `add_items`.** Other changes are one call each.
- **No account management.** Users, passwords, and API keys are managed as
  `README.md` and `models.md` describe, never by an agent.
