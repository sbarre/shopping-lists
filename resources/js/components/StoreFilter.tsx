interface Props {
    stores: { id: number; name: string }[];
    storeId: number | null;
    onSelect: (storeId: number) => void;
    onClear: () => void;
}

export default function StoreFilter({ stores, storeId, onSelect, onClear }: Props) {
    const selected = stores.find((store) => store.id === storeId);

    if (selected) {
        return (
            <button
                type="button"
                onClick={onClear}
                aria-label={`Showing items for ${selected.name}. Clear store filter`}
                className="btn bg-ochre px-3 py-1.5 text-ink hover:bg-paper"
            >
                <span className="max-w-32 truncate">{selected.name}</span>
                <span aria-hidden className="ml-2 text-base leading-none">
                    ×
                </span>
            </button>
        );
    }

    if (stores.length === 0) {
        return null;
    }

    return (
        <select
            value=""
            onChange={(event) => onSelect(Number(event.target.value))}
            aria-label="Filter by store"
            className="field w-auto py-1.5 font-semibold"
        >
            <option value="">Any store</option>
            {stores.map((store) => (
                <option key={store.id} value={store.id}>
                    {store.name}
                </option>
            ))}
        </select>
    );
}
