# Grocery Lists — Intent

A small, multi-user grocery list manager. Households track what to buy in shared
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

- Every request that touches app data must be authenticated, by a session
  or a user's API key. Unauthenticated API requests get `401`.
- Lists are owned by a creator but shared with **all** users by default.
  A list may be restricted to a specific set of users; restriction is the
  exception, never the default. See `models.md` for access rules.
- Groups and stores are global (not per-list), optional, and deletable;
  deleting one disassociates its items rather than deleting them.
- Items form one household catalogue with unique names, and the same item
  can be on many lists. Everything about an item — name, quantity,
  purchase state (a simple boolean toggle), notes, groups, and stores — is
  the item's, the same on every list it's on.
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
| [models.md](models.md) | Users, lists, items, list entries, groups, stores; sharing and filter semantics |
| [routes.md](routes.md) | HTTP surface: auth, list/item/group/store endpoints, web pages, error contract |
| [search.md](search.md) | Free-text item search, typeahead, and in-list filtering |
| [ui.md](ui.md) | Web UI screens and visual direction |
| [recipes.md](recipes.md) | Named sets of items added to and taken off a list together |
| [bulk_edit.md](bulk_edit.md) | Selecting several items on a list and editing their groups and stores at once |
| [mcp_server.md](mcp_server.md) | The MCP server agents connect to with an API key, and its tools |

## User management (operator CLI)

Accounts exist only through console commands:

- `laravel user:create` — create a user from a name, email, and password.
- `laravel user:delete <email>` — delete a user after confirmation (kept for
  a later restore; see `models.md` § Deleting). They can't sign in, their API
  key stops working, and any session they have open ends. Their lists stay
  exactly as they are, as do restrictions naming them: deleting a list would
  put its items and recipes on no list, visible to everyone, so a private
  list stays private instead. Their email is free for a new account.
- `laravel user:password <email>` — set a new password.

The HTTP API never creates, edits, or deletes users. It only exposes what a
user needs: their own account (`/api/me`) and a read-only directory of
everyone's id and name (`/api/users`), so lists can be restricted to people.

## Working agreement

This project follows the triple helix: intent, tests, and implementation evolve
together. Every behavioural change updates the intent doc nearest it, adds or
updates a behavior test, and keeps the implementation in line — in the same
change. Intent files describe the current contract, not change history.