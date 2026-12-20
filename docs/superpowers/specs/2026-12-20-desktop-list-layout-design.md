# Desktop layout for the list page — design

## Intent

The list page (`intent/ui.md`, screen 3) is built for a phone and wastes a
wide desktop screen: one centred phone-width column, filters hidden behind
icons in a bottom bar, and editing in a sheet that covers the list. On a
wide screen the page should use the room: filters always visible on the
left, the list left-aligned beside them, and the item being edited open
beside the list instead of over it.

## Goals

- From the `lg` breakpoint (1024px) up, the list page has up to three
  columns, left-aligned:
  1. **Filter sidebar** (pinned, always visible) replacing the bottom nav bar.
  2. **The list**: header, add form, status/name filters, bulk edit, items,
     footer, as today.
  3. **Edit panel** (pinned), shown only while an item (or a bulk edit) is
     open, replacing the bottom sheet.
- Below `lg`, the page looks and behaves exactly as it does today.

## Non-goals

- Other pages (Home, Settings, Activity, list forms) keep their phone-width
  centred layout.
- No highlight on the row being edited, no keyboard shortcuts, no
  resizable columns.

## Anti-goals

- Anything that changes or degrades the phone layout or its behaviour.

## Approaches

1. **CSS breakpoints (chosen).** Responsive Tailwind classes decide the
   layout, so the server-rendered page is right on first paint and a
   resize switches layouts instantly. Components are shared across both
   layouts wherever classes can carry the difference; duplicate markup
   shown/hidden per breakpoint only as a last resort.
2. **JS width check.** Render phone or desktop parts from `matchMedia`.
   Rejected: SSR doesn't know the width, so desktop visitors would see the
   phone layout flash first, and it adds a width-tracking hook.

## Layout at `lg` and up

```
┌──────────────┬───────────────────────────┬─────────────────────┐
│ Stores       │ ‹ Groceries          ⚙    │ Edit item        ×  │
│ ● Any store  │ [Add item……….] [Qty] [Add]│ [Milk……….] [2]      │
│ ○ Costco     │ [To buy|Bought|All]       │ Notes [……………]       │
│ ○ Metro      │ [Filter by name…] Bulk ✎  │ Groups ☑ Dairy      │
│              │ ┌───────────────────────┐ │ Stores ☐ Costco     │
│ Groups       │ │ ☐ Milk ×2    Dairy  ✎ │ │ [Save] [Remove] [H] │
│ ● Any group  │ │ ☐ Bread             ✎ │ │                     │
│ ○ Dairy      │ └───────────────────────┘ │                     │
│ Recipes …    │ footer                    │                     │
└──────────────┴───────────────────────────┴─────────────────────┘
  sticky, ~14rem   flex-1, max-w-lg          sticky, ~20rem, only
  scrolls itself                             while editing
```

- Columns sit left-aligned with the page padding; no centring.
- At 1024px the list column is about 400px wide, still wider than a phone.

## Filter sidebar (facet list)

- Three titled groups in nav bar order: **Stores**, **Groups**,
  **Recipes**, each title with its existing icon (building-storefront,
  tag, clipboard-document).
- Each group is a fieldset of radio options: "Any store" / "Any group" /
  "Any recipe" first (clears it), then every option the list offers, in
  the order the page receives them. One click filters; arrow keys move
  between options as native radios do.
- The chosen option is filled in its filter's colour (denim store, ochre
  group, clay recipe), matching the phone's filled icon; "Any" is the
  chosen one when nothing is.
- A group whose list offers nothing is left out, as the phone icon is.
- Choosing calls the same `remember` / `forget` / `setRecipeId` as the
  nav bar, so remembered store/group cookies behave identically.
- Sticky at the top, full viewport height, scrolling on its own when long.

## What moves or hides at `lg`

- **Bottom nav bar:** hidden. The page's bottom padding that leaves room
  for it is dropped.
- **Floating clear-filter buttons:** hidden; the sidebar shows the choice
  and its "Any" option clears it.
- **"Edit N items" (bulk edit):** stays floating, but over the bottom of the
  list column instead of the screen's centre.
- **Item sheet:** becomes the pinned right panel. No dimmed backdrop;
  clicking elsewhere doesn't close it. A close button (x-mark, labelled
  "Close") shows in its heading at `lg` only; Escape still closes it.
  Clicking another item's edit button switches the panel to that item,
  discarding unsaved changes, as tapping outside does on a phone. History
  opens inside the panel, as in the sheet.
- **Bulk sheet:** gets the same panel treatment, for consistency.

## Constraints

- Inertia SSR: layout must come from CSS, not runtime width checks.
- Neo-brutalist, earth-toned tokens and shared classes in `app.css`.
- `intent/ui.md` changes in the same change: "Mobile-first" and
  "Phone-sized" become phone-first with the list page's desktop layout as
  the exception; screen 3's nav bar, filter, and item sheet bullets gain
  their desktop forms; `intent/bulk_edit.md` notes where its button and
  sheet sit on desktop.

## Left to the builder

- Exact widths, gaps and sticky offsets within the sketch above.
- Whether the sidebar's facets reuse `TagFilter`'s data/colour maps or
  live in a sibling component in `TagFilter.tsx`.
- Tests: CSS breakpoints can't be exercised in happy-dom, so tests cover
  the facet behaviour (choosing, "Any" clears, hidden when empty), the
  panel's close button, and switching items while the panel is open.
