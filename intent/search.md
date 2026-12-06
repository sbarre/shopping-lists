# Search — Intent

Free-text search over items, plus the client-side filtering that lives next
to it. Two consumers drive this:

1. **Typeahead when adding an item.** As the user types a name in the
   add-item input, matching catalogue items are suggested, so the household
   reuses "Milk" instead of inventing "milk 2%".
2. **Type-as-you-filter in the list view** (client-side only). Filtering the
   items already loaded for one list happens in the browser; there is no
   endpoint for it. It uses the endpoint's matching rules — a
   case-insensitive substring of the item name, with the filter text trimmed;
   blank text matches everything.

## The endpoint

| Method | Path | Behavior |
| --- | --- | --- |
| GET | `/api/items` | Free-text search over the item catalogue → `200` with an array |

`GET /api/items` is the catalogue; entries are listed and changed through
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
- Results are ordered by item name (case-insensitive), so typeahead results
  are stable and alphabetical.

### Visibility

Search only ever returns items visible to the caller (`models.md`): items
on a list they can see, or on no list. An item that's only on restricted
lists they can't see simply doesn't appear. There is no separate error case:
searching is always `200`, just with fewer results.

### Response

An array of catalogue items:

```json
[
  {
    "id": 12,
    "name": "Oat milk",
    "groups": [{ "id": 1, "name": "Dairy" }],
    "stores": []
  }
]
```

## Typeahead behavior (client contract)

The endpoint exists to serve this interaction; the API itself is stateless
about it:

- The add-item input searches once the user has typed at least one
  non-blank character (no search on empty input — that's "everything").
- At most 8 suggestions are shown, in the endpoint's order; results for an
  outdated query are discarded. A suggestion that's on the current list and
  still to buy says "Already on the list" under its name — judged from the
  list as the page currently holds it, not by the endpoint.
- Picking a suggestion adds it exactly as typing its name and submitting
  would (`POST /api/lists/{list}/items` with its name): an item not on the
  list is put on it, a bought one is marked to buy again. Picking one that's
  already on the list adds nothing. Either way the suggestions close and
  the input clears.
- Suggestions never block adding: submitting the form adds whatever was
  typed. Escape or leaving the input closes them.
- The input is an accessible combobox: Arrow Up/Down move through matches,
  Enter selects the highlighted match (or adds the item when none is
  highlighted).
- Duplicates are prevented by the model, not by search: item names are
  unique in the catalogue, and an item is on a list at most once.

## Explicitly not here

- **No fuzzy/typo-tolerant matching** — household vocabulary is small and
  known; substring is enough.
- **No search across lists/groups/stores as entities** — lists are browsed
  from home, groups/stores from settings.
- **No saved searches or search history.**