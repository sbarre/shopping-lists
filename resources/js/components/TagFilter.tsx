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

const TITLES = { store: 'Stores', group: 'Groups', recipe: 'Recipes' };

/** The wide-screen sidebar's form of a filter: every option visible as a radio row, "Any" first. */
export function TagFacet({ noun, options, chosenId, onSelect, onClear }: Props) {
    const chosen = options.some((option) => option.id === chosenId);
    const Icon = ICONS[noun];

    if (options.length === 0) {
        return null;
    }

    const choices = [{ id: null, name: `Any ${noun}` }, ...options];

    return (
        <fieldset>
            <legend className="mb-2 flex items-center gap-2 font-serif text-lg font-semibold">
                <Icon aria-hidden className="size-5" />
                {TITLES[noun]}
            </legend>
            <div className="divide-y-2 divide-ink border-2 border-ink bg-paper shadow-hard-sm">
                {choices.map((choice) => {
                    const checked = choice.id === null ? !chosen : choice.id === chosenId;

                    return (
                        <label
                            key={choice.id ?? 'any'}
                            className={`block cursor-pointer px-3 py-2 text-sm has-[:focus-visible]:outline-3 has-[:focus-visible]:-outline-offset-4 has-[:focus-visible]:outline-ochre ${
                                !checked
                                    ? 'hover:bg-white'
                                    : choice.id === null
                                      ? 'bg-ink text-paper'
                                      : `font-bold ${CHOSEN[noun]}`
                            }`}
                        >
                            <input
                                type="radio"
                                name={`${noun}-facet`}
                                checked={checked}
                                onChange={() => (choice.id === null ? onClear() : onSelect(choice.id))}
                                // A checked radio fires no change, so clicking the chosen option again clears it here...
                                onClick={() => checked && choice.id !== null && onClear()}
                                className="sr-only"
                            />
                            {choice.name}
                        </label>
                    );
                })}
            </div>
        </fieldset>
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
