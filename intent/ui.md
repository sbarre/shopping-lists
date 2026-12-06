# UI — Screens

The web UI is a thin, mobile-first Inertia client over the same behavior as
the API. Every screen below mirrors endpoints in `routes.md`; nothing in the
UI may exist that isn't reachable via the API. Pages render data from
server-side props; every write to app data goes through `/api`. The one
exception is the store filter, a per-device preference (see `routes.md`).

## Design posture

- **Mobile-first.** One column, large tap targets, thumb-reachable primary
  actions. It will be used standing in a store, on a phone.
- **Neo-brutalist, earth-toned.** Thick ink borders, hard offset shadows, no
  rounded corners; kraft/umber/moss palette with readable contrast. IBM Plex
  throughout: Serif for headings, Sans for text, Mono for code. Tokens and
  shared classes (`card`, `field`, `btn-*`, `badge`) live in `app.css`.
- **Stack navigation, no tabs.** Home → list → item sheet. Settings hangs
  off the home header.
- **Shared props over fetching.** Inertia pages render server-side with props
  loaded by handlers that reuse the same model logic the API handlers use
  (`List::is_visible_to`, etc.) — one source of truth, no internal HTTP hop.
- **Optimistic where it's safe.** The quick, repeatable changes — ticking an
  item, renaming or deleting a group or store — update the screen
  immediately; on failure the change is reverted and the API's error message
  is shown inline. Everything else waits for the server before the screen
  changes: adding anything (the new record's id comes from the server),
  saving or deleting from the item sheet, list forms, and the store filter
  (a cookie the server sets). Failures there leave the screen as it was, with
  the error shown inline.
- **Footer.** Every signed-in page ends with a footer linking to Activity
  (screen 8).
- **No real-time.** Changes made by other household members appear on next
  load/refresh; live sync is out of scope.

## Screens

### 1. Login — `/login`

The app's name as the heading, then an email + password form, inline field
errors, and a single "Sign in" button.
Mirrors `POST /api/login`.

### 2. Home — `/`

- The signed-in user's visible lists, newest first, each row showing its
  name, its item count ("1 item" / "4 items"), and a "Private" badge when the
  list is restricted.
- "New list" button.
- Header: app name, settings link, sign out.

The app's name is `APP_NAME` from the environment, shared with every page as
the `name` prop; no page hard-codes it.
- Mirrors `GET /api/lists`.

### 3. List detail — `/lists/{list}`

- Item rows, alphabetical ignoring case: purchase checkbox, name, quantity
  (shown as `×N` only when it isn't 1), and the item's group and store
  names. Bought items are struck through.
- **Purchase toggle:** the row checkbox is the only purchase control. It
  calls `PATCH /api/items/{item}` with `purchased`, optimistically.
- **Add item:** a persistent input at the top for a name and an optional
  quantity; groups and stores are only set from the item sheet. While typing,
  a typeahead shows matching existing items with their list (per
  `search.md`); picking one opens that item (its sheet here, or its list)
  instead of creating a duplicate. After adding — by Enter or "Add" — the
  fields clear and focus returns to the name input, with the phone keyboard
  still up, so the next item can be typed straight away. A failed add keeps
  the typed text and the focus, with the error shown.
- **Filters**, applied to the loaded items with the API's filter semantics
  (`models.md`), conjunctively:
  - store: chosen in the header (below);
  - status: a segmented control — All / To buy / Bought;
  - text: a filter-as-you-type input over item names (per `search.md`).
  There is no group filter in the UI. Filters apply live, so an item that
  stops matching (checked off under "To buy") leaves the view at once.
  Status and text start cleared on every visit. When items exist but none
  match, the list says so; "Clear filters" resets status and text, and the
  store is cleared only from its header button.
- **Item sheet:** tapping an item's name opens a bottom sheet with name,
  quantity, group and store checkboxes, and a footer with "Save", "Delete"
  (with confirmation), and "History" (screen 6). Mirrors `PATCH` / `DELETE
  /api/items/{item}`.
- Header: back to home, list name, the store filter, "Edit" (→ screen 5).
- **Store filter:** an "Any store" dropdown while no store is chosen (hidden
  when there are no stores). Choosing a store turns it into a button showing
  the store's name and "×"; clicking it clears the filter. The choice is
  remembered on this device for every list and every visit until cleared —
  it's where you're shopping, not a property of one list. A store that has
  since been deleted counts as no filter.
- Mirrors `GET /api/lists/{list}` and the item endpoints.

### 4. New list — `/lists/new`

- Name field and a "Share with everyone" toggle (on by default); when off, a
  checkbox list of the other users (`visible_to`). The creator is never in
  that list — they always see their own lists.
- Mirrors `POST /api/lists`.

### 5. Edit list — `/lists/{list}/edit`

- Same form as screen 4, pre-filled; plus a "Delete list" action at the
  bottom, with a confirmation warning that its items go with it.
- Mirrors `PATCH` / `DELETE /api/lists/{list}`.

### 6. Item history — inside the item sheet

- Opened from a "History" button in the item sheet's footer, which switches
  the sheet to the history; "Back" returns to the edit form. Loaded when
  opened, not with the page.
- The item's audit trail, newest first, read-only. Each entry says who, what,
  and how long ago — "Sam marked this bought · 2h ago":
  - who: the actor's name, or "A former user" once that account is deleted;
  - what: `created` → "added this"; `updated` → each changed field, joined
    with "and": purchased → "marked this bought" / "marked this not bought",
    name → "renamed it from X to Y", quantity → "changed the quantity from X
    to Y", groups/stores → "set the groups to A, B" or "cleared the groups";
  - when: "just now" under a minute, then "Nm ago", "Nh ago", "Nd ago" up to
    a week, then the date; the exact time is available on hover.
- Mirrors `GET /api/items/{item}/events`.

### 7. Settings — `/settings`

- Two sections, Groups and Stores, each a name list (alphabetical, ignoring
  case) with add, rename, and delete. Deleting confirms first and says what
  happens: items keep existing and only lose that tag.
- Mirrors the groups/stores CRUD endpoints.

### 8. Activity — `/activity`

- Everything that happened to items across the lists you can see, newest
  first, including deleted items. Each entry shows the item's name (a link to
  its list), the list's name, and the same who/what/when sentence as the item
  history (screen 6).
- Shows the newest 100; "Load older" appends the next 100 and disappears
  once there's nothing older. "No activity yet." when empty.
- Header: back to home, "Activity".
- Mirrors `GET /api/events`.

### 9. Error page

Status code and message for errors such as `404`.

## Not screens (deliberately)

- **Sign out** — a header action, not a page.
- **User management** — operator-only via the `laravel` console; never in
  the UI. Screens 4/5 show the restriction checkboxes from the same
  directory as `GET /api/users`, minus the current user.
- **Authentication extras** — no registration, no password reset, no email
  verification flows.
