# Models

The data contract. Attribute lists define storage and the API wire format
(field names below are the JSON keys); rules below define behavior. Users,
lists, and items also carry `created_at` / `updated_at` timestamps.

## User

| Field | Type | Notes |
| --- | --- | --- |
| id | integer | |
| name | string | |
| email | string | unique; login identifier |
| email_verified_at | timestamp | set for operator-created users; unused by the app |
| password | string | local credential, never returned by the API |

No roles. Every authenticated user has identical capabilities: they see and can
edit every list visible to them.

## List

| Field | Type | Notes |
| --- | --- | --- |
| id | integer | |
| name | string | required |
| created_by | user id | creator; never null |
| shared | boolean | default `true` |
| visible_to | set of users | only meaningful when `shared = false`; requests send user-id arrays, every list response includes the users as `{ id, name }` |

### Sharing rules

- `shared = true` (default): every authenticated user can view and edit the
  list and its items. The creator is implicitly included.
- `shared = false`: only the creator and the users in `visible_to` can view or
  edit. The creator is always implicitly included even if not in `visible_to`.
- A list invisible to a requester is indistinguishable from one that does not
  exist: invisible lists return `404`, never `403`.
- The creator is never stored in `visible_to`; a new restricted list with an
  empty `visible_to` is visible to the creator alone.
- Every `visible_to` id must reference an existing user, otherwise `422`.

## Item

| Field | Type | Notes |
| --- | --- | --- |
| id | integer | |
| list_id | list id | required; an item belongs to exactly one list |
| name | string | required |
| quantity | decimal | required on create, defaults to `1`; always > 0 |
| purchased | boolean | default `false` |
| groups | set of groups | optional; an item may belong to many groups; requests send id arrays, responses include `id` + `name` |
| stores | set of stores | optional; an item may belong to many stores; requests send id arrays, responses include `id` + `name` |

- Purchase state is a plain toggle; there is no purchased timestamp and no
  automatic clearing.
- An item's access follows its list: access to the list is access to all its
  items.
- `groups` and `stores` are many-to-many: an item may belong to any number of
  groups or stores. Updates replace the whole set (like `visible_to`); an
  empty set removes all associations.

## Item events (audit log)

Every mutation of an item is recorded as an immutable event:

| Field | Type | Notes |
| --- | --- | --- |
| id | integer | |
| item_id | item id | outlives the item (see below) |
| list_id | list id or `null` | the item's list; decides who may see the event, even after the item is gone. `null` only for events whose item was already deleted when the column was introduced |
| actor_id | user id | who performed the change |
| actor | `{ id, name }` or `null` | the actor as the user directory shows them; `null` once that user is deleted |
| action | `created` \| `updated` \| `deleted` | |
| changes | object | field-by-field before → after for changed fields (see below) |
| at | timestamp | when it happened |

An event is visible to whoever can see its list. The per-item events
endpoint 404s once the item is gone, but its events stay visible in the
activity feed for as long as their list exists. Events whose list is deleted
or unknown remain in the database but are no longer reachable over HTTP.

- `created` records the item's initial field values; `updated` records only
  the fields that actually changed, each as `{ from, to }` — including
  `purchased`, so a purchase toggle is visible in the log as e.g.
  `purchased: { from: false, to: true }`; `deleted` records the item's final
  values.
- Events are append-only and outlive their item, their actor, and their
  list: the `item_id`/`actor_id`/`list_id` columns are deliberately
  unconstrained so audit history survives any deletion. A no-op update changes nothing and records
  no event.
- `changes` records `groups`/`stores` as sorted names (human-readable, and
  stable against pivot row order).
- The log is read-only over HTTP; nothing in the API can write events directly.
- Auditing covers items only. Lists, groups, and stores have no event log;
  their creator is still recorded on lists.

## Group

| Field | Type | Notes |
| --- | --- | --- |
| id | integer | |
| name | string | unique |

A loose category for items (aisle, department, household section). Optional on
every item. Deleting a group removes it from its items; the items and lists
survive.

## Store

| Field | Type | Notes |
| --- | --- | --- |
| id | integer | |
| name | string | unique |

Where an item is available. Optional on every item. Deleting a store removes
it from its items.

## Filter semantics

Items may be listed with optional filters. Filters are conjunctive and apply
only to the associated attribute:

- **Store filter (`store = X`)**: an item matches if `X` is among its stores
  **or it has no stores**. Filtering by `X` hides items whose stores exclude
  `X` and aren't empty. Rationale: associating an item with a store declares
  "only available here"; it must not make the item disappear when no store is
  chosen, and must hide it when shopping elsewhere.
- **Group filter (`group = Y`)**: same rule — items with group `Y` or no
  groups match; items whose groups exclude `Y` and aren't empty are hidden.
- **Purchased filter (`purchased = true|false`)**: exact match on the flag.

Combining filters, e.g. `store = X&group = Y`: item must (store X or null)
**and** (group Y or null).

## Access summary

| Actor | Can do |
| --- | --- |
| Unauthenticated | log in, nothing else |
| Any authenticated user | view/edit shared lists, items, groups, stores |
| Creator / member of a restricted list | additionally view/edit that list and its items |
| Operator (CLI only) | create/delete users, reset passwords |