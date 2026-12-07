# Soft Deletes Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Deleting a user, list, or recipe sets `status = -1` instead of removing the row, keeps every relation, and makes the record behave as if it didn't exist.

**Architecture:** One migration adds `status` to `users`, `lists`, `recipes` and turns the recipe-name and user-email unique indexes into partial ones. Each model gets an `active()` scope (`db::Condition`) used at every query site; `List::is_visible_to` / `Recipe::is_visible_to` return `false` for deleted rows, which makes every route-bound handler and MCP tool `404` through the checks they already make.

**Tech Stack:** Laravel for Rust 0.1.x (`#[model]`, scopes, `laravel::test`), SQLite in dev/tests, PostgreSQL in production.

**Spec:** `docs/superpowers/specs/2026-12-07-soft-deletes-design.md`

**Branch:** work on `soft-deletes` in the worktree `~/work/shopping-lists.soft-deletes` (sibling folder, per the user's worktree convention).

## Global Constraints

- `status` values: `10` = active (column default), `-1` = deleted. Defined once in `src/models/mod.rs` as `pub mod status { pub const ACTIVE: i32 = 10; pub const DELETED: i32 = -1; }`; never repeat the literals.
- `status` is never serialized: `#[serde(skip)]` on every model field.
- Soft delete never removes or clears a relation row (`item_list`, `item_recipe`, `list_user`, `group_list`/`list_store`, `recipes.list_id`).
- Every migration statement must run on both SQLite and PostgreSQL.
- Each behaviour change updates its intent doc in the same task (triple helix); intent files describe the contract, never history.
- Read the version-matched framework docs (`writing-laravel-rust-apps` skill) for any API not shown here; scopes are in `docs/models.md#scopes`.

## Review Focus

1. **A deleted list reached through a relation** — an item whose only list was a deleted restricted list must appear in search for everyone (as with today's hard delete), not stay hidden. Test in Task 2.
2. **A recipe whose list was deleted** must still appear in `/api/recipes` and on Home, with `list: null` — `recipes::visible` currently `continue`s past any list it can't find among visible lists. Test in Task 2.
3. **Recreating a deleted recipe's name** must succeed both at the app check (`ensure_unique`) and at the database index. Test in Task 3.
4. **A deleted user's API key** must `401`, not act as them. Test in Task 4.
5. **A deleted user still listed as a member** must not appear in a list's `visible_to` response or the directory, while the `list_user` row stays. Test in Task 4.

---

### Task 1: Schema and model status

**Files:**
- Create: `database/migrations/2026_12_10_000001_add_status_to_users_lists_and_recipes.rs`
- Modify: `src/models/mod.rs`, `src/models/list.rs`, `src/models/recipe.rs`, `src/models/user.rs` (`User` and `Person`)
- Test: `tests/soft_deletes.rs` (new)

**Interfaces:**
- Produces: `crate::models::status::{ACTIVE, DELETED}: i32`; field `pub status: i32` (`#[serde(skip)] #[default]`) on `List`, `Recipe`, `User`, `Person`; scopes `List::active()`, `Recipe::active()`, `User::active()`, `Person::active()`, each `-> laravel::db::Condition` = `<Model>::status.eq(status::ACTIVE)`.

- [ ] **Step 1: Write the failing test** in `tests/soft_deletes.rs`

```rust
#[laravel::test]
async fn new_users_lists_and_recipes_are_active(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    // create a list and a recipe through the API as `user` (see tests/recipes.rs helpers)
    app.assert_database_has("users", json!({ "id": user.id, "status": 10 })).await;
    app.assert_database_has("lists", json!({ "id": list, "status": 10 })).await;
    app.assert_database_has("recipes", json!({ "id": recipe, "status": 10 })).await;
    Ok(())
}
```

- [ ] **Step 2: Run it** — `cargo test new_users_lists_and_recipes_are_active` → FAIL (no `status` column).

- [ ] **Step 3: Write the migration.** For each of `users`, `lists`, `recipes`: `table.integer("status").default(10)` (not null). Then, via `tx.query(...).statement()` like `2026_12_08_000001_create_recipes_tables.rs`:
  - `DROP INDEX recipes_name_lower_unique`, recreate as `CREATE UNIQUE INDEX recipes_name_lower_unique ON recipes (lower(name)) WHERE status <> -1`.
  - Drop the unique index that `table.string("email").unique()` created (check its real name on SQLite with `.schema users`; framework default is `users_email_unique`) and recreate `CREATE UNIQUE INDEX users_email_unique ON users (email) WHERE status <> -1`. On PostgreSQL a `->unique()` may be a constraint rather than an index: use the schema builder's `drop_unique` if it handles both, otherwise branch on driver.

- [ ] **Step 4: Add `status` module, fields, and the four `active()` scopes** per Interfaces.

- [ ] **Step 5: Run** `cargo test` → all pass (existing tests untouched by this task).

- [ ] **Step 6: Update `intent/models.md`** — add `status` to the User, List, and Recipe sections as a storage-only column (not in the wire format), with a short "Deleting" rule: deleting sets status to deleted, keeps every relation, and the record then behaves as nonexistent.

- [ ] **Step 7: Commit** — `git commit -m "Add a status column to users, lists, and recipes"`

---

### Task 2: Soft-delete lists

**Files:**
- Modify: `src/http/handlers/lists.rs` (`index`, `destroy`, `visible_to` eager loads at :64 and :125), `src/http/handlers/home.rs`, `src/models/list.rs` (`visible`, `is_visible_to`), `src/models/item.rs` (`is_visible_to`), `src/http/handlers/items.rs` (`search` :274-286), `src/models/recipe.rs`, `src/http/handlers/recipes.rs` (`visible`, `list_of`, `details`)
- Test: `tests/lists.rs`, `tests/recipes.rs`, `tests/search.rs`
- Intent: `intent/models.md`, `intent/routes.md` (DELETE list row), `intent/recipes.md`

**Interfaces:**
- Consumes: `List::active()`, `status::{ACTIVE, DELETED}`.
- Produces: `Recipe::active_list(&self) -> laravel::Result<Option<List>>` — the recipe's list only if it exists and is active; `List::is_visible_to` returns `Ok(false)` when `self.status != status::ACTIVE`.

- [ ] **Step 1: Write failing tests**
  - In `tests/lists.rs`, extend `deleting_a_list_keeps_its_items_in_the_catalogue`: after the `204`, `GET /api/lists/{id}` → 404, `/api/lists` doesn't name it, and `assert_database_has("lists", { id, status: -1 })` and `assert_database_has("item_list", { list_id: id })` (entries kept).
  - In `tests/search.rs`, `an_item_only_on_a_deleted_restricted_list_is_visible_to_everyone`: owner creates restricted list, adds "Truffles", deletes the list; an outsider's `/api/items?q=Truff` names "Truffles".
  - In `tests/recipes.rs`, extend `recipes_follow_their_lists_visibility` after the list delete: `/api/recipes` for the outsider names "Cake", and `assert_database_has("recipes", { id: recipe, list_id: secret })` (link kept). Existing assertions (`list` is `null`, to-buy → invalid `list`) must still pass.

- [ ] **Step 2: Run** `cargo test lists search recipes` → the new assertions FAIL.

- [ ] **Step 3: Implement**
  - `lists::destroy`: `update!(list { status: status::DELETED })` instead of `list.delete()`.
  - `List::is_visible_to`: early `Ok(false)` for non-active. `List::visible`, `lists::index`, `home::show`: add `.filter(List::active())` to the query.
  - `Item::is_visible_to` and `items::search`: consider only active lists (`self.lists().query().filter(List::active())`; eager-load `Item::lists.query(|lists| lists.filter(List::active()))`), so "on no list" means "on no active list".
  - `Recipe::active_list`; use it in `Recipe::is_visible_to` (deleted list → visible to all), `recipes::details`, and `recipes::list_of` (deleted list → the existing "has no list" invalid). In `recipes::visible`, a `list_id` that isn't an active list reads as `None` instead of `continue` (load active list ids once).

- [ ] **Step 4: Run** `cargo test` → all pass.

- [ ] **Step 5: Update intent** — `models.md`: List deletion keeps entries and sharing; item visibility counts only active lists. `routes.md` DELETE list row: entries are kept but the list is gone (`404` after). `recipes.md`: a recipe whose list is deleted keeps the link but reads as having no list until the list is restored or another chosen.

- [ ] **Step 6: Commit** — `git commit -m "Soft-delete lists"`

---

### Task 3: Soft-delete recipes

**Files:**
- Modify: `src/models/recipe.rs` (`is_visible_to`), `src/http/handlers/recipes.rs` (`destroy`, `visible`, `on_list`, `ensure_unique`)
- Test: `tests/recipes.rs`
- Intent: `intent/recipes.md`

**Interfaces:**
- Consumes: `Recipe::active()`, `status::{ACTIVE, DELETED}`.

- [ ] **Step 1: Write failing tests** in `tests/recipes.rs`
  - Extend `deleting_a_recipe_leaves_its_items_on_the_list`: after `204`, `GET /api/recipes/{id}` → 404, `/api/recipes` doesn't name it, the list page's recipe filter (as in `the_list_page_offers_its_recipes_to_filter_by`) doesn't offer it, `GET /api/lists/{list}/items?recipe={id}` → invalid `recipe`, and `assert_database_has("item_recipe", { recipe_id: id })`.
  - `a_deleted_recipes_name_can_be_used_again`: create "Pancakes", delete it, create "pancakes" → `201`.

- [ ] **Step 2: Run** `cargo test recipes` → FAIL.

- [ ] **Step 3: Implement** — `destroy` sets `status: status::DELETED`; `Recipe::is_visible_to` returns `Ok(false)` for non-active (covers show, update, to-buy, MCP, and `items::recipe_items`); `visible`, `on_list`, `ensure_unique` add `.filter(Recipe::active())`.

- [ ] **Step 4: Run** `cargo test` → all pass.

- [ ] **Step 5: Update `intent/recipes.md`** — deleting a recipe keeps its items list for a later restore; its name is free to reuse.

- [ ] **Step 6: Commit** — `git commit -m "Soft-delete recipes"`

---

### Task 4: Soft-delete users

**Files:**
- Modify: `src/console/users.rs` (`create_user`, `set_password`, `delete_user`), `src/http/handlers/auth.rs` (`login`, `authenticate`), `src/http/middleware/api_keys.rs`, `src/http/handlers/users.rs` (`directory`), `src/http/handlers/lists.rs` (`visible_to` loads and the pluck at :161), `src/models/list.rs` (`is_visible_to` member pluck), `src/models/item_event.rs` (`actors`)
- Test: `tests/users.rs`, `tests/auth.rs`
- Intent: `intent/README.md` (User management), `intent/models.md` (User, events' `actor`)

**Interfaces:**
- Consumes: `User::active()`, `Person::active()`, `List::active()`, `status::DELETED`.

- [ ] **Step 1: Write failing tests**
  - Replace `deleting_a_user_is_refused_while_they_own_lists` with `deleting_a_user_soft_deletes_them_and_their_unseen_lists`: owner has a shared list, a restricted list with `member`, and a restricted list with no members. `user:delete owner` with confirmation succeeds. Then: `users` row has `status: -1`; only the member-less restricted list has `status: -1`, the other two stay `10` and `member` still gets the restricted one `200`; `list_user` row for `member` remains.
  - `a_deleted_user_cannot_sign_in_or_use_their_key`: user logs in via `POST /api/login` (`204`); delete them; `assert_database_missing("sessions", { user_id })`; `POST /api/login` with the same credentials → `assert_invalid(&["email"])`; `GET /api/me` with `Authorization: Bearer <api_key>` → `401`.
  - `deleted_users_leave_the_directory_and_list_members`: `member` of a restricted list is deleted; `/api/users` omits them; the list's `visible_to` omits them; an event they made shows `actor: null`.
  - `a_deleted_users_email_can_be_used_again`: delete a user, `user:create` with their email → successful.

- [ ] **Step 2: Run** `cargo test users auth` → FAIL.

- [ ] **Step 3: Implement**
  - `delete_user`: look up active users only; drop the owned-lists refusal; after confirmation, in one transaction: `update!(user { status: status::DELETED, remember_token: None })`, set `status = -1` on the user's lists where `shared = false` and no `list_user` row exists, and delete their `sessions` rows.
  - `create_user` email check and `set_password` lookup: add `User::active()`.
  - `login` and `authenticate`: `auth.validate(...)`, then fail with `invalid!(email => "These credentials do not match our records.")` when `None` or not active, then `auth.login(&user)` (docs: `authentication.md`, "Handling a failed login yourself").
  - `ApiKeys::user`: `User::api_key.eq(key) & User::active()`.
  - `directory`, `ItemEvent::actors`, every `visible_to` load and pluck: filter `Person::active()`.

- [ ] **Step 4: Run** `cargo test` → all pass.

- [ ] **Step 5: Update intent** — `README.md` "User management": `user:delete` deactivates the account (no sign-in, key stops working, sessions end), soft-deletes the user's restricted lists nobody else can see, and leaves their shared lists and memberships; the email can be reused. Remove the "refuses while the user still owns lists" rule. `models.md`: deleted users are absent from the directory and `visible_to`, and appear as `actor: null`.

- [ ] **Step 6: Commit** — `git commit -m "Soft-delete users"`

---

### Task 5: Final verification

- [ ] **Step 1:** `cargo fmt && cargo clippy --all-targets` → no warnings.
- [ ] **Step 2:** `cargo test` → all pass; `npm run types:check` → pass (no frontend changes expected; confirms nothing depended on removed behaviour).
- [ ] **Step 3:** `grep -rn "\.delete()" src` — only groups, stores, and list entries remain hard deletes.
- [ ] **Step 4:** `grep -rn "List::query()\|Recipe::query()\|Person::query()\|User::query()\|User::first_where" src` — every hit filters `active()` or deliberately doesn't (note which and why in the PR).
- [ ] **Step 5: Commit** any fmt/clippy fixes.
