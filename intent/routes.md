# Routes

The HTTP contract. All endpoints are JSON under `/api`; the web UI consumes
the same endpoints (session cookie authentication throughout).

Items, groups, and stores are always returned alphabetically by name,
ignoring case ("apples" before "Bananas") — in their own endpoints, inside
other responses, and on every page. Lists are newest first; audit events are
newest first.

## Auth

| Method | Path | Behavior |
| --- | --- | --- |
| POST | `/api/login` | `{ email, password }` → `204` and session cookie; `422` on bad credentials or unknown account |
| POST | `/api/logout` | Destroys the session → `204` |
| GET | `/api/me` | Current user (`id`, `name`, `email`, timestamps; never the password) → `200`; `401` when unauthenticated |

Login accepts email and password only — no remember-me. A successful login
establishes the session cookie that authenticates every later `/api`
request; logout destroys it. Household devices stay signed in: the session
survives browser restarts and remains valid for roughly ten years of
inactivity, though an explicit logout ends it immediately.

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
| POST | `/api/lists` | `{ name, shared?, visible_to? }` → `201` with the created list |
| GET | `/api/lists/{list}` | One list with its items, alphabetically (`200`); `404` if invisible or missing |
| PATCH | `/api/lists/{list}` | `{ name?, shared?, visible_to? }` → `200`; `404` if invisible |
| DELETE | `/api/lists/{list}` | Deletes the list and its items → `204`; `404` if invisible |

Every list response includes `visible_to` as `{ id, name }` entries, the same
shape as `/api/users` — users never see each other's email.
In requests, `visible_to` is an array of user ids, replacing the previous set
wholesale; an unknown id is a validation error (`422`).
It is only accepted when `shared = false`; sending it alongside
`shared = true` is a validation error (`422`). Setting `shared = true` leaves
`visible_to` untouched but inert.

## Items

| Method | Path | Behavior |
| --- | --- | --- |
| GET | `/api/lists/{list}/items` | Items of the list, alphabetically (`200`); `404` if the list is invisible |
| POST | `/api/lists/{list}/items` | `{ name, quantity?, groups?, stores? }` → `201`; `404` if the list is invisible |
| PATCH | `/api/items/{item}` | Any of `{ name?, quantity?, purchased?, groups?, stores? }` → `200`; `404` if item or its list is invisible |
| DELETE | `/api/items/{item}` | Deletes the item → `204`; `404` if item or its list is invisible |
| GET | `/api/items` | Free-text item search with `group`/`store` filters → `200`; see `search.md` |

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
| GET | `/api/items/{item}/events` | Audit history, newest first, each event with its `actor` (`200`); `404` if item or its list is invisible |
| GET | `/api/events` | Activity across every visible list, newest first: at most 100 events, each with `actor`, `item` `{ id, name }`, and `list` `{ id, name }` (`200`). `?before=<event id>` returns the next 100 older events |

A deleted item's `name` in the activity feed is the one recorded when it was
deleted. Visibility follows the event's list (see `models.md`).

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
`models.md` (filter semantics): `store`, `group`, `purchased`. All filters are
conjunctive; the store/group filters pass through items with no association.

## Web pages

The web UI is a thin Inertia client over the endpoints above:

| Method | URL | Purpose |
| --- | --- | --- |
| GET | `/` | Home: the caller's visible lists (see `ui.md`) |
| GET | `/lists/new` | New list form, with the other users as restriction choices |
| GET | `/lists/{list}` | List detail with its items, all groups and stores for the edit sheet, and the remembered `storeFilter` (a store id, or `null`) |
| PUT | `/store-filter` | `{ store }` → remember that store on this device and redirect back; unknown store → back with a `store` error |
| DELETE | `/store-filter` | Forget the remembered store and redirect back |
| GET | `/lists/{list}/edit` | Edit list form, pre-filled with name, sharing, and `visibleTo` ids |
| GET | `/activity` | The newest page of `/api/events` |
| GET | `/settings` | Groups and stores, each alphabetically, for managing them |
| GET | `/login` | Login form; logged-in users are sent to `/` |
| POST | `/login` | Authenticate → intended page, else `/`; bad credentials redirect back with an `email` error |
| POST | `/logout` | End the session → redirect to `/login` |

Every page except `/login` requires a session: a guest is redirected to
`/login` and returned to the page they originally wanted after logging in.
A list page for an invisible or missing list renders the `404` error page.
Pages only render data; every write to app data goes through the `/api`
endpoints. The store filter is a per-device preference, not app data: it
lives in an encrypted `store_filter` cookie that lasts as long as browsers
allow (400 days) and is set and cleared by the web routes above.

## Error contract

| Condition | Response |
| --- | --- |
| Unauthenticated request to any `/api/*` endpoint except `/api/login` | `401` |
| Resource missing **or invisible** to the caller | `404` |
| Validation failure (name required, non-positive quantity, unknown group/store/user id, `visible_to` misuse, duplicate name) | `422` with per-field messages |

Invisible-resource `404`s never reveal that the resource exists.