import { useState } from 'react';
import { Link, router } from '@inertiajs/react';

import { api, errorMessage } from '../../api';
import { filterItems, NO_FILTER } from '../../itemFilters';
import { byName } from '../../sort';

import ItemFilters from '../../components/ItemFilters';
import StoreFilter from '../../components/StoreFilter';
import AddItemForm, { type NewItem } from '../../components/AddItemForm';
import { type Match } from '../../components/ItemNameInput';
import ItemSheet from '../../components/ItemSheet';
import SiteFooter from '../../components/SiteFooter';

interface Tag {
    id: number;
    name: string;
}

interface Item {
    id: number;
    name: string;
    quantity: string;
    purchased: boolean;
    groups: Tag[];
    stores: Tag[];
}

interface List {
    id: number;
    name: string;
}

interface Props {
    list: List;
    items: Item[];
    groups: Tag[];
    stores: Tag[];
    storeFilter: number | null;
}

export default function Show({ list, items: initialItems, groups, stores, storeFilter }: Props) {
    const [items, setItems] = useState(initialItems);
    const [editing, setEditing] = useState<Item | null>(null);
    const [error, setError] = useState<string | null>(null);
    const [filter, setFilter] = useState(NO_FILTER);
    const visible = filterItems(items, { ...filter, storeId: storeFilter });
    const filtering = filter.status !== NO_FILTER.status || filter.text.trim() !== '';
    const storeName = stores.find((store) => store.id === storeFilter)?.name;

    // A device preference kept in a cookie by the server; preserveState keeps unsaved local edits...
    function rememberStore(storeId: number) {
        router.put(
            '/store-filter',
            { store: storeId },
            {
                preserveState: true,
                preserveScroll: true,
                onError: () => setError('That store no longer exists. Reload to see the current stores.'),
            },
        );
    }

    function forgetStore() {
        router.delete('/store-filter', { preserveState: true, preserveScroll: true });
    }

    async function toggle(item: Item, purchased: boolean) {
        setItems((current) => current.map((entry) => (entry.id === item.id ? { ...entry, purchased } : entry)));

        const response = await api(`/api/items/${item.id}`, 'PATCH', { purchased });

        if (!response.ok) {
            setItems((current) =>
                current.map((entry) => (entry.id === item.id ? { ...entry, purchased: !purchased } : entry)),
            );
            setError(await errorMessage(response, 'Could not update the item.'));
        }
    }

    async function add(item: NewItem): Promise<boolean> {
        setError(null);

        const response = await api(`/api/lists/${list.id}/items`, 'POST', item);

        if (!response.ok) {
            setError(await errorMessage(response, 'Could not add the item.'));

            return false;
        }

        const created = (await response.json()) as Item;

        setItems((current) => [...current, created].sort(byName));

        return true;
    }

    function openMatch(match: Match) {
        if (match.list.id !== list.id) {
            router.visit(`/lists/${match.list.id}`);

            return;
        }

        const item = items.find((entry) => entry.id === match.id);

        // Added by someone else since this page loaded: reload to pick it up...
        if (item) {
            setEditing(item);
        } else {
            router.reload();
        }
    }

    return (
        <div className="min-h-screen">
            <header className="mx-auto flex max-w-lg items-center justify-between gap-3 px-4 pt-6">
                <div className="flex min-w-0 items-center gap-2">
                    <Link href="/" aria-label="Back to lists" className="link px-1 text-2xl leading-none no-underline">
                        ‹
                    </Link>
                    <h1 className="truncate text-2xl">{list.name}</h1>
                </div>

                <div className="flex shrink-0 items-center gap-2">
                    <StoreFilter stores={stores} storeId={storeFilter} onSelect={rememberStore} onClear={forgetStore} />
                    <Link
                        href={`/lists/${list.id}/edit`}
                        aria-label="Edit list"
                        className="btn btn-secondary px-3 py-1.5"
                    >
                        Edit
                    </Link>
                </div>
            </header>

            <main className="mx-auto max-w-lg px-4 py-6">
                <AddItemForm listId={list.id} onAdd={add} onPick={openMatch} />

                {error && <p className="error mb-4">{error}</p>}

                {items.length > 0 && <ItemFilters filter={filter} onChange={setFilter} />}

                {items.length === 0 ? (
                    <p className="text-sm text-bark">Nothing here yet. Add the first item above.</p>
                ) : visible.length === 0 ? (
                    <div className="flex items-center justify-between gap-3">
                        <p className="text-sm text-bark">
                            {filtering
                                ? 'No items match these filters.'
                                : `Nothing on this list for ${storeName}. Clear the store filter above to see everything.`}
                        </p>
                        {filtering && (
                            <button
                                type="button"
                                onClick={() => setFilter(NO_FILTER)}
                                className="btn btn-secondary shrink-0 py-2"
                            >
                                Clear filters
                            </button>
                        )}
                    </div>
                ) : (
                    <ul className="card divide-y-2 divide-ink">
                        {visible.map((item) => (
                            <li key={item.id} className="flex items-center gap-3 px-4 py-3">
                                <input
                                    type="checkbox"
                                    checked={item.purchased}
                                    onChange={(event) => toggle(item, event.target.checked)}
                                    aria-label={`Mark ${item.name} as ${item.purchased ? 'not bought' : 'bought'}`}
                                />

                                <div className="min-w-0 flex-1">
                                    <button
                                        type="button"
                                        onClick={() => setEditing(item)}
                                        className={`block w-full truncate text-left text-sm ${item.purchased ? 'text-bark line-through' : ''}`}
                                    >
                                        {item.name}
                                        {item.quantity !== '1' && (
                                            <span className="font-mono text-bark"> ×{item.quantity}</span>
                                        )}
                                    </button>
                                    {(item.groups.length > 0 || item.stores.length > 0) && (
                                        <p className="text-xs text-bark">
                                            {[...item.groups, ...item.stores].map((tag) => tag.name).join(' · ')}
                                        </p>
                                    )}
                                </div>
                            </li>
                        ))}
                    </ul>
                )}
            </main>

            <SiteFooter />

            {editing && (
                <ItemSheet
                    item={editing}
                    groups={groups}
                    stores={stores}
                    onClose={() => setEditing(null)}
                    onSaved={(saved) => {
                        setItems((current) =>
                            current.map((entry) => (entry.id === saved.id ? saved : entry)).sort(byName),
                        );
                        setEditing(null);
                    }}
                    onDeleted={(id) => {
                        setItems((current) => current.filter((entry) => entry.id !== id));
                        setEditing(null);
                    }}
                />
            )}
        </div>
    );
}
