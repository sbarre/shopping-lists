# Soft deletes for users, lists, and recipes

## Intent

Deleting a user, list, or recipe should hide it, not destroy it, so it can be
restored later. Restoring is not built now, but nothing done today may make it
impossible: a deleted record keeps every relation it had.

## Goals

- `users`, `lists`, and `recipes` get a signed integer `status` column:
  `10` = active (default), `-1` = deleted.
- Deleting sets `status = -1`. No rows are removed and no relation is cleared.
- A deleted record behaves exactly as if it didn't exist: `404` where it's
  addressed, absent from every listing, search, MCP result, and filter.

## Non-goals

- No restore/undelete action, trash view, or purge command yet.
- No soft delete for items (they can't be deleted at all), groups, stores,
  list entries, or events. Groups and stores keep their hard delete.
- `status` is not exposed in the API: deleted records never leave the server.

## Anti-goals

- Hard-deleting relations of a soft-deleted record (entries, recipe items,
  list groups/stores, `list_user`, `recipes.list_id`). That would make a later
  restore meaningless.
- A deleted record leaking through a relation: an item, recipe, or event
  reachable only via a deleted list must not become visible or behave
  differently because the list row still exists.

## Constraints

- Production is PostgreSQL; dev and tests are SQLite. Every migration must
  run on both. (`Cargo.toml` currently enables only `database-sqlite`; the
  production build needs the postgres feature.)
- The framework has no global query scope or soft-delete model support (only a
  `soft_deletes()` column helper), and route model binding can't be filtered.
  Filtering is the app's job at every query site.

## Approaches considered

1. **An `active()` query helper per model, plus status folded into
   visibility** — chosen. `List::active()`, `Recipe::active()`,
   `Person::active()`/`User::active()` return `query()` filtered to
   `status = 10`, and every lookup goes through them. Route-bound lists and
   recipes are already checked with `is_visible_to` (which `404`s when
   false); a deleted record is never visible to anyone, so that one check
   covers every bound handler.
2. A `status = 10` filter written at each call site — less code, but easy to
   miss in future queries.
3. Database views of active rows — most automatic, but writes go through the
   view and the framework isn't built for it.

## Design

### Schema (one migration)

- Add `status` (small or regular signed integer, not null, default `10`) to
  `users`, `lists`, `recipes`.
- Replace `recipes_name_lower_unique` with a partial index:
  `CREATE UNIQUE INDEX recipes_name_lower_unique ON recipes (lower(name)) WHERE status <> -1`.
- Replace the unique index on `users.email` the same way
  (`... ON users (email) WHERE status <> -1`), so a deleted user's email can
  be reused. Partial indexes work on PostgreSQL and SQLite.
- Foreign keys stay as they are; with no hard deletes of these rows, their
  cascades never fire.

### Lists

- `DELETE /api/lists/{list}` (and `delete_list` over MCP, and the UI's
  delete) sets `status = -1`. Entries, `list_user`, list groups/stores stay.
- `List::is_visible_to` returns `false` for a deleted list, before any
  sharing check. `List::visible`, the home page, and the lists index query
  only active lists.
- Events made through a deleted list stay hidden, as for a deleted list today.

### Recipes

- `DELETE /api/recipes/{recipe}` (and `delete_recipe`) sets `status = -1`.
  `item_recipe` rows stay.
- `Recipe::is_visible_to` returns `false` for a deleted recipe.
- A recipe whose list is deleted keeps its `list_id` but reads as having no
  list: its `list` is `null`, its visibility is "everyone", and "to buy" /
  "mark bought" behave as they do for a recipe with no list. Restoring the
  list later reconnects it.
- Recipe name uniqueness checks (`recipes.rs:207`) consider active recipes only.
- The list page's recipe filter and recipe item ids come from active recipes only.

### Items

- `Item::is_visible_to` counts only active lists: an item on no active list is
  visible to everyone; one on only deleted or invisible lists is not. (An
  item whose only list was a deleted restricted list becomes visible to all,
  matching "on no list at all" — the same outcome as today's hard delete,
  whose cascade leaves the item on no list.)
- Anything else reaching lists or recipes through an item (search, MCP
  `search_items`, recipe filter) ignores deleted ones.

### Users

- `laravel user:delete <email>` no longer refuses when the user owns lists.
  After confirmation it, in one transaction:
  - sets the user's `status = -1`;
  - leaves all of the user's lists as they are, still showing the deleted
    user as creator. (Soft-deleting their unseen restricted lists was
    considered and rejected: a deleted list counts as "no list", which would
    make its items and recipes visible to everyone.)
  - deletes the user's rows in `sessions` and clears their remember token, so
    existing sign-ins end immediately.
- A deleted user can't sign in: login uses `auth.validate` then checks status
  before `auth.login`, failing with the same "credentials do not match"
  error (no account-state leak). The API-key guard (`ApiKeys::user`) matches
  active users only, so their key returns `401`.
- The user directory (`/api/users`, `Person::query` in `directory()`) and the
  list-sharing picker show active users only. A list's `visible_to` response
  omits deleted users. Their `list_user` rows stay.
- Event actors resolve only active users, so a deleted user shows as
  "A former user" (`actor: null`), as today.
- `user:create` with a deleted user's email succeeds (the partial index
  allows it; any uniqueness check must look only at active users).
- `user:password` on a deleted user: refuses ("No user with the email").

### Intent docs to update in the same change

`intent/models.md` (status field; deleted lists/recipes/users behave as
absent; relations kept; recipe-with-deleted-list rule; item visibility),
`intent/README.md` (operator CLI: `user:delete` behaviour), `intent/routes.md`
(DELETE rows), `intent/recipes.md` (deleted list), `intent/mcp_server.md` if
its delete descriptions change.

### Tests

Feature tests for: deleting a list/recipe returns `204` and then `404`
everywhere it's addressed, and it disappears from indexes, search, MCP, and
the recipe filter, while its rows and relations remain in the database;
recreating a recipe name after deletion; item visibility after its only
restricted list is deleted; recipe with a deleted list; `user:delete`
soft-deleting only unseen restricted lists, ending sessions, blocking login
and API-key access, hiding from the directory, and freeing the email.

## Left to the builder

- Exact integer type for `status` and where the `10` / `-1` constants live
  (one small shared definition, not repeated literals).
- Index names for the dropped/recreated email index (read the actual name
  from the existing schema on each database).
- Whether `List::visible` filters in SQL or relies on `is_visible_to` (SQL
  filter preferred).
