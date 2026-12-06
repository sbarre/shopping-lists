# Shopping Lists

### IMPORTANT

This is a small personal experiment.  It is not designed to run on the public Internet.  
Run this on a home network only or behind authentication.

## Description

A small, multi-user shopping list manager. Households track what to buy in shared
lists, mark items as purchased, and optionally tie items to groups (e.g.
"Produce") and stores (e.g. "Costco") to filter what's relevant for a shopping
trip.

The JSON API is the primary contract. The web UI is a thin, mobile-friendly
client over the same behavior; nothing exists in the UI that isn't reachable
via the API.

## Who it's for

A handful of trusted users. Accounts are local — no self-registration, no
external identity providers. The list of users is managed by an operator via
the `laravel` console, not by the app's HTTP surface.

## Invariants

- Every request that touches app data requires an authenticated user: a
  session, or the user's API key. Unauthenticated API requests get `401`.
- Lists are owned by a creator but shared with **all** users by default.
  A list may be restricted to a specific set of users; restriction is the
  exception, never the default. See `models.md` for access rules.
- Groups and stores are global (not per-list), optional, and deletable;
  deleting one disassociates its items rather than deleting them.
- Items form one household catalogue with unique names, and the same item
  can be on many lists. Quantity, purchase state (a simple boolean toggle),
  and notes are per list; name, groups, and stores are the item's,
  everywhere.
- Item mutations are auditable: who added an item to a list, and every later change —
  including purchase toggles — is recorded with actor and timestamp, and can
  never be rewritten through the API.

## Out of scope

- Units of measure, prices, or any per-item metadata beyond quantity, notes,
  and group/store.
- Offline sync, push notifications, or native apps (the mobile web UI only).
- Self-registration, password reset emails, or third-party login.
- Multiple independent shopping trips with separate item snapshots.

## Intent docs

| Doc | Covers |
| --- | --- |
| [models.md](intent/models.md) | Users, lists, items, list entries, groups, stores; sharing and filter semantics |
| [routes.md](intent/routes.md) | HTTP surface: auth, list/item/group/store endpoints, web pages, error contract |
| [search.md](intent/search.md) | Free-text item search, typeahead, and in-list filtering |
| [ui.md](intent/ui.md) | Web UI screens and visual direction |
| [recipes.md](intent/recipes.md) | Named sets of items added to and taken off a list together |
| [bulk_edit.md](intent/bulk_edit.md) | Selecting several items on a list and editing their groups and stores at once |
| [mcp_server.md](intent/mcp_server.md) | The MCP server for agents: connecting, the tool contract, and every tool |

## User management (operator CLI)

Accounts exist only through console commands:

- `laravel user:create` — create a user from a name, email, and password.
- `laravel user:delete <email>` — remove a user after confirmation. Refuses
  while the user still owns lists: shared household lists must not disappear
  with an account, so the operator deletes or reassigns those lists first.
  Restrictions naming the user are removed with the account.
- `laravel user:password <email>` — set a new password.

The HTTP API never creates, edits, or deletes users. It only exposes what a
user needs: their own account (`/api/me`) and a read-only directory of
everyone's id and name (`/api/users`), so lists can be restricted to people.

## MCP server (connecting an agent)

The app serves an [MCP](https://modelcontextprotocol.io) server at `/api/mcp`,
so you can connect an AI agent and manage your lists by asking ("put eggs and
milk on the weekly list", "what's left to buy at Costco?"). The agent acts as
you, with your access, and goes through the same rules, visibility, and audit
trail as the API.

What an agent can do:

- **Lists:** see them, create, rename, share or restrict, and delete them.
- **Items:** add items by name, one or many at once (names are matched in the
  household catalogue, so nothing is duplicated), change quantities and notes,
  mark them bought, and take them off a list.
- **Catalogue and history:** search items, see an item's history, and read
  recent activity across your lists.
- **Groups and stores:** list, create, rename, and delete them.
- **Recipes:** manage them, put a recipe's items on its list to buy, or mark
  them bought.

It can't manage accounts: users, passwords, and API keys stay with the operator
CLI and Settings. [intent/mcp_server.md](intent/mcp_server.md) lists every tool.

### Connecting

The bottom of the Settings page shows your **API key** and the **MCP server
URL**. The agent sends the key as `Authorization: Bearer <key>`. Treat the key
like your password: anyone holding it can act as you.

**Claude Code:**

```bash
claude mcp add --transport http shopping-lists http://localhost:8000/api/mcp \
  --header "Authorization: Bearer YOUR_API_KEY"
```

**Claude Desktop:** its built-in custom connectors only sign in with OAuth, so
connect through the [`mcp-remote`](https://www.npmjs.com/package/mcp-remote)
bridge instead (needs Node.js). In Settings → Developer → Edit Config, add:

```json
{
  "mcpServers": {
    "shopping-lists": {
      "command": "npx",
      "args": [
        "-y", "mcp-remote",
        "http://localhost:8000/api/mcp",
        "--transport", "http-only",
        "--header", "Authorization:${AUTH_HEADER}"
      ],
      "env": { "AUTH_HEADER": "Bearer YOUR_API_KEY" }
    }
  }
}
```

Then quit and reopen Claude Desktop. Use the URL from Settings in place of
`http://localhost:8000/api/mcp`; for a plain `http://` address other than
`localhost`, also add `"--allow-http"` to `args`. If a browser window opens
asking you to authorize, the key was rejected.

## Working agreement

This project follows the triple helix: intent, tests, and implementation evolve
together. Every behavioural change updates the intent doc nearest it, adds or
updates a behavior test, and keeps the implementation in line — in the same
change. Intent files describe the current contract, not change history.
