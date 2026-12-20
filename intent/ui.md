# UI — Screens

The web UI is a thin, phone-first Inertia client over the same behavior as
the API. Every screen below mirrors endpoints in `routes.md`; nothing in the
UI may exist that isn't reachable via the API. Pages render data from
server-side props; every write to app data goes through `/api`. The one
exception is the store and group filters, per-device preferences (see
`routes.md`).

## Design posture

- **Phone-first.** One column, large tap targets, thumb-reachable primary
  actions. It will be used standing in a store, on a phone. The one
  exception is the list page on wide screens (1024px and up), which uses the
  room for columns (screen 3, Wide screens).
- **Neo-brutalist, earth-toned.** Thick ink borders, hard offset shadows, no
  rounded corners; kraft/umber/moss palette with readable contrast. Lists'
  accent is moss green; recipes' is terracotta (`clay`) — the "New recipe"
  button, the recipe page's Save, and a chosen recipe filter. A chosen store
  filter is a muted blue (`denim`). IBM Plex
  throughout: Serif for headings, Sans for text, Mono for code. Tokens and
  shared classes (`card`, `field`, `btn-*`, `badge`) live in `app.css`.
  Icons are Heroicons, always the 24px solid set
  (`@heroicons/react/24/solid`), sized with Tailwind classes and coloured by
  the text colour. They're `aria-hidden` beside a text label; an icon-only
  control carries an `aria-label`.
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
  saving or deleting from the item sheet, list forms, and the store and
  group filters (cookies the server sets). Failures there leave the screen
  as it was, with the error shown inline.
- **Footer.** Every signed-in page ends with a footer linking to Activity
  (screen 8).
- **Nav bar.** A signed-in page's own tools can sit in a bar fixed to the
  bottom of the screen, their controls centred in one row. For now only the
  list page (screen 3) has one, and on wide screens it becomes that page's
  sidebar instead. The page leaves room below its content so the bar never
  covers the last item or the footer.
- **Phone-sized.** No page is wider than a phone screen (the list page's
  wide-screen columns aside: its list column still is), and text fields
  and dropdowns use 16px text — below that, phones zoom in when one is
  focused and stay zoomed.
- **Polling, not real-time.** The list page (screen 3) picks up other
  household members' changes by fetching its items again (`GET
  /api/lists/{list}`) as soon as it appears, every 15 seconds while it's
  visible, and at once when it becomes visible again (tab switched back,
  phone unlocked); nothing is fetched while it's hidden. The fresh items
  replace the page's own, unless one of the user's own changes started or
  finished while the fetch was out, or is still being saved: then that
  fetch is dropped and the next one catches up, so a refresh never undoes
  what the user just did. Refreshes wait while the bulk sheet is open and
  run as soon as it closes. A failed fetch is ignored; if the list is no
  longer available (`404`) or the user has been signed out (`401`), the
  page says "This list is no longer available." or "You've been signed out.
  Reload to sign in." and stops refreshing. Other pages show the server's
  data as of their visit; Home also reloads it when reached by going back
  or forward. Push/websockets are out of scope.

## Screens

### 1. Login — `/login`

The app's name as the heading, then an email + password form, inline field
errors, and a single "Sign in" button.
Mirrors `POST /api/login`.

### 2. Home — `/`

- The signed-in user's visible lists, newest first, each row showing its
  name, its item count ("1 item" / "4 items"), and a "Private" badge when the
  list is restricted.
- "New list" button, below the lists.
- Recipes, below "New list": the visible recipes, then a "New recipe"
  button below them (see `recipes.md`).
- Header: app name and a settings link (a cog-8-tooth icon, labelled
  "Settings").
- Mirrors `GET /api/lists`.

The app's name is `APP_NAME` from the environment, shared with every page as
the `name` prop; no page hard-codes it.

### 3. List detail — `/lists/{list}`

- Item rows, items to buy first and bought items after, each part
  alphabetical ignoring case; ticking an item moves it down among the bought
  ones at once, and unticking moves it back. Each row: purchase checkbox,
  name, quantity (shown as `×N` only when it isn't 1), a document-text icon
  after them when the item has notes, the names of the
  item's groups and stores that this list offers (others are left out), and
  an edit button (a pencil-square icon, labelled "Edit <name>") at the
  right, vertically centred. Bought items are struck through. While an
  item is open in the item sheet, its row is tinted ochre, so it's plain
  which one is being edited.
- **Purchase toggle:** the row's checkbox toggles the item bought / not
  bought. Its tap area is the row's full height plus the padding either side
  of the checkbox, for easy tapping on a phone; tapping the name or tags
  doesn't toggle it. Unticking a bought item takes effect at once. Ticking
  an item to buy waits 1.5 seconds, so a mis-tap can be undone: the
  checkbox ticks and the name is struck through straight away, and a band a
  shade darker than the row (kraft over paper) fills the row from right to
  left over those seconds, fast at first and slowing as it ends — shown
  still, without filling, for anyone who prefers reduced motion. Tapping the checkbox again before the time is up
  cancels it, and nothing is saved or recorded. When the time is up the
  item is marked bought, and under "To buy" it leaves the view. If the row
  goes away before then (the page is left, or a filter hides it), the tick
  is saved straight away. Either way the change calls `PATCH
  /api/lists/{list}/items/{item}` with `purchased`, optimistically.
- **Notes drawer:** for an item with notes, tapping the rest of its row
  (name, quantity, tags) opens a drawer directly below the row showing the
  notes, line breaks kept; tapping again closes it. It slides open and shut
  over about 200ms (instantly for anyone who prefers reduced motion), and
  while closed it's out of reach of the keyboard and screen readers. Each
  row's drawer opens on its own, and all start closed. For an item without
  notes, that tap does nothing.
- **Add item:** a persistent input at the top for a name and an optional
  quantity; groups and stores are only set from the item sheet. Adding a
  name the household already uses puts that item on the list (or marks it to
  buy again if it's bought here) — never a second copy. While typing, a
  typeahead suggests matching catalogue items, marking those already on
  this list to buy (per `search.md`); picking one adds it the same way,
  except that picking one already to buy here adds nothing. Picking any
  suggestion clears the name input at once. After adding — by Enter, "Add",
  or picking a suggestion — the fields clear and focus returns to the name
  input, with the phone keyboard still up, so the next item can be typed
  straight away. A failed add keeps the typed text (if it was typed) and
  the focus, with the error shown. A new or newly-to-buy item takes its place among the
  items to buy.
- **Filters**, applied to the loaded items with the API's filter semantics
  (`models.md`), conjunctively:
  - store: chosen in the nav bar (below);
  - recipe: chosen in the nav bar (below), showing only the recipe's items;
  - status: a segmented control — To buy / Bought / All, on "To buy" to
    start;
  - text: a filter-as-you-type input over item names (per `search.md`),
    with an x-circle button inside it (labelled "Clear name filter") while
    it has text; tapping it empties the input and returns focus to it.
    The browser's own clear button is hidden.
  Filters apply live, so an item that stops matching (checked off under "To
  buy") leaves the view at once. Every visit starts on "To buy" with no name
  filter. When items exist but none show: with only the starting filters,
  the list says "Nothing left to buy" (adding "at <Store>" while a store is
  chosen, and "for <Recipe>" while a recipe is); otherwise it says no items match, and "Clear filters" goes back
  to "To buy" and empties the name filter. The store, group, and recipe are
  cleared only from their floating buttons (below) or their nav bar
  dropdowns. The group, also chosen in the nav bar, hides
  nothing: it only splits the list into parts (below).
- **Item sheet:** the row's edit button opens a bottom sheet with the name
  and quantity side by side on one line (no visible title over the name;
  the quantity's placeholder is "Qty", as in the add form), a two-line
  notes field below them, checkboxes for the groups and stores this list
  offers, and a footer with "Save", "Remove" (with a confirmation that it
  only takes the item off this list), and "History" (screen 6). Under the
  fields a note says changes apply on every list the item is on. Tapping outside the sheet or
  pressing Escape closes it without saving. The item's groups and stores that this list doesn't
  offer aren't shown and are kept as they are on save. A section with
  nothing to offer is left out, with a pointer to "Edit" (screen 5) when
  neither has any. Beside its "Edit item" heading, in smaller text: "Last
  updated by <name>" — the actor of the item's newest visible event ("a
  former user" once that account is deleted). It's loaded when the sheet opens, from `GET
  /api/items/{item}/events`, and shows nothing until then or if loading
  fails. If a refresh shows that someone else changed the open item's
  name, quantity, notes, groups or stores, the sheet keeps the user's draft
  and says "Someone else changed this item while you were editing. Saving
  replaces their changes."; if the item has left the list, "Someone took
  this item off the list." Mirrors `PATCH` / `DELETE
  /api/lists/{list}/items/{item}`.
- Header: back to home, list name, and at the right an edit link (a
  cog-6-tooth icon, labelled "Edit list", → screen 5).
- Nav bar, centred, in this order: the store filter (a building-storefront
  icon), the group filter (a tag icon), the recipe filter (a
  clipboard-document icon).
- **Store, group, and recipe filters:** each is an icon button that opens the
  phone's own picker of this list's stores, groups, or recipes (the recipes
  whose list is this one), headed "Any store" / "Any group" / "Any recipe",
  which clears it; the icon is labelled "Filter by <store|group|recipe>" and
  hidden when the list offers none. While one is chosen its icon is filled
  ochre (denim for a store, terracotta for a recipe, as is its floating
  button), and a button floats just above the nav bar showing its name — cut
  to its first 10 characters with "…" when longer — and "×"; clicking it
  clears that filter. With several chosen, their buttons sit in one centred
  row in the nav bar's order; in select mode, "Edit N items" floats above
  them. The store and group choices are remembered on this
  device for every list and every visit until cleared — it's how you're
  shopping, not a property of one list. One that has since been deleted, or
  that this list doesn't offer, counts as no filter here; the remembered
  choice still applies on the lists that do offer it. The recipe is this
  page's alone: every visit starts without one. All three can be chosen at
  once.
- **Parts:** while a store or group is chosen, the items are shown in parts,
  each under a subtitle:
  - store only: "<Store>" (tagged with it), then "Other";
  - group only: "<Group>" (tagged with it), then "Other" (every other
    item, whatever groups it has);
  - both: "<Group> - <Store>" (tagged with both), then "Other - <Store>"
    (tagged with the store, not the group), then "Other" (not tagged with
    the store, whatever groups it has).

  "Tagged" counts only the tags this list offers, as filtering does. Each
  part keeps the usual order (to buy first, then bought, alphabetically); a
  part with no items is left out, subtitle and all.
- **Bulk edit:** select mode for changing several items' groups and stores
  at once; see `bulk_edit.md`.
- **Wide screens (1024px and up):** the page is laid out in columns from the
  left edge instead of one centred column; below that width it's exactly as
  described above.
  - **Sidebar:** the nav bar is replaced by a sidebar on the left, fixed in
    place while the list scrolls (scrolling on its own when it's taller than
    the screen). It shows the store, group, and recipe filters as titled
    lists — "Stores", "Groups", "Recipes", each with its nav bar icon — with
    every option visible: "Any store" / "Any group" / "Any recipe" first,
    then this list's options. Clicking one chooses it, with the same effect
    and memory as the nav bar's picker; "Any …" clears it, and so does
    clicking the chosen option again. The chosen option
    is filled in its colour (denim, ochre, terracotta); with none chosen,
    "Any …" is filled dark. A filter the list offers nothing for is left
    out, and with none to show there's no sidebar. The floating buttons
    naming chosen filters aren't shown: the sidebar shows them.
  - **List column:** the header, add form, filters, items, and footer, at
    phone width beside the sidebar.
  - **Item sheet:** opens as a panel to the right of the list, fixed in place
    while the list scrolls, with no dimmed backdrop. It has a close button
    (an x-mark, labelled "Close") at its top right; Escape also closes it,
    but clicking elsewhere on the page doesn't. Clicking another item's edit
    button switches the panel to that item, dropping unsaved changes;
    clicking the open item's own edit button closes it, as Escape does.
    History opens inside the panel.
- Mirrors `GET /api/lists/{list}` and the item endpoints.

### 4. New list — `/lists/new`

- Name field and a "Share with everyone" toggle (on by default); when off, a
  checkbox list of the other users (`visible_to`). The creator is never in
  that list — they always see their own lists.
- Groups and Stores: a checkbox list of each, alphabetical, all unchecked
  to start — the ones this list offers its items (`models.md`). A section
  with nothing to choose from says there are none yet and links to Settings.
- Mirrors `POST /api/lists`.

### 5. Edit list — `/lists/{list}/edit`

- Same form as screen 4, pre-filled; plus a "Delete list" action at the
  bottom, with a confirmation that the list goes but its items stay in the
  catalogue.
- Mirrors `PATCH` / `DELETE /api/lists/{list}`.

### 6. Item history — inside the item sheet

- Opened from a "History" button in the item sheet's footer, which switches
  the sheet to the history; "Back" returns to the edit form. Loaded when
  opened, not with the page.
- The item's audit trail across every list you can see, newest first,
  read-only. Each entry says who, what, where, and how long ago — "Sam
  marked this bought · 2h ago":
  - who: the actor's name, or "A former user" once that account is deleted;
  - where: nothing for this list; "on <list>" for another one ("Sam marked
    this bought on Costco · 2h ago");
  - what: `created` → "added this"; `deleted` → "removed this";
    `updated` → each changed field, joined
    with "and": purchased → "marked this bought" / "marked this not bought",
    name → "renamed it from X to Y", quantity → "changed the quantity from X
    to Y", notes → "changed the notes" or "cleared the notes",
    groups/stores → "set the groups to A, B" or "cleared the groups";
  - when: "just now" under a minute, then "Nm ago", "Nh ago", "Nd ago" up to
    a week, then the date; the exact time is available on hover.
- Mirrors `GET /api/items/{item}/events`.

### 7. Settings — `/settings`

- Two sections, Groups and Stores, each a name list (alphabetical, ignoring
  case) with add, rename, and delete. Deleting confirms first and says what
  happens: items and lists keep existing and only lose that tag. A new group
  or store is offered on no list until it's chosen in a list's form.
- Below them, an API key section: the user's key from `/api/me` (easy to
  select whole) and a note that it's sent as `Authorization: Bearer <key>`
  and must be kept secret; then the MCP server URL (this site's origin plus
  `/api/mcp`, also easy to select) for connecting an agent with the same key.
- Header: back to home, "Settings", and "Sign out" at the right — the only
  place to sign out.
- Mirrors the groups/stores CRUD endpoints and `GET /api/me`.

### 8. Activity — `/activity`

- Everything that happened to items across the lists you can see, newest
  first, including items since taken off their list. Each entry shows the item's name (a link to
  its list), the list's name, and the same who/what/when sentence as the item
  history (screen 6).
- Shows the newest 100; "Load older" appends the next 100 and disappears
  once there's nothing older. "No activity yet." when empty.
- Header: back to home, "Activity".
- Mirrors `GET /api/events`.

### 9. Error page

Status code and message for errors such as `404`.

## Not screens (deliberately)

- **Sign out** — an action in the Settings header (screen 7), not a page.
- **User management** — operator-only via the `laravel` console; never in
  the UI. Screens 4/5 show the restriction checkboxes from the same
  directory as `GET /api/users`, minus the current user.
- **Authentication extras** — no registration, no password reset, no email
  verification flows.
