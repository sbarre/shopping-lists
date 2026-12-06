import { useRef, useState } from 'react';

import ItemNameInput from './ItemNameInput';

export interface NewItem {
    name: string;
    quantity?: string;
}

interface Props {
    /** Ids of the items on this list still to buy. */
    toBuyHere: number[];
    /** Resolves to whether the item was added. */
    onAdd: (item: NewItem) => Promise<boolean>;
}

export default function AddItemForm({ toBuyHere, onAdd }: Props) {
    const nameInput = useRef<HTMLInputElement>(null);
    const [name, setName] = useState('');
    const [quantity, setQuantity] = useState('');

    async function submit(event: React.FormEvent) {
        event.preventDefault();
        await add(name);
    }

    /** Typed or picked, an item is added the same way. */
    async function add(name: string) {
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
                already={toBuyHere}
                value={name}
                onChange={setName}
                onPick={(match) => void add(match.name)}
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
