# Keeping the list page in sync — design

## Intent

Two people shopping from the same list see each other's changes only after a
reload, so the list goes stale fast: an item one person buys still shows "to
buy" for the other. The list page should pick up other people's changes on
its own while someone is looking at it, without undoing what they're in the
middle of.

## Goals

- While the list page is visible, it re-fetches the list's items every 15
  seconds, and at once whenever the page becomes visible again (tab
  switched back, phone unlocked, home-screen app reopened).
- It also fetches once as soon as the list page appears, because going back
  or forward to it (browser back, swipe back) redraws it from the copy
  Inertia saved in browser history, without asking the server.
- Nothing is fetched while the page is hidden.
- The home page, when shown from browser history (back/forward), reloads its
  data (lists, item counts, recipes) from the server once. Ordinary visits
  already fetch it fresh. No polling on the home page.
- Fresh items replace the page's items, except when that would undo a change
  of the user's own still in flight.
- If someone else changes the item open in the edit panel, the user keeps
  their draft and is told, so a Save is a deliberate overwrite.

## Non-goals

- Other pages (recipes, activity, settings) stay as they are, and the home
  page isn't polled.
- The list's own settings (name, offered groups and stores) and its recipes
  aren't refreshed; a reload still picks those up.
- No conflict merging or locking: last save still wins.
- No websockets/push.

## Anti-goals

- A poll that un-ticks a box the user just ticked, resets typed text,
  scroll, filters or a selection, or flashes a progress bar.
- Polling in a hidden tab.

## Approaches

1. **Call `GET /api/lists/{list}` directly (chosen).** Returns `items` in the
   same shape as the page's `items` prop (both from `items::on_list`). Stays
   out of Inertia's visit machinery, so no progress bar, no scroll handling,
   no clash with the store/group filter visits, and failures stay local. No
   server changes.
2. **`router.reload({ only: ['items'] })`.** Rejected: each poll is an
   Inertia visit needing progress/scroll suppression, can collide with a
   filter change in flight, redirects to login mid-use on an expired
   session, and still needs the same copy into local state.

## Design

- **When:** a hook polls while `document.visibilityState === 'visible'`:
  once when the page mounts, every 15s, and immediately on
  `visibilitychange` to visible. Hidden: the
  timer stops. Visibility rather than window focus, so a list open beside
  another window keeps updating, and it's the signal phones give.
- **Own changes win:** the page counts its own writes (tick/untick, add,
  item sheet save/remove, bulk save). A poll remembers the count when it's
  sent and is dropped if the count changed before it answered, or a write is
  still in flight; the next poll catches up. Otherwise its items replace the
  page's items wholesale (all writes wait for the server before adding
  anything locally, so nothing local is missing from the server's answer).
- **The 1.5s tick window** needs nothing extra: a row shows bought while its
  countdown runs whatever the item says, and rows keep their state across a
  refresh (keyed by item id).
- **Bulk edit:** no polls are applied while the bulk sheet is open (its
  checkboxes start from the selected items' tags, and a fresh copy could
  make Save remove a tag someone just added); one runs as soon as it closes.
- **Edit panel notice:** while the item sheet is open, if a poll brings a
  version of that item whose name, quantity, notes, groups or stores differ
  from the ones the sheet opened with, the sheet says "Someone else changed
  this item while you were editing. Saving replaces their changes." If the
  item has left the list, it says "Someone took this item off the list."
  The draft is untouched either way. Purchase state isn't in the form and
  doesn't count.
- **Failures:** network errors and 5xx are ignored (next poll retries). A
  `404` (list deleted or no longer shared) shows "This list is no longer
  available." and stops polling. A `401` shows "You've been signed out.
  Reload to sign in." and stops polling.
- **Home page from history:** Inertia restores a page on back/forward from
  `history.state` (no request). When Home is shown that way it does an
  Inertia reload of its own props, quietly (no progress bar, scroll kept).
  It must not reload on an ordinary visit, and the reload must not remount
  Home into another reload.
- **Intent:** `intent/ui.md`'s "No real-time" posture becomes "Polling, not
  real-time" describing the above for the list page and Home's refresh from
  history; screen 3's item sheet gains the notice.

## Left to the builder

- Hook name and file (one hook in `resources/js/`, beside `api.ts`).
- How Home knows it was shown from history (e.g. a `popstate` flag read on
  mount).
- Tests: the hook with fake timers and a stubbed `visibilityState`
  (polls while visible, stops when hidden, fetches at once on becoming
  visible); the item sheet's notice from a prop; the page wiring is checked
  in the browser (no page-level tests yet).
