import { useEffect, useState } from 'react';

import { api } from '../api';
import { nextState, retag, startingStates, type TagKind, type TagState } from '../bulkEdit';
import type { Item, Tag } from './ItemRow';

interface Props {
    items: Item[];
    listId: number;
    /** What this list offers: the only groups and stores shown or changed. */
    groups: Tag[];
    stores: Tag[];
    onClose: () => void;
    /** The items as saved, and the ids of those that couldn't be. */
    onSaved: (saved: Item[], failed: number[]) => void;
}

/** Sets groups and stores on several items at once (intent/bulk_edit.md). */
export default function BulkSheet({ items, listId, groups, stores, onClose, onSaved }: Props) {
    const [start] = useState(() => ({
        groups: startingStates(
            items,
            'groups',
            groups.map((tag) => tag.id),
        ),
        stores: startingStates(
            items,
            'stores',
            stores.map((tag) => tag.id),
        ),
    }));
    const [states, setStates] = useState(start);
    const [saving, setSaving] = useState(false);
    const count = `${items.length} ${items.length === 1 ? 'item' : 'items'}`;

    useEffect(() => {
        const closeOnEscape = (event: KeyboardEvent) => event.key === 'Escape' && onClose();

        window.addEventListener('keydown', closeOnEscape);

        return () => window.removeEventListener('keydown', closeOnEscape);
    }, [onClose]);

    async function save(event: React.FormEvent) {
        event.preventDefault();
        setSaving(true);

        const changed = items
            .map((item) => ({
                item,
                groups: retag(item, 'groups', states.groups),
                stores: retag(item, 'stores', states.stores),
            }))
            .filter(({ item, groups, stores }) => !same(item.groups, groups) || !same(item.stores, stores));

        const results = await Promise.all(
            changed.map(async ({ item, groups, stores }): Promise<{ saved: Item } | { failed: number }> => {
                try {
                    const response = await api(`/api/lists/${listId}/items/${item.id}`, 'PATCH', { groups, stores });

                    return response.ok ? { saved: (await response.json()) as Item } : { failed: item.id };
                } catch {
                    return { failed: item.id };
                }
            }),
        );

        onSaved(
            results.flatMap((result) => ('saved' in result ? [result.saved] : [])),
            results.flatMap((result) => ('failed' in result ? [result.failed] : [])),
        );
    }

    function section(kind: TagKind, legend: string, options: Tag[]) {
        if (options.length === 0) {
            return null;
        }

        return (
            <fieldset>
                <legend className="label mb-2">{legend}</legend>
                <div className="flex flex-wrap gap-x-4 gap-y-2">
                    {options.map((option) => {
                        const state: TagState = states[kind][option.id];

                        return (
                            <label key={option.id} className="flex items-center gap-2 text-sm">
                                <input
                                    type="checkbox"
                                    checked={state === 'checked'}
                                    ref={(input) => {
                                        if (input) {
                                            input.indeterminate = state === 'mixed';
                                        }
                                    }}
                                    onChange={() =>
                                        setStates((current) => ({
                                            ...current,
                                            [kind]: {
                                                ...current[kind],
                                                [option.id]: nextState(state, start[kind][option.id]),
                                            },
                                        }))
                                    }
                                />
                                {option.name}
                            </label>
                        );
                    })}
                </div>
            </fieldset>
        );
    }

    return (
        <div className="fixed inset-0 z-20 flex items-end justify-center bg-ink/50" onClick={onClose}>
            <div
                className="w-full max-w-lg border-2 border-b-0 border-ink bg-paper p-6 pb-8 shadow-[0_-4px_0_0_var(--color-ink)]"
                onClick={(event) => event.stopPropagation()}
            >
                <h2 className="mb-4 text-xl">Edit {count}</h2>

                <form onSubmit={save} className="space-y-4">
                    {section('groups', 'Groups', groups)}
                    {section('stores', 'Stores', stores)}

                    <p className="text-xs text-bark">
                        A dash means some of these items have it; leave it to keep each as it is. Groups and stores
                        change the items on every list.
                    </p>

                    <button type="submit" disabled={saving} className="btn btn-primary w-full">
                        Save
                    </button>
                </form>
            </div>
        </div>
    );
}

function same(tags: { id: number }[], ids: number[]): boolean {
    return tags.length === ids.length && tags.every((tag) => ids.includes(tag.id));
}
