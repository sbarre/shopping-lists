# Routes

The HTTP contract. All endpoints are JSON under `/api`; the web UI consumes
the same endpoints (session cookie authentication), and other clients may
authenticate with a user's API key instead (see below).

Items, groups, and stores are always returned alphabetically by name,
ignoring case ("apples" before "Bananas") — in their own endpoints, inside
other responses, and on every page. Lists are newest first; audit events are
newest first.

## Auth

| Method | Path | Behavior |
| --- | --- | --- |
| POST | `/api/login` | `{ email, password }` → `204` and session cookie; `422` on bad credentials or unknown account |
| POST | `/api/logout` | Destroys the session → `204` |
| GET | `/api/me` | Current user (`id`, `name`, `email`, `api_key`, timestamps; never the password) → `200`; `401` when unauthenticated |

Login accepts email and password only — no remember-me. A successful login
establishes the session cookie that authenticates every later `/api`
request; logout destroys it. Household devices stay signed in: the session
survives browser restarts and remains valid for roughly ten years of
inactivity, though an explicit logout ends it immediately.

Any `/api` request may instead authenticate with `Authorization: Bearer
<api_key>` (see `models.md`). A request that sends a bearer token is
authenticated by it alone: an unknown key → `401`, even alongside a valid
session cookie. Without one, the session cookie applies as above.

## Users

| Method | Path | Behavior |
| --- | --- | --- |
| GET | `/api/users` | Every user as `{ id, name }`, ordered by name, including the caller (`200`) |

A read-only directory for choosing `visible_to`; it never exposes emails.
Users are created and removed only via the CLI (see `README.md`).

## Lists

| Method | Path | Behavior |
| --- | --- | --- |
| GET | `/api/lists` | Lists visible to the caller, newest first, each with its `items_count` (`200`) |
| POST | `/api/lists` | `{ name, shared?, visible_to?, groups?, stores? }` → `201` with the created list |
| GET | `/api/lists/{list}` | One list with its entries as `items`, alphabetically (`200`); `404` if invisible or missing |
| PATCH | `/api/lists/{list}` | `{ name?, shared?, visible_to?, groups?, stores? }` → `200`; `404` if invisible |
| DELETE | `/api/lists/{list}` | Deletes the list (kept, with its entries, for a later restore — see `models.md` § Deleting) → `204`; its items stay in the catalogue; `404` if invisible |

Every list response includes `visible_to` as `{ id, name }` entries, the same
shape as `/api/users` — users never see each other's email.
In requests, `visible_to` is an array of user ids, replacing the previous set
wholesale; an unknown id is a validation error (`422`).
It is only accepted when `shared = false`; sending it alongside
`shared = true` is a validation error (`422`). Setting `shared = true` leaves
`visible_to` untouched but inert.

Every list response also includes the list's `groups` and `stores` as
`{ id, name }` entries, alphabetically. In requests they're id arrays that
replace the previous sets wholesale (`[]` clears them); an unknown id is a
validation error (`422`).

## Items

Items are addressed through the list they're on; `{item}` is the item's id.
Every response below is an entry in the flat shape from `models.md`.

| Method | Path | Behavior |
| --- | --- | --- |
| GET | `/api/lists/{list}/items` | The list's entries, alphabetically (`200`); `404` if the list is invisible |
| POST | `/api/lists/{list}/items` | `{ name, quantity?, groups?, stores? }` → puts the item on the list to buy; `404` if the list is invisible |
| PATCH | `/api/lists/{list}/items/{item}` | Any of `{ name?, quantity?, purchased?, notes?, groups?, stores? }` → `200`; `404` if the list is invisible or the item isn't on it |
| DELETE | `/api/lists/{list}/items/{item}` | Takes the item off the list → `204`; the item stays in the catalogue; `404` as for `PATCH` |
| GET | `/api/items` | Free-text search over the catalogue → `200`; see `search.md` |

- **Adding is by name.** `POST` looks the name up in the catalogue, ignoring
  case and surrounding whitespace. A new name creates the item (with any
  `groups`/`stores` sent) and puts it on the list → `201`. An existing item
  that isn't on the list is put on it → `201`; one that is on it is marked
  to buy → `200`. Either way the item is marked to buy, on every list it's
  on; a sent `quantity` is set on the item (otherwise it keeps its own), and
  `groups`/`stores` are ignored for an item that already existed. Adding
  never creates a second item or a second entry.
- `PATCH` changes the item, so every field applies on every list it's on;
  the list only decides access. `notes: null` or blank notes clear them; notes over 1000 characters
  → `422`.
  Renaming to another item's name (ignoring case) → `422` on `name`.
- `PATCH` is the purchase toggle: `{ "purchased": true }`. The toggle is
  idempotent — toggling to the current state is a no-op that still returns
  `200`.
- `groups: []` / `stores: []` clears the associations.
- `groups`/`stores` replace the previous sets wholesale; every id must
  reference an existing record, otherwise `422`. A `quantity` must be a number
  greater than 0; otherwise `422`.

## Item events

| Method | Path | Behavior |
| --- | --- | --- |
| GET | `/api/items/{item}/events` | The item's history across the lists the caller can see, newest first, each event with its `actor` and `list` `{ id, name }` (`200`); `404` if the item is invisible |
| GET | `/api/events` | Activity across every visible list, newest first: at most 100 events, each with `actor`, `item` `{ id, name }`, and `list` `{ id, name }` (`200`). `?before=<event id>` returns the next 100 older events |

Visibility follows each event's list (see `models.md`).

Read-only. No endpoint creates, modifies, or deletes events; every mutation
endpoint above records events itself (see `models.md`).

## Groups & stores

Identical CRUD shape for each:

| Method | Path | Behavior |
| --- | --- | --- |
| GET | `/api/groups`, `/api/stores` | All records (`200`), alphabetically ignoring case |
| POST | `/api/groups`, `/api/stores` | `{ name }` → `201`; duplicate name → `422` |
| PATCH | `/api/groups/{group}`, `/api/stores/{store}` | `{ name? }` → `200`; another record's name → `422` (keeping its own name is fine) |
| DELETE | `/api/groups/{group}`, `/api/stores/{store}` | Deletes and disassociates its items → `204` |

Accessible to any authenticated user.

## Item listing & filters

`GET /api/lists/{list}/items` accepts optional query filters per
`models.md` (filter semantics): `store`, `group`, `purchased`, `recipe`. All
filters are conjunctive; the store/group filters pass through items with no
association. A filter value that doesn't decode or names no such record is
dropped, as if it weren't given; a recipe the user can't see is a `422` on
`recipe`.

## Web pages

The web UI is a thin Inertia client over the endpoints above:

| Method | URL | Purpose |
| --- | --- | --- |
| GET | `/` | Home: the caller's visible lists (see `ui.md`) |
| GET | `/lists/new` | New list form, with the other users as restriction choices and every group and store to choose from |
| GET | `/lists/{list}` | List detail with its items, the list's own groups and stores (what the edit sheet and filters offer), and the remembered `storeFilter` and `groupFilter` (an id, or `null`) |
| PUT | `/store-filter` | `{ store }` → remember that store on this device and redirect back; unknown store → back with a `store` error |
| DELETE | `/store-filter` | Forget the remembered store and redirect back |
| PUT | `/group-filter` | `{ group }` → remember that group on this device and redirect back; unknown group → back with a `group` error |
| DELETE | `/group-filter` | Forget the remembered group and redirect back |
| GET | `/lists/{list}/edit` | Edit list form, pre-filled with name, sharing, `visibleTo` ids, and the list's group and store ids, with every group and store to choose from |
| GET | `/activity` | The newest page of `/api/events` |
| GET | `/settings` | Groups and stores, each alphabetically, for managing them; the caller's API key comes from `/api/me` |
| GET | `/login` | Login form; logged-in users are sent to `/` |
| POST | `/login` | Authenticate → intended page, else `/`; bad credentials redirect back with an `email` error |
| POST | `/logout` | End the session → redirect to `/login` |

Every page except `/login` requires a session: a guest is redirected to
`/login` and returned to the page they originally wanted after logging in.
A list page for an invisible or missing list renders the `404` error page.
Pages only render data; every write to app data goes through the `/api`
endpoints. The store and group filters are per-device preferences, not app
data: each lives in an encrypted cookie (`store_filter`, `group_filter`)
that lasts as long as browsers allow (400 days) and is set and cleared by
the web routes above. A remembered store or group that no longer exists is
`null`.

## Recipes

Recipes, their API, and their pages are specified in `recipes.md`.

## MCP

`POST /api/mcp` is the MCP server agents connect to with an API key. Its
protocol, tools, and errors are specified in `mcp_server.md`.

## Error contract

| Condition | Response |
| --- | --- |
| Unauthenticated request to any `/api/*` endpoint except `/api/login` | `401` |
| Resource missing **or invisible** to the caller | `404` |
| Validation failure (name required, non-positive quantity, unknown group/store/user id, `visible_to` misuse, duplicate group/store name, renaming an item to another item's name) | `422` with per-field messages |

Invisible-resource `404`s never reveal that the resource exists.