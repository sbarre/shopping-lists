import { BuildingStorefrontIcon, ClipboardDocumentIcon, TagIcon } from '@heroicons/react/24/solid';

type Noun = 'store' | 'group' | 'recipe';

interface Props {
    noun: Noun;
    options: { id: number; name: string }[];
    chosenId: number | null;
    onSelect: (id: number) => void;
    onClear: () => void;
}

const ICONS = { store: BuildingStorefrontIcon, group: TagIcon, recipe: ClipboardDocumentIcon };

// Stores are denim and recipes terracotta; groups keep ochre.
const CHOSEN = {
    store: 'bg-denim text-paper',
    group: 'bg-ochre text-ink',
    recipe: 'bg-clay text-paper',
};
const CLEAR = {
    store: 'bg-denim text-paper hover:bg-paper hover:text-ink',
    group: 'bg-ochre text-ink hover:bg-paper',
    recipe: 'bg-clay text-paper hover:bg-paper hover:text-ink',
};

/** A nav bar icon over an invisible dropdown, so the phone's own picker chooses; filled while one is chosen. */
export default function TagFilter({ noun, options, chosenId, onSelect, onClear }: Props) {
    const chosen = options.some((option) => option.id === chosenId);
    const Icon = ICONS[noun];

    if (options.length === 0) {
        return null;
    }

    return (
        <div
            className={`relative border-2 border-ink p-2 shadow-hard-sm has-[:focus-visible]:outline-3 has-[:focus-visible]:outline-ochre ${
                chosen ? CHOSEN[noun] : 'bg-paper text-bark hover:bg-white hover:text-ink'
            }`}
        >
            <Icon aria-hidden className="size-6" />
            <select
                value={chosen ? String(chosenId) : ''}
                onChange={(event) => (event.target.value === '' ? onClear() : onSelect(Number(event.target.value)))}
                aria-label={`Filter by ${noun}`}
                className="absolute inset-0 cursor-pointer text-base opacity-0"
            >
                <option value="">Any {noun}</option>
                {options.map((option) => (
                    <option key={option.id} value={option.id}>
                        {option.name}
                    </option>
                ))}
            </select>
        </div>
    );
}

/** The floating button naming a chosen filter, which clears it. */
export function ClearFilter({ noun, name, onClear }: { noun: Noun; name: string; onClear: () => void }) {
    return (
        <button
            type="button"
            onClick={onClear}
            aria-label={`Showing ${name}. Clear ${noun} filter`}
            className={`btn pointer-events-auto px-3 py-1.5 ${CLEAR[noun]}`}
        >
            {name.length > 10 ? `${name.slice(0, 10)}…` : name}
            <span aria-hidden className="ml-2 text-base leading-none">
                ×
            </span>
        </button>
    );
}
