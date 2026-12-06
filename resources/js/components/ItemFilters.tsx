import { useRef } from 'react';
import { XCircleIcon } from '@heroicons/react/24/solid';

import type { ItemFilter, Status } from '../itemFilters';

interface Props {
    filter: ItemFilter;
    onChange: (filter: ItemFilter) => void;
    /** Shown at the end of the name filter's line. */
    children?: React.ReactNode;
}

const STATUSES: { value: Status; label: string }[] = [
    { value: 'to-buy', label: 'To buy' },
    { value: 'bought', label: 'Bought' },
    { value: 'all', label: 'All' },
];

export default function ItemFilters({ filter, onChange, children }: Props) {
    const textInput = useRef<HTMLInputElement>(null);

    return (
        <div className="mb-4 space-y-2">
            <fieldset className="flex divide-x-2 divide-ink border-2 border-ink">
                <legend className="sr-only">Show</legend>
                {STATUSES.map(({ value, label }) => (
                    <label
                        key={value}
                        className={`flex-1 cursor-pointer py-2 text-center text-sm font-bold has-[:focus-visible]:outline-3 has-[:focus-visible]:-outline-offset-4 has-[:focus-visible]:outline-ochre ${
                            filter.status === value ? 'bg-ink text-paper' : 'bg-paper hover:bg-white'
                        }`}
                    >
                        <input
                            type="radio"
                            name="status"
                            value={value}
                            checked={filter.status === value}
                            onChange={() => onChange({ ...filter, status: value })}
                            className="sr-only"
                        />
                        {label}
                    </label>
                ))}
            </fieldset>

            <div className="flex items-center gap-1">
                <div className="relative min-w-0 flex-1">
                    <input
                        ref={textInput}
                        type="search"
                        value={filter.text}
                        onChange={(event) => onChange({ ...filter, text: event.target.value })}
                        placeholder="Filter by name…"
                        aria-label="Filter items by name"
                        autoComplete="off"
                        className="field pr-11 [&::-webkit-search-cancel-button]:appearance-none"
                    />
                    {filter.text !== '' && (
                        <button
                            type="button"
                            onClick={() => {
                                onChange({ ...filter, text: '' });
                                textInput.current?.focus();
                            }}
                            aria-label="Clear name filter"
                            className="absolute inset-y-0 right-0 flex cursor-pointer items-center px-2.5 text-bark hover:text-ink"
                        >
                            <XCircleIcon aria-hidden className="size-6" />
                        </button>
                    )}
                </div>
                {children}
            </div>
        </div>
    );
}
