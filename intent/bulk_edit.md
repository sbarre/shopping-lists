# Bulk edit — Intent

Setting groups and stores one item at a time is slow when a list has just
been filled. Bulk edit lets a user pick several items on a list and change
their groups and stores in one go. It lives on the list page (`ui.md`,
screen 3) and changes nothing else about items.

## Scope

- Only **groups and stores** are bulk-edited, and only the ones the list
  offers (`models.md`). Name, quantity, notes, and purchase state are still
  edited one item at a time.
- Like the item sheet, it changes the items themselves, so the new groups
  and stores apply on every list the items are on.

## Select mode

- **Entering.** On the same line as the "Filter by name…" input, to its
  right, is a "Bulk edit" button — the words in small text, then a
  pencil-square icon. Tapping it turns the list
  into select mode. The button isn't shown when the list offers no groups
  and no stores, or has no items.
- **In select mode,** each row's purchase checkbox becomes a selection
  checkbox (labelled "Select <name>"), and tapping anywhere on a row selects
  or deselects it. A selected row turns light green, so it's plain which
  rows are selected. The rows' edit buttons and notes drawers are hidden, so
  a tap can't do anything else. Everything starts deselected.
- **Leaving.** The entry button becomes "Cancel" with an x-mark icon;
  tapping it, or pressing Escape, leaves select mode and clears
  the selection, closing the bulk sheet too if it's open (on wide screens
  "Cancel" stays reachable beside it). Saving a bulk edit also leaves
  select mode.
- **Filters** keep working in select mode. An item that leaves the view
  (filtered out) is deselected, so a bulk edit never touches items the user
  can't see. Adding an item still works; the new item isn't selected.

## The edit button

- While in select mode, an "Edit N items" button floats centred just above
  the nav bar (`ui.md`, Nav bar) — over the list, not inside the bar. It's
  disabled while nothing is selected and reads "Edit 1 item" for one.
- The list leaves room below its last row so the floating button never
  covers it.
- On wide screens (`ui.md`, screen 3, Wide screens), with no nav bar, it
  floats at the bottom of the list column instead.
- On wide screens the list stays usable beside the bulk sheet's panel, so
  the selection can change while it's open: its checkboxes then start again
  from the new selection, dropping any changes not yet saved. Entering
  select mode closes the item sheet's panel if it's open, so only one panel
  shows at a time.

## The bulk sheet

Tapping "Edit N items" opens a bottom sheet (on wide screens, the same
right-hand panel as the item sheet, with its Close button) titled "Edit N
items" with the list's offered groups and stores as checkboxes, in sections
like the item
sheet's (a section with nothing to offer is left out). Each checkbox starts
in one of three states, from the selected items:

| Starting state | When | Saving leaves it… |
| --- | --- | --- |
| checked | every selected item has it | on every selected item, unless unticked |
| unchecked | no selected item has it | off every selected item, unless ticked |
| mixed (indeterminate) | some selected items have it | as each item has it, unless changed |

A mixed checkbox cycles mixed → checked → unchecked → mixed, so the user can
always get back to "leave as is". Ticking adds that group or store to every
selected item; unticking removes it from every selected item. Groups and
stores the list doesn't offer are never shown and never changed. A note
under the checkboxes says what the dash of a mixed checkbox means and that
the changes apply on every list.

"Save" applies the changes; tapping outside the sheet or pressing Escape
closes it without saving and stays in select mode.

## Saving

- Each selected item whose groups or stores actually change is updated with
  `PATCH /api/lists/{list}/items/{item}` (`routes.md`), sending its full new
  `groups` and `stores` — its unchanged and unoffered ones included. Items
  left unchanged aren't sent, so they get no audit event.
- Each update is audited as an ordinary item change (`models.md`), one event
  per changed item, made through this list.
- Saving waits for the server, like the item sheet. If every update
  succeeds, the rows show the new groups and stores and select mode ends.
  If any fail, the ones that succeeded keep their changes, the failed items
  stay selected with the sheet closed, and the error says how many couldn't
  be saved, so the user can retry.

## Not here

- No "select all" or select-by-filter shortcut.
- No bulk remove, bulk mark bought, or bulk quantity, name, or notes.
- No bulk edit from Home, Settings, or across lists.
