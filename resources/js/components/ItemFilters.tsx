import type { ItemFilter, Status } from '../itemFilters';

interface Props {
    filter: ItemFilter;
    onChange: (filter: ItemFilter) => void;
}

const STATUSES: { value: Status; label: string }[] = [
    { value: 'all', label: 'All' },
    { value: 'to-buy', label: 'To buy' },
    { value: 'bought', label: 'Bought' },
];

export default function ItemFilters({ filter, onChange }: Props) {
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

            <input
                type="search"
                value={filter.text}
                onChange={(event) => onChange({ ...filter, text: event.target.value })}
                placeholder="Filter by name…"
                aria-label="Filter items by name"
                autoComplete="off"
                className="field"
            />
        </div>
    );
}
