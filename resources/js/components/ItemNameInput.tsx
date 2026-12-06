import { useEffect, useId, useState } from 'react';

/** A catalogue item matching what's typed. */
export interface Match {
    id: number;
    name: string;
}

interface Props {
    ref?: React.Ref<HTMLInputElement>;
    /** Ids of items already here (to buy on the list, or in the recipe): suggested, but not added again. */
    already: number[];
    /** What a suggestion that's already here says. */
    alreadyLabel?: string;
    value: string;
    onChange: (value: string) => void;
    onPick: (match: Match) => void;
}

const MAX_MATCHES = 8;

export default function ItemNameInput({
    ref,
    already,
    alreadyLabel = 'Already on the list',
    value,
    onChange,
    onPick,
}: Props) {
    const listboxId = useId();
    const [matches, setMatches] = useState<Match[]>([]);
    const [open, setOpen] = useState(false);
    const [active, setActive] = useState(-1);

    useEffect(() => {
        const query = value.trim();

        if (query === '') {
            return;
        }

        const controller = new AbortController();
        const timer = setTimeout(async () => {
            try {
                const response = await fetch(`/api/items?q=${encodeURIComponent(query)}`, {
                    headers: { Accept: 'application/json' },
                    signal: controller.signal,
                });

                if (response.ok) {
                    setMatches(((await response.json()) as Match[]).slice(0, MAX_MATCHES));
                    setActive(-1);
                }
            } catch {
                // Aborted by a newer query, or offline: suggestions are optional...
            }
        }, 150);

        return () => {
            clearTimeout(timer);
            controller.abort();
        };
    }, [value]);

    const shown = open && value.trim() !== '' ? matches : [];

    function pick(match: Match) {
        setOpen(false);
        onChange('');

        if (!already.includes(match.id)) {
            onPick(match);
        }
    }

    function handleKeyDown(event: React.KeyboardEvent<HTMLInputElement>) {
        if (event.key === 'ArrowDown' && matches.length > 0) {
            event.preventDefault();
            setOpen(true);
            setActive((index) => (index + 1) % matches.length);
        } else if (event.key === 'ArrowUp' && shown.length > 0) {
            event.preventDefault();
            setActive((index) => (index <= 0 ? shown.length - 1 : index - 1));
        } else if (event.key === 'Enter' && shown[active]) {
            event.preventDefault();
            pick(shown[active]);
        } else if (event.key === 'Enter') {
            // Submit from code: the browser's own Enter submission dismisses the iOS keyboard...
            event.preventDefault();
            setOpen(false);
            event.currentTarget.form?.requestSubmit();
        } else if (event.key === 'Escape') {
            setOpen(false);
        }
    }

    return (
        <div className="relative min-w-0 flex-1">
            <input
                ref={ref}
                role="combobox"
                aria-label="Item name"
                aria-autocomplete="list"
                aria-expanded={shown.length > 0}
                aria-controls={listboxId}
                aria-activedescendant={shown[active] ? `${listboxId}-${active}` : undefined}
                value={value}
                onChange={(event) => {
                    onChange(event.target.value);
                    setOpen(true);
                }}
                onKeyDown={handleKeyDown}
                onBlur={() => setOpen(false)}
                placeholder="Add an item…"
                autoComplete="off"
                className="field"
            />

            {shown.length > 0 && (
                <ul
                    id={listboxId}
                    role="listbox"
                    aria-label="Existing items"
                    className="absolute inset-x-0 top-full z-10 mt-1 divide-y divide-ink border-2 border-ink bg-paper shadow-hard"
                >
                    {shown.map((match, index) => (
                        <li
                            key={match.id}
                            id={`${listboxId}-${index}`}
                            role="option"
                            aria-selected={index === active}
                            // Keep focus in the input so the blur doesn't close the list before the click lands...
                            onMouseDown={(event) => event.preventDefault()}
                            onClick={() => pick(match)}
                            className={`cursor-pointer px-3 py-2 ${index === active ? 'bg-kraft' : 'hover:bg-white'}`}
                        >
                            <span className="block text-sm font-semibold">{match.name}</span>
                            {already.includes(match.id) && (
                                <span className="block text-xs text-bark">{alreadyLabel}</span>
                            )}
                        </li>
                    ))}
                </ul>
            )}
        </div>
    );
}
