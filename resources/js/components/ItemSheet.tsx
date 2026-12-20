import { useEffect, useState } from 'react';
import { XMarkIcon } from '@heroicons/react/24/solid';
import { Link } from '@inertiajs/react';

import { api, errorMessage } from '../api';
import ItemHistory, { LastUpdatedBy } from './ItemHistory';

interface Tag {
    id: number;
    name: string;
}

interface Item {
    id: number;
    name: string;
    quantity: string;
    purchased: boolean;
    notes?: string | null;
    groups: Tag[];
    stores: Tag[];
}

interface Props {
    item: Item;
    listId: number;
    /** What this list offers; the item's other tags are kept, just not shown. */
    groups: Tag[];
    stores: Tag[];
    onClose: () => void;
    onSaved: (item: Item) => void;
    onDeleted: (id: number) => void;
    /** Set when a refresh shows someone else changed or removed this item while it's open. */
    changedElsewhere?: 'changed' | 'removed' | null;
}

const ELSEWHERE = {
    changed: 'Someone else changed this item while you were editing. Saving replaces their changes.',
    removed: 'Someone took this item off the list.',
};

function toggle(list: number[], id: number, checked: boolean): number[] {
    return checked ? [...list, id] : list.filter((entry) => entry !== id);
}

export default function ItemSheet({
    item,
    listId,
    groups,
    stores,
    onClose,
    onSaved,
    onDeleted,
    changedElsewhere = null,
}: Props) {
    const [name, setName] = useState(item.name);
    const [quantity, setQuantity] = useState(item.quantity);
    const [notes, setNotes] = useState(item.notes ?? '');
    const [groupIds, setGroupIds] = useState(item.groups.map((group) => group.id));
    const [storeIds, setStoreIds] = useState(item.stores.map((store) => store.id));
    const [error, setError] = useState<string | null>(null);
    const [showingHistory, setShowingHistory] = useState(false);

    useEffect(() => {
        const closeOnEscape = (event: KeyboardEvent) => event.key === 'Escape' && onClose();

        window.addEventListener('keydown', closeOnEscape);

        return () => window.removeEventListener('keydown', closeOnEscape);
    }, [onClose]);

    async function save(event: React.FormEvent) {
        event.preventDefault();
        setError(null);

        const response = await api(`/api/lists/${listId}/items/${item.id}`, 'PATCH', {
            name,
            quantity,
            notes,
            groups: groupIds,
            stores: storeIds,
        });

        if (!response.ok) {
            setError(await errorMessage(response, 'Could not update the item.'));

            return;
        }

        onSaved((await response.json()) as Item);
    }

    async function remove() {
        if (!window.confirm(`Take "${item.name}" off this list? It stays available to add again.`)) {
            return;
        }

        const response = await api(`/api/lists/${listId}/items/${item.id}`, 'DELETE', {});

        if (!response.ok) {
            setError(await errorMessage(response, 'Could not remove the item.'));

            return;
        }

        onDeleted(item.id);
    }

    return (
        <div
            className="fixed inset-0 z-10 flex items-end justify-center bg-ink/50 lg:sticky lg:inset-auto lg:top-6 lg:z-auto lg:block lg:w-80 lg:shrink-0 lg:bg-transparent"
            onClick={onClose}
        >
            <div
                className="relative w-full max-w-lg border-2 border-b-0 border-ink bg-paper p-6 pb-8 shadow-[0_-4px_0_0_var(--color-ink)] lg:max-h-[calc(100vh-3rem)] lg:max-w-none lg:overflow-y-auto lg:border-b-2 lg:pb-6 lg:shadow-hard"
                onClick={(event) => event.stopPropagation()}
            >
                <button
                    type="button"
                    onClick={onClose}
                    aria-label="Close"
                    className="absolute top-5 right-5 hidden cursor-pointer text-bark hover:text-ink lg:block"
                >
                    <XMarkIcon aria-hidden className="size-6" />
                </button>
                {showingHistory ? (
                    <div className="space-y-4">
                        <h2 className="truncate text-xl lg:pr-8">History of {item.name}</h2>
                        <ItemHistory itemId={item.id} listId={listId} />
                        <button
                            type="button"
                            onClick={() => setShowingHistory(false)}
                            className="btn btn-secondary w-full"
                        >
                            Back
                        </button>
                    </div>
                ) : (
                    <>
                        <div className="mb-4 flex flex-wrap items-baseline gap-x-3 lg:pr-8">
                            <h2 className="text-xl">Edit item</h2>
                            <LastUpdatedBy itemId={item.id} />
                        </div>

                        {changedElsewhere && (
                            <p role="status" className="mb-4 border-2 border-ochre bg-ochre/20 px-3 py-2 text-sm">
                                {ELSEWHERE[changedElsewhere]}
                            </p>
                        )}

                        <form onSubmit={save} className="space-y-4">
                            <div className="flex gap-2">
                                <input
                                    value={name}
                                    onChange={(event) => setName(event.target.value)}
                                    aria-label="Name"
                                    autoComplete="off"
                                    className="field min-w-0 flex-1"
                                />
                                <input
                                    value={quantity}
                                    onChange={(event) => setQuantity(event.target.value)}
                                    placeholder="Qty"
                                    aria-label="Quantity"
                                    inputMode="decimal"
                                    autoComplete="off"
                                    className="field w-16"
                                />
                            </div>

                            <div>
                                <label htmlFor="item-notes" className="label">
                                    Notes
                                </label>
                                <textarea
                                    id="item-notes"
                                    value={notes}
                                    onChange={(event) => setNotes(event.target.value)}
                                    rows={2}
                                    className="field resize-none"
                                />
                            </div>

                            {groups.length === 0 && stores.length === 0 && (
                                <p className="text-sm text-bark">
                                    This list offers no groups or stores.{' '}
                                    <Link href={`/lists/${listId}/edit`} className="link">
                                        Edit list
                                    </Link>{' '}
                                    to choose some.
                                </p>
                            )}

                            {groups.length > 0 && (
                                <fieldset>
                                    <legend className="label mb-2">Groups</legend>
                                    <div className="flex flex-wrap gap-x-4 gap-y-2">
                                        {groups.map((group) => (
                                            <label key={group.id} className="flex items-center gap-2 text-sm">
                                                <input
                                                    type="checkbox"
                                                    checked={groupIds.includes(group.id)}
                                                    onChange={(event) =>
                                                        setGroupIds((current) =>
                                                            toggle(current, group.id, event.target.checked),
                                                        )
                                                    }
                                                />
                                                {group.name}
                                            </label>
                                        ))}
                                    </div>
                                </fieldset>
                            )}

                            {stores.length > 0 && (
                                <fieldset>
                                    <legend className="label mb-2">Stores</legend>
                                    <div className="flex flex-wrap gap-x-4 gap-y-2">
                                        {stores.map((store) => (
                                            <label key={store.id} className="flex items-center gap-2 text-sm">
                                                <input
                                                    type="checkbox"
                                                    checked={storeIds.includes(store.id)}
                                                    onChange={(event) =>
                                                        setStoreIds((current) =>
                                                            toggle(current, store.id, event.target.checked),
                                                        )
                                                    }
                                                />
                                                {store.name}
                                            </label>
                                        ))}
                                    </div>
                                </fieldset>
                            )}

                            <p className="text-xs text-bark">Changes apply on every list this item is on.</p>

                            {error && <p className="error">{error}</p>}

                            <div className="flex gap-3 pt-2">
                                <button type="submit" className="btn btn-primary flex-1">
                                    Save
                                </button>
                                <button type="button" onClick={remove} className="btn btn-danger">
                                    Remove
                                </button>
                                <button
                                    type="button"
                                    onClick={() => setShowingHistory(true)}
                                    className="btn btn-secondary"
                                >
                                    History
                                </button>
                            </div>
                        </form>
                    </>
                )}
            </div>
        </div>
    );
}
