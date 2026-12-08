# Models

The data contract. Attribute lists define storage and the API wire format
(field names below are the JSON keys); rules below define behavior. Users
and lists also carry `created_at` / `updated_at` timestamps; items and list
entries store them too but don't return them.

## Deleting

Users, lists, and recipes are never removed from the database. Deleting one
marks it deleted (a stored `status`: `10` active, `-1` deleted, never
returned by the API) and keeps every relation it had — entries, members,
groups and stores, recipe items — so it can be restored later. From then on
it behaves exactly as if it didn't exist: `404` wherever it's addressed, and
absent from every listing, search, filter, and MCP result. Uniqueness (user
emails, recipe names) counts only rows that aren't deleted, so a deleted
one's name or email is free to use again.

## User

| Field | Type | Notes |
| --- | --- | --- |
| id | integer | |
| name | string | |
| email | string | unique; login identifier |
| email_verified_at | timestamp | set for operator-created users; unused by the app |
| password | string | local credential, never returned by the API |
| api_key | string | unique; generated when the user is created; returned only by `/api/me` |

A deleted user is gone from the user directory and from every list's
`visible_to`, and shows as `null` wherever an event names them as actor.

No roles. Every authenticated user has identical capabilities: they see and can
edit every list visible to them.

### API key

Every user has an API key, so scripts and other clients can call the API as
them without a session. A request sending `Authorization: Bearer <api_key>`
is that user, with exactly the access they'd have when signed in.

- A key is generated for each user when they're created; there's no way to
  choose, rotate, or revoke one.
- Keys are stored as-is, not hashed, so the user can see theirs again on the
  Settings page at any time.
- Only the owner sees their key: it's in `/api/me` and nowhere else.

## List

| Field | Type | Notes |
| --- | --- | --- |
| id | integer | |
| name | string | required |
| created_by | user id | creator; never null |
| shared | boolean | default `true` |
| visible_to | set of users | only meaningful when `shared = false`; requests send user-id arrays, every list response includes the users as `{ id, name }` |
| groups | set of groups | the groups this list offers; requests send id arrays, every list response includes them as `{ id, name }` |
| stores | set of stores | the stores this list offers; same shape as `groups` |

A list's `groups` and `stores` decide which ones it offers for tagging and
filtering its items — nothing more. They don't change an item's own groups
and stores, which may include ones the list doesn't offer, and they don't
decide which items can be on the list. A list with none chosen offers none:
a new group or store is offered only by the lists it's added to. Both sets
replace wholesale on update, like `visible_to`.

### Sharing rules

- `shared = true` (default): every authenticated user can view and edit the
  list and its entries. The creator is implicitly included.
- `shared = false`: only the creator and the users in `visible_to` can view or
  edit. The creator is always implicitly included even if not in `visible_to`.
- A list invisible to a requester is indistinguishable from one that does not
  exist: invisible lists return `404`, never `403`.
- The creator is never stored in `visible_to`; a new restricted list with an
  empty `visible_to` is visible to the creator alone.
- Every `visible_to` id must reference an existing user, otherwise `422`.

## Item

The household's catalogue of things to buy — "Milk", "Oat milk" — independent
of any list. An item is put on lists through list entries (below).

| Field | Type | Notes |
| --- | --- | --- |
| id | integer | |
| name | string | required; unique ignoring case ("milk" and "Milk" are one item) |
| quantity | decimal | defaults to `1`; always > 0 |
| purchased | boolean | default `false` |
| notes | text or `null` | free text, at most 1000 characters; trimmed, and blank is stored as `null` |
| groups | set of groups | optional; requests send id arrays, responses include `id` + `name` |
| stores | set of stores | optional; requests send id arrays, responses include `id` + `name` |

- Everything about an item belongs to it, not a list: changing its name,
  quantity, purchase state, notes, groups, or stores changes it on every
  list it's on. Buying Milk for "Weekly" marks it bought on "Costco" too.
- Purchase state is a plain toggle; there is no purchased timestamp and no
  automatic clearing.
- Quantity, purchase state, and notes are returned only as part of a list
  entry (below); search results and recipes show just the item's name,
  groups, and stores.
- `groups` and `stores` are many-to-many. Updates replace the whole set (like
  `visible_to`); an empty set removes all associations.
- Items are never deleted through the API. Removing an item from a list, or
  deleting the list, leaves the item in the catalogue so it can be added
  again.
- **Visibility:** an item is visible to a user if it's on at least one list
  they can see, or on no list at all. Deleted lists don't count: an item
  only on deleted lists is on no list. An item that only appears on
  restricted lists you can't see doesn't exist for you.

## List entry

An item on a list: what makes the list "Weekly groceries" contain Milk.
It holds nothing of its own; how much, whether it's bought, and notes are
the item's.

| Field | Type | Notes |
| --- | --- | --- |
| list_id | list id | required |
| item_id | item id | required; an item is on a list at most once |

- Putting an item on a list, or taking it off, leaves its quantity and
  notes as they are; taking it off its last list keeps them too.
- An entry's access follows its list: access to the list is access to all
  its entries, and to their items' names, groups, and stores.
- Over the API an entry is one flat object — its item's fields plus the list:
  `{ id, list_id, name, quantity, purchased, notes, groups, stores }`, where `id` is
  the item's id.

## Item events (audit log)

Every change to an item, and every time it's put on or taken off a list,
is recorded as an immutable event, against the list it was made through:

| Field | Type | Notes |
| --- | --- | --- |
| id | integer | |
| item_id | item id | |
| list_id | list id or `null` | the list the change was made through; decides who may see the event. `null` only for events recorded before lists were tracked on events |
| actor_id | user id | who performed the change |
| actor | `{ id, name }` or `null` | the actor as the user directory shows them; `null` once that user is deleted |
| action | `created` \| `updated` \| `deleted` | `created`: put on the list; `deleted`: taken off it |
| changes | object | field-by-field before → after for changed fields (see below) |
| at | timestamp | when it happened |

An event is visible to whoever can see its list, so a rename made through
"Weekly" shows in the item's history only for people who can see "Weekly".
Events whose list is deleted or unknown remain in the database but are no
longer reachable over HTTP.

- `created` records the item's values as it went on the list; `updated`
  records only the fields that actually changed (`name`, `quantity`,
  `purchased`, `notes`, `groups`, `stores`), each as `{ from, to }`, so a purchase toggle is visible
  in the log as e.g. `purchased: { from: false, to: true }`; `deleted`
  records the item's values as it came off the list.
- Events are append-only and outlive their entry, their actor, and their
  list: the `item_id`/`actor_id`/`list_id` columns are deliberately
  unconstrained so audit history survives any deletion. A no-op update
  changes nothing and records no event.
- `changes` records `groups`/`stores` as sorted names (human-readable, and
  stable against pivot row order).
- The log is read-only over HTTP; nothing in the API can write events directly.
- Auditing covers items and entries only. Lists, groups, and stores have no
  event log; their creator is still recorded on lists.

## Group

| Field | Type | Notes |
| --- | --- | --- |
| id | integer | |
| name | string | unique |

A loose category for items (aisle, department, household section). Optional on
every item. Deleting a group removes it from its items and lists; the items,
their entries, and the lists survive.

## Store

| Field | Type | Notes |
| --- | --- | --- |
| id | integer | |
| name | string | unique |

Where an item is available. Optional on every item. Deleting a store removes
it from its items and lists.

## Filter semantics

A list's entries may be listed with optional filters. Filters are conjunctive
and apply only to the associated attribute — stores, groups, and purchase
state are all the item's. On a list, an item's stores and groups
count only where the list offers them: an item tagged only with stores the
list doesn't offer is untagged as far as that list's store filter is
concerned (and likewise for groups), matching what its row shows. Search
(`search.md`), which has no list, uses all of an item's tags.

- **Store filter (`store = X`)**: an item matches if `X` is among its stores
  **or it has no stores**. Filtering by `X` hides items whose stores exclude
  `X` and aren't empty. Rationale: associating an item with a store declares
  "only available here"; it must not make the item disappear when no store is
  chosen, and must hide it when shopping elsewhere.
- **Group filter (`group = Y`)**: same rule — items with group `Y` or no
  groups match; items whose groups exclude `Y` and aren't empty are hidden.
- **Purchased filter (`purchased = true|false`)**: exact match on the flag.
- **Recipe filter (`recipe = R`)**: only the items in recipe `R`
  (`recipes.md`), whatever list the recipe is on.

Combining filters, e.g. `store = X&group = Y`: item must (store X or null)
**and** (group Y or null).

## Recipe

Named sets of catalogue items; see `recipes.md`.

## Access summary

| Actor | Can do |
| --- | --- |
| Unauthenticated | log in, nothing else |
| Holder of a user's API key | everything that user can do over `/api` |
| Any authenticated user | view/edit shared lists and their entries, visible items, groups, stores |
| Creator / member of a restricted list | additionally view/edit that list, its entries, and their items |
| Operator (CLI only) | create/delete users, reset passwords |