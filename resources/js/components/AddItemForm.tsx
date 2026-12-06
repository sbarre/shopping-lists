import { useRef, useState } from 'react';

import ItemNameInput, { type Match } from './ItemNameInput';

export interface NewItem {
    name: string;
    quantity?: string;
}

interface Props {
    listId: number;
    /** Resolves to whether the item was added. */
    onAdd: (item: NewItem) => Promise<boolean>;
    onPick: (match: Match) => void;
}

export default function AddItemForm({ listId, onAdd, onPick }: Props) {
    const nameInput = useRef<HTMLInputElement>(null);
    const [name, setName] = useState('');
    const [quantity, setQuantity] = useState('');

    async function submit(event: React.FormEvent) {
        event.preventDefault();

        const item: NewItem = { name };

        if (quantity.trim() !== '') {
            item.quantity = quantity.trim();
        }

        if (await onAdd(item)) {
            setName('');
            setQuantity('');
        }

        nameInput.current?.focus();
    }

    return (
        <form onSubmit={submit} className="mb-6 flex gap-2">
            <ItemNameInput
                ref={nameInput}
                listId={listId}
                value={name}
                onChange={setName}
                onPick={(match) => {
                    setName('');
                    onPick(match);
                }}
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
            <button type="submit" className="btn btn-primary py-2">
                Add
            </button>
        </form>
    );
}
