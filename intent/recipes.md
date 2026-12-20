# Recipes — Intent

A recipe is a named set of catalogue items that are bought together —
"Pancakes" is flour, eggs, milk, and maple syrup — whatever their groups and
stores. It's not a full recipe: no steps, no amounts. It belongs to a list,
and its job is to put all its items on that list to buy in one tap, and
mark them all bought again.

## Model

| Field | Type | Notes |
| --- | --- | --- |
| id | integer | |
| name | string | required; at most 255 characters; unique ignoring case |
| description | text or `null` | free text, at most 1000 characters; blank is `null` |
| source_url | URL or `null` | where the recipe came from, for reference; optional, an `http` or `https` URL of at most 2048 characters (anything else is `422`); blank is `null` |
| list | list or `null` | the list its items go on; required when saving, and must be a list the user can see. `null` only once that list is deleted |
| items | set of items | many-to-many with the catalogue (`models.md`); may be empty |

- An item can be in many recipes, and a recipe holds an item at most once.
  A recipe holds items, not quantities or notes.
- **A recipe's items are on its list.** Saving a recipe puts each of its
  items that isn't on the list onto it as it is: an item new to the
  catalogue is created **bought** (quantity 1), so it stays out of "To buy"
  until asked for, while an existing item keeps its state, so one still to
  buy elsewhere isn't marked bought. Moving a recipe to another list puts its items on the new
  one the same way and leaves them on the old one. Taking an item out of a
  recipe leaves it on the list.
- **Visibility** follows the recipe's list: a recipe is visible to whoever
  can see its list, and to everyone while it has no list. An invisible
  recipe is a `404`, like an invisible list.
- Deleting the recipe's list leaves the recipe, with no list, until someone
  picks another. The recipe keeps its link to the deleted list, so
  restoring that list would reconnect it. Deleting a recipe never touches its items or any list; it keeps them for a
  later restore (`models.md` § Deleting), and its name is free to use again.
- Items are never deleted through recipes; taking one out of a recipe leaves
  it in the catalogue.

## API

| Method | Path | Behavior |
| --- | --- | --- |
| GET | `/api/recipes` | Visible recipes, alphabetically ignoring case, each with its `list` `{ id, name }` (or `null`) and `items_count` (`200`) |
| POST | `/api/recipes` | `{ name, description?, source_url?, list, items }` → `201` with the recipe |
| GET | `/api/recipes/{recipe}` | The recipe with its items, alphabetically (`200`) |
| PUT | `/api/recipes/{recipe}` | `{ name, description?, source_url?, list, items }` replaces all of it → `200` |
| DELETE | `/api/recipes/{recipe}` | Deletes the recipe → `204` |
| POST | `/api/recipes/{recipe}/to-buy` | Marks the recipe's items to buy on its list → `200` with the list's entries |
| DELETE | `/api/recipes/{recipe}/to-buy` | Marks the recipe's items bought on its list → `200` with the list's entries |

- `items` is an array of item **names**, each found in the catalogue
  ignoring case and surrounding whitespace, or created there (with no groups
  or stores) when new — the same lookup as adding to a list (`routes.md`).
  Names that match the same item count once.
- A recipe is returned as `{ id, name, description, source_url, list, items }`, each
  item `{ id, name, groups, stores }`.
- Saving (`POST`/`PUT`) puts the items not yet on the list onto it, as
  above.
- Marking to buy does for each item what `POST /api/lists/{list}/items`
  does with its name: an item not on the list (taken off it since) is put
  on it to buy (keeping its quantity), a bought one is marked to buy again, one
  already to buy is left as it is.
- Marking to buy and bought change the items themselves, so on every list
  they're on.
- Marking bought sets each item on the list that's still to buy to bought,
  as `PATCH /api/lists/{list}/items/{item}` with `purchased: true` does;
  items already bought, or no longer on the list, are left alone. Nothing is
  taken off the list.
- `GET /api/lists/{list}/items?recipe={recipe}` lists only the recipe's
  items on that list (`routes.md`).
- Each item a save or either action changes is audited as if done one at a
  time, through the recipe's list (`models.md`).
- A recipe with no list → `422` on `list` for either; unknown or invisible
  list ids → `422` on `list` when saving; a duplicate name (ignoring case) →
  `422` on `name`.

## UI

### Home — `/`

Below the lists comes "New list", then a **Recipes** section: the visible
recipes, alphabetically, each row showing its name, its list's name ("No
list" once that's gone), and its item count ("1 item" / "4 items"), then a
"New recipe" button below them, as "New list" sits below the lists. Tapping
a row opens the recipe page.

### Recipe page — `/recipes/new` and `/recipes/{recipe}`

One screen creates and edits a recipe. Top to bottom:

1. Name, then a three-line description, then the source URL. While the URL
   field holds an `http`/`https` URL, a link-icon button on its right
   (labelled "Open source URL") opens it in a new tab.
2. The list: a dropdown of the lists the user can see ("Choose a list" to
   start, or while the recipe has none).
3. "Save" (and, editing, the list actions below).
4. A typeahead for adding items, then the recipe's items.

- **Adding items.** The typeahead searches the catalogue as the list's add
  field does (`search.md`). Picking a suggestion adds that item; typing a
  name that matches nothing and pressing Enter adds it as a new item.
  Suggestions already in the recipe say "Already in the recipe", and
  picking one, or typing its name, adds nothing. Either way the input
  clears and keeps focus.
- **The items** are listed alphabetically below the typeahead, each with an
  x-mark button (labelled "Remove <name>") that takes it out. A new item
  says "New" until it's saved.
- **Nothing is saved until "Save".** Name, description, list, and items are
  all a draft until then; leaving the page drops the draft. Saving a new
  recipe goes to its page; saving an existing one stays, with the items now
  saved. A failed save keeps the draft and shows the errors.
- **Editing only:** "Add to list" marks the recipe's items to buy on its
  list, and "Remove from list" marks them bought, so they leave its "To
  buy" view — neither takes anything off the list. Both act on the saved
  recipe, so they're disabled while the draft has unsaved changes or the
  recipe has no list. Each says what happened ("Added 3 items to Weekly",
  "Marked 3 items bought on Weekly"). A "Delete recipe" button at the
  bottom asks first, then goes Home.
- **Wide screens (1024px and up):** the page sits against the left edge in
  two columns instead of one centred column: the form (1–3) on the left
  with "Delete recipe" below it, and the typeahead and items (4) on the
  right. Nothing is pinned; the page scrolls as a whole. Below that width
  it's the single column above.

### List page — `/lists/{list}`

The list's own recipes (those whose list it is) are offered by its recipe
filter, which shows only the chosen recipe's items; see `ui.md` screen 3.

## Not here

- No steps, amounts, servings, or per-recipe quantities or notes.
- No recipe groups or stores of its own.
- No recipe history; only the item changes it causes are audited.
- No sharing settings of its own — it follows its list.
