import { useState } from 'react';

import { api, errorMessage } from '../api';
import ItemHistory from './ItemHistory';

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

interface Props {
    item: Item;
    groups: Tag[];
    stores: Tag[];
    onClose: () => void;
    onSaved: (item: Item) => void;
    onDeleted: (id: number) => void;
}

function toggle(list: number[], id: number, checked: boolean): number[] {
    return checked ? [...list, id] : list.filter((entry) => entry !== id);
}

export default function ItemSheet({ item, groups, stores, onClose, onSaved, onDeleted }: Props) {
    const [name, setName] = useState(item.name);
    const [quantity, setQuantity] = useState(item.quantity);
    const [groupIds, setGroupIds] = useState(item.groups.map((group) => group.id));
    const [storeIds, setStoreIds] = useState(item.stores.map((store) => store.id));
    const [error, setError] = useState<string | null>(null);
    const [showingHistory, setShowingHistory] = useState(false);

    async function save(event: React.FormEvent) {
        event.preventDefault();
        setError(null);

        const response = await api(`/api/items/${item.id}`, 'PATCH', {
            name,
            quantity,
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
        if (!window.confirm(`Delete "${item.name}"?`)) {
            return;
        }

        const response = await api(`/api/items/${item.id}`, 'DELETE', {});

        if (!response.ok) {
            setError(await errorMessage(response, 'Could not delete the item.'));

            return;
        }

        onDeleted(item.id);
    }

    return (
        <div className="fixed inset-0 z-10 flex items-end justify-center bg-ink/50" onClick={onClose}>
            <div
                className="w-full max-w-lg border-2 border-b-0 border-ink bg-paper p-6 pb-8 shadow-[0_-4px_0_0_var(--color-ink)]"
                onClick={(event) => event.stopPropagation()}
            >
                {showingHistory ? (
                    <div className="space-y-4">
                        <h2 className="truncate text-xl">History of {item.name}</h2>
                        <ItemHistory itemId={item.id} />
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
                        <h2 className="mb-4 text-xl">Edit item</h2>

                        <form onSubmit={save} className="space-y-4">
                            <div>
                                <label htmlFor="item-name" className="label">
                                    Name
                                </label>
                                <input
                                    id="item-name"
                                    value={name}
                                    onChange={(event) => setName(event.target.value)}
                                    autoComplete="off"
                                    className="field"
                                />
                            </div>

                            <div>
                                <label htmlFor="item-quantity" className="label">
                                    Quantity
                                </label>
                                <input
                                    id="item-quantity"
                                    value={quantity}
                                    onChange={(event) => setQuantity(event.target.value)}
                                    inputMode="decimal"
                                    autoComplete="off"
                                    className="field w-24"
                                />
                            </div>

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

                            {error && <p className="error">{error}</p>}

                            <div className="flex gap-3 pt-2">
                                <button type="submit" className="btn btn-primary flex-1">
                                    Save
                                </button>
                                <button type="button" onClick={remove} className="btn btn-danger">
                                    Delete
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
