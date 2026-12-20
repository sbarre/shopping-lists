import { useEffect, useRef, useState } from 'react';
import { Link, router } from '@inertiajs/react';
import { Cog6ToothIcon, PencilSquareIcon, XMarkIcon } from '@heroicons/react/24/solid';

import { api, errorMessage } from '../../api';
import { filterItems, STARTING_FILTER } from '../../itemFilters';
import { toBuyFirst } from '../../sort';
import { usePollWhileVisible } from '../../pollWhileVisible';

import ItemFilters from '../../components/ItemFilters';
import TagFilter, { ClearFilter, TagFacet } from '../../components/TagFilter';
import AddItemForm, { type NewItem } from '../../components/AddItemForm';
import ItemRow, { type Item } from '../../components/ItemRow';
import ItemSheet from '../../components/ItemSheet';
import BulkSheet from '../../components/BulkSheet';
import SiteFooter from '../../components/SiteFooter';

interface Tag {
    id: number;
    name: string;
}

interface List {
    id: number;
    name: string;
}

interface Recipe extends Tag {
    item_ids: number[];
}

interface Props {
    list: List;
    items: Item[];
    groups: Tag[];
    stores: Tag[];
    recipes: Recipe[];
    storeFilter: number | null;
    groupFilter: number | null;
}

export default function Show({
    list,
    items: initialItems,
    groups,
    stores,
    recipes,
    storeFilter: rememberedStore,
    groupFilter: rememberedGroup,
}: Props) {
    const [items, setItems] = useState(initialItems);
    const [editing, setEditing] = useState<Item | null>(null);
    const [error, setError] = useState<string | null>(null);
    // Set when refreshing can't go on (list gone, signed out); refreshing stops...
    const [syncStopped, setSyncStopped] = useState<string | null>(null);
    // Our own writes, counted as they start and finish, so a refresh that overlaps one is dropped...
    const writes = useRef({ count: 0, inFlight: 0 });
    const [filter, setFilter] = useState(STARTING_FILTER);
    // A remembered store or group applies only on lists that offer it...
    const store = stores.find((tag) => tag.id === rememberedStore);
    const group = groups.find((tag) => tag.id === rememberedGroup);
    const [recipeId, setRecipeId] = useState<number | null>(null);
    const recipe = recipes.find((tag) => tag.id === recipeId);

    const visible = filterItems(
        items,
        { ...filter, storeId: store?.id ?? null },
        stores.map((tag) => tag.id),
    )
        .filter((item) => !recipe || recipe.item_ids.includes(item.id))
        .sort(toBuyFirst);
    const chips = [
        store && { noun: 'store' as const, name: store.name, clear: () => forget('store') },
        group && { noun: 'group' as const, name: group.name, clear: () => forget('group') },
        recipe && { noun: 'recipe' as const, name: recipe.name, clear: () => setRecipeId(null) },
    ].filter((chip) => !!chip);
    const filtering = filter.status !== STARTING_FILTER.status || filter.text.trim() !== '';
    const [selecting, setSelecting] = useState(false);
    const [selected, setSelected] = useState<Set<number>>(new Set());
    const [bulkEditing, setBulkEditing] = useState(false);
    const canSelect = items.length > 0 && (groups.length > 0 || stores.length > 0);
    const chosen = visible.filter((item) => selected.has(item.id));

    // An item a filter hides is deselected, so a bulk edit never touches what isn't shown...
    if (chosen.length !== selected.size) {
        setSelected(new Set(chosen.map((item) => item.id)));
    }

    useEffect(() => {
        if (!selecting || bulkEditing) {
            return;
        }

        const stopOnEscape = (event: KeyboardEvent) => event.key === 'Escape' && stopSelecting();

        window.addEventListener('keydown', stopOnEscape);

        return () => window.removeEventListener('keydown', stopOnEscape);
    }, [selecting, bulkEditing]);

    function stopSelecting() {
        setBulkEditing(false);
        setSelecting(false);
        setSelected(new Set());
    }

    function select(item: Item, on: boolean) {
        setSelected((current) => {
            const next = new Set(current);

            if (on) {
                next.add(item.id);
            } else {
                next.delete(item.id);
            }

            return next;
        });
    }

    function bulkSaved(saved: Item[], failed: number[]) {
        writes.current.count++;
        setItems((current) => current.map((entry) => saved.find((item) => item.id === entry.id) ?? entry));
        setBulkEditing(false);

        if (failed.length === 0) {
            setError(null);
            stopSelecting();

            return;
        }

        setSelected(new Set(failed));
        setError(`${failed.length} ${failed.length === 1 ? 'item' : 'items'} couldn't be saved. Try again.`);
    }
    const parts = splitIntoParts(visible, store, group).filter((part) => part.items.length > 0);

    // A device preference kept in a cookie by the server; preserveState keeps unsaved local edits...
    function remember(noun: 'store' | 'group', id: number) {
        router.put(
            `/${noun}-filter`,
            { [noun]: id },
            {
                preserveState: true,
                preserveScroll: true,
                onError: () => setError(`That ${noun} no longer exists. Reload to see the current ones.`),
            },
        );
    }

    function forget(noun: 'store' | 'group') {
        router.delete(`/${noun}-filter`, { preserveState: true, preserveScroll: true });
    }

    function beginWrite() {
        writes.current.count++;
        writes.current.inFlight++;
    }

    function endWrite() {
        writes.current.count++;
        writes.current.inFlight--;
    }

    async function refresh() {
        const sentAfter = writes.current.count;
        let response: Response;

        try {
            response = await fetch(`/api/lists/${list.id}`, { headers: { Accept: 'application/json' } });
        } catch {
            return;
        }

        if (response.status === 404 || response.status === 401) {
            setSyncStopped(
                response.status === 404
                    ? 'This list is no longer available.'
                    : "You've been signed out. Reload to sign in.",
            );

            return;
        }

        if (!response.ok) {
            return;
        }

        const body = (await response.json().catch(() => null)) as { items?: Item[] } | null;

        // A reply without items counts as a failed refresh, never as an empty list...
        if (Array.isArray(body?.items) && writes.current.count === sentAfter && writes.current.inFlight === 0) {
            setItems(body.items);
        }
    }

    usePollWhileVisible(refresh, 15000, !bulkEditing && !syncStopped);

    async function toggle(item: Item, purchased: boolean) {
        setItems((current) => current.map((entry) => (entry.id === item.id ? { ...entry, purchased } : entry)));

        beginWrite();
        const response = await api(`/api/lists/${list.id}/items/${item.id}`, 'PATCH', { purchased }).finally(endWrite);

        if (!response.ok) {
            setItems((current) =>
                current.map((entry) => (entry.id === item.id ? { ...entry, purchased: !purchased } : entry)),
            );
            setError(await errorMessage(response, 'Could not update the item.'));
        }
    }

    async function add(item: NewItem): Promise<boolean> {
        setError(null);

        beginWrite();
        const response = await api(`/api/lists/${list.id}/items`, 'POST', item).finally(endWrite);

        if (!response.ok) {
            setError(await errorMessage(response, 'Could not add the item.'));

            return false;
        }

        // A new entry, or one already here that's now to buy again...
        const added = (await response.json()) as Item;

        setItems((current) => [...current.filter((entry) => entry.id !== added.id), added]);

        return true;
    }

    return (
        <div
            className={`min-h-screen ${
                selecting ? (chips.length > 0 ? 'pb-52' : 'pb-40') : chips.length > 0 ? 'pb-36' : 'pb-24'
            } lg:flex lg:items-start lg:gap-8 lg:px-4 lg:pb-0`}
        >
            {(stores.length > 0 || groups.length > 0 || recipes.length > 0) && (
                <aside
                    aria-label="Filters"
                    className="hidden space-y-6 lg:sticky lg:top-0 lg:block lg:max-h-screen lg:w-60 lg:shrink-0 lg:overflow-y-auto lg:py-6 lg:pr-4"
                >
                    <TagFacet
                        noun="store"
                        options={stores}
                        chosenId={store?.id ?? null}
                        onSelect={(id) => remember('store', id)}
                        onClear={() => forget('store')}
                    />
                    <TagFacet
                        noun="group"
                        options={groups}
                        chosenId={group?.id ?? null}
                        onSelect={(id) => remember('group', id)}
                        onClear={() => forget('group')}
                    />
                    <TagFacet
                        noun="recipe"
                        options={recipes}
                        chosenId={recipe?.id ?? null}
                        onSelect={setRecipeId}
                        onClear={() => setRecipeId(null)}
                    />
                </aside>
            )}

            <div className="lg:max-w-lg lg:min-w-0 lg:flex-1">
                <header className="mx-auto flex max-w-lg items-center gap-3 px-4 pt-6">
                    <div className="flex min-w-0 items-center gap-2">
                        <Link
                            href="/"
                            aria-label="Back to lists"
                            className="link px-1 text-2xl leading-none no-underline"
                        >
                            ‹
                        </Link>
                        <h1 className="truncate text-2xl">{list.name}</h1>
                    </div>
                    <Link
                        href={`/lists/${list.id}/edit`}
                        aria-label="Edit list"
                        className="ml-auto shrink-0 p-1 text-bark hover:text-ink"
                    >
                        <Cog6ToothIcon aria-hidden className="size-7" />
                    </Link>
                </header>

                <main className="mx-auto max-w-lg px-4 py-6">
                    <AddItemForm
                        toBuyHere={items.filter((item) => !item.purchased).map((item) => item.id)}
                        onAdd={add}
                    />

                    {error && <p className="error mb-4">{error}</p>}
                    {syncStopped && <p className="error mb-4">{syncStopped}</p>}

                    {items.length > 0 && (
                        <ItemFilters filter={filter} onChange={setFilter}>
                            {canSelect &&
                                (selecting ? (
                                    <button
                                        type="button"
                                        onClick={stopSelecting}
                                        className="flex shrink-0 cursor-pointer items-center gap-1.5 p-2 text-sm whitespace-nowrap text-bark hover:text-ink"
                                    >
                                        Cancel
                                        <XMarkIcon aria-hidden className="size-6" />
                                    </button>
                                ) : (
                                    <button
                                        type="button"
                                        onClick={() => {
                                            // Beside the list on wide screens, an open item panel would sit next to the bulk one...
                                            setEditing(null);
                                            setSelecting(true);
                                        }}
                                        className="flex shrink-0 cursor-pointer items-center gap-1.5 p-2 text-sm whitespace-nowrap text-bark hover:text-ink"
                                    >
                                        Bulk edit
                                        <PencilSquareIcon aria-hidden className="size-6" />
                                    </button>
                                ))}
                        </ItemFilters>
                    )}

                    {items.length === 0 ? (
                        <p className="text-sm text-bark">Nothing here yet. Add the first item above.</p>
                    ) : visible.length === 0 ? (
                        <div className="flex items-center justify-between gap-3">
                            <p className="text-sm text-bark">
                                {filtering
                                    ? 'No items match these filters.'
                                    : `Nothing left to buy${store ? ` at ${store.name}` : ''}${recipe ? ` for ${recipe.name}` : ''}.`}
                            </p>
                            {filtering && (
                                <button
                                    type="button"
                                    onClick={() => setFilter(STARTING_FILTER)}
                                    className="btn btn-secondary shrink-0 py-2"
                                >
                                    Clear filters
                                </button>
                            )}
                        </div>
                    ) : (
                        <div className="space-y-6">
                            {parts.map((part) => (
                                <section key={part.title ?? 'all'}>
                                    {part.title && <h2 className="mb-2 text-lg">{part.title}</h2>}
                                    <ul aria-label={part.title ?? undefined} className="card divide-y-2 divide-ink">
                                        {part.items.map((item) => (
                                            <ItemRow
                                                key={item.id}
                                                item={item}
                                                offered={{ groups, stores }}
                                                onToggle={toggle}
                                                onEdit={(chosen) =>
                                                    setEditing((current) => (current?.id === chosen.id ? null : chosen))
                                                }
                                                editing={editing?.id === item.id}
                                                selection={
                                                    selecting
                                                        ? {
                                                              selected: selected.has(item.id),
                                                              onSelect: (on) => select(item, on),
                                                          }
                                                        : undefined
                                                }
                                            />
                                        ))}
                                    </ul>
                                </section>
                            ))}
                        </div>
                    )}
                </main>

                {(selecting || chips.length > 0) && (
                    <div className="pointer-events-none fixed inset-x-0 bottom-20 z-10 flex flex-col items-center gap-3 px-4 lg:sticky lg:bottom-6">
                        {selecting && (
                            <button
                                type="button"
                                onClick={() => {
                                    // A refresh already out would change the selection under the sheet, so drop it...
                                    writes.current.count++;
                                    setBulkEditing(true);
                                }}
                                disabled={chosen.length === 0}
                                className="btn btn-primary pointer-events-auto px-6"
                            >
                                Edit {chosen.length} {chosen.length === 1 ? 'item' : 'items'}
                            </button>
                        )}
                        {chips.length > 0 && (
                            <div className="flex flex-wrap justify-center gap-2 lg:hidden">
                                {chips.map((chip) => (
                                    <ClearFilter
                                        key={chip.noun}
                                        noun={chip.noun}
                                        name={chip.name}
                                        onClear={chip.clear}
                                    />
                                ))}
                            </div>
                        )}
                    </div>
                )}

                <SiteFooter />
            </div>

            <nav
                aria-label="List tools"
                className="fixed inset-x-0 bottom-0 z-10 border-t-2 border-ink bg-paper px-4 py-3 lg:hidden"
            >
                <div className="mx-auto flex max-w-lg items-center justify-center gap-4">
                    <TagFilter
                        noun="store"
                        options={stores}
                        chosenId={store?.id ?? null}
                        onSelect={(id) => remember('store', id)}
                        onClear={() => forget('store')}
                    />
                    <TagFilter
                        noun="group"
                        options={groups}
                        chosenId={group?.id ?? null}
                        onSelect={(id) => remember('group', id)}
                        onClear={() => forget('group')}
                    />
                    <TagFilter
                        noun="recipe"
                        options={recipes}
                        chosenId={recipe?.id ?? null}
                        onSelect={setRecipeId}
                        onClear={() => setRecipeId(null)}
                    />
                </div>
            </nav>

            {bulkEditing && (
                <BulkSheet
                    items={chosen}
                    listId={list.id}
                    groups={groups}
                    stores={stores}
                    onClose={() => setBulkEditing(false)}
                    onSaved={bulkSaved}
                />
            )}

            {editing && (
                <ItemSheet
                    key={editing.id}
                    item={editing}
                    listId={list.id}
                    groups={groups}
                    stores={stores}
                    onClose={() => setEditing(null)}
                    changedElsewhere={changedElsewhere(editing, items)}
                    onSaved={(saved) => {
                        writes.current.count++;
                        setItems((current) => current.map((entry) => (entry.id === saved.id ? saved : entry)));
                        setEditing(null);
                    }}
                    onDeleted={(id) => {
                        writes.current.count++;
                        setItems((current) => current.filter((entry) => entry.id !== id));
                        setEditing(null);
                    }}
                />
            )}
        </div>
    );
}

/** Whether someone else changed or removed the item open in the sheet, judged by the fields the sheet edits. */
function changedElsewhere(opened: Item, items: Item[]): 'changed' | 'removed' | null {
    const now = items.find((item) => item.id === opened.id);
    const ids = (tags: Tag[]) =>
        tags
            .map((tag) => tag.id)
            .sort((a, b) => a - b)
            .join();

    if (!now) {
        return 'removed';
    }

    const differs =
        now.name !== opened.name ||
        now.quantity !== opened.quantity ||
        (now.notes ?? null) !== (opened.notes ?? null) ||
        ids(now.groups) !== ids(opened.groups) ||
        ids(now.stores) !== ids(opened.stores);

    return differs ? 'changed' : null;
}

/**
 * With a store and/or group chosen, the items it names come first and the
 * rest under "Other"; with both, the group splits the store's items.
 */
function splitIntoParts(items: Item[], store?: Tag, group?: Tag): { title: string | null; items: Item[] }[] {
    const atStore = (item: Item) => item.stores.some((tag) => tag.id === store?.id);
    const inGroup = (item: Item) => item.groups.some((tag) => tag.id === group?.id);

    if (store && group) {
        return [
            { title: `${group.name} - ${store.name}`, items: items.filter((item) => atStore(item) && inGroup(item)) },
            { title: `Other - ${store.name}`, items: items.filter((item) => atStore(item) && !inGroup(item)) },
            { title: 'Other', items: items.filter((item) => !atStore(item)) },
        ];
    }

    const chosen = store ?? group;
    const has = store ? atStore : inGroup;

    if (!chosen) {
        return [{ title: null, items }];
    }

    return [
        { title: chosen.name, items: items.filter(has) },
        { title: 'Other', items: items.filter((item) => !has(item)) },
    ];
}
