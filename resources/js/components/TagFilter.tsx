interface Props {
    noun: 'store' | 'group';
    options: { id: number; name: string }[];
    chosenId: number | null;
    onSelect: (id: number) => void;
    onClear: () => void;
}

/** The header's "Any store" / "Any group" dropdown, a clear button once one is chosen. */
export default function TagFilter({ noun, options, chosenId, onSelect, onClear }: Props) {
    const selected = options.find((option) => option.id === chosenId);

    if (selected) {
        return (
            <button
                type="button"
                onClick={onClear}
                aria-label={`Showing items for ${selected.name}. Clear ${noun} filter`}
                className="btn bg-ochre px-3 py-1.5 text-ink hover:bg-paper"
            >
                <span className="max-w-32 truncate">{selected.name}</span>
                <span aria-hidden className="ml-2 text-base leading-none">
                    ×
                </span>
            </button>
        );
    }

    if (options.length === 0) {
        return null;
    }

    return (
        <select
            value=""
            onChange={(event) => onSelect(Number(event.target.value))}
            aria-label={`Filter by ${noun}`}
            className="field w-auto max-w-40 py-1.5 font-semibold"
        >
            <option value="">Any {noun}</option>
            {options.map((option) => (
                <option key={option.id} value={option.id}>
                    {option.name}
                </option>
            ))}
        </select>
    );
}
