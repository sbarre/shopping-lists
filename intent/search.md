# Search — Intent

Free-text search over items, plus the client-side filtering that lives next
to it. Two consumers drive this:

1. **Typeahead when adding an item** (global). As the user types a name in
   the add-item input, matching *existing* items are surfaced so they can
   pick the existing one instead of creating a duplicate. Each match shows
   its list, because the same name may exist in more than one list.
2. **Type-as-you-filter in the list view** (client-side only). Filtering the
   items already loaded for one list happens in the browser; there is no
   endpoint for it. It uses the endpoint's matching rules — a
   case-insensitive substring of the item name, with the filter text trimmed;
   blank text matches everything.

## The endpoint

| Method | Path | Behavior |
| --- | --- | --- |
| GET | `/api/items` | Free-text search over items → `200` with an array |

`GET /api/items` is the top-level item collection; item mutations stay
addressed individually at `/api/items/{item}`, and per-list listing stays at
`/api/lists/{list}/items`.

### Parameters

| Param | Type | Behavior |
| --- | --- | --- |
| `q` | string, optional | Free-text query; missing or blank matches everything |
| `group` | id, optional | Filter by group — same semantics as the list-items filter |
| `store` | id, optional | Filter by store — same semantics as the list-items filter |

All parameters are optional and conjunctive, matching the list-items filter
rules (`routes.md`).

### Matching rules

- **Substring**, not prefix or fuzzy: `q=milk` matches "Oat milk", "Milk
  alternatives", and "Semi-skimmed milk".
- **Case-insensitive**; the query is trimmed of surrounding whitespace.
- Matches the item **name only** — group and store names are not searched.
  (`?group=`/`?store=` cover structured narrowing.)
- No pagination and no result cap: household item counts are small by
  construction. If that ever stops being true, pagination is a follow-up,
  not a v1 concern.
- Results are ordered by item name (case-insensitive), then list name, so
  typeahead results are stable and alphabetical.

### Visibility

Search only ever returns items from lists visible to the caller — the same
rule as every other item endpoint. A restricted list's items simply do not
appear for users who can't see the list. There is no separate error case:
searching is always `200`, just with fewer results.

### Response

An array of item objects in the same shape as the list-items listing, plus
the list context the typeahead needs:

```json
[
  {
    "id": 12,
    "list_id": 3,
    "name": "Oat milk",
    "quantity": "1",
    "purchased": false,
    "groups": [{ "id": 1, "name": "Dairy" }],
    "stores": [],
    "list": { "id": 3, "name": "Weekly groceries" }
  }
]
```

## Typeahead behavior (client contract)

The endpoint exists to serve this interaction; the API itself is stateless
about it:

- The add-item input triggers a search once the user has typed at least one
  non-blank character (no search on empty input — that's "everything").
- Each match is shown with its list ("Oat milk — Weekly groceries") so the
  user can tell duplicates apart. At most 8 matches are shown, in the
  endpoint's order; results for an outdated query are discarded.
- Selecting an existing match does **not** create anything: a match in the
  current list opens its item sheet; a match in another list navigates to
  that list. The API's job is only to make duplicates findable.
- Suggestions never block adding: submitting the form still creates a new
  item with the typed name. Escape or leaving the input closes them.
- The input is an accessible combobox: Arrow Up/Down move through matches,
  Enter selects the highlighted match (or adds the item when none is
  highlighted).
- Deduplication is a *convention, not a constraint*: the API happily allows
  two items named "Milk" in one list. Search reduces duplicates; it never
  rejects them.

## Explicitly not here

- **No fuzzy/typo-tolerant matching** — household vocabulary is small and
  known; substring is enough.
- **No search across lists/groups/stores as entities** — lists are browsed
  from home, groups/stores from settings.
- **No saved searches or search history.**