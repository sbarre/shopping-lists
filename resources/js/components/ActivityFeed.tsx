import { useState } from 'react';
import { Link } from '@inertiajs/react';

import { describeEvent, timeAgo, type ItemEvent } from '../itemHistory';

export interface ActivityEntry extends ItemEvent {
    item: { id: number; name: string };
    list: { id: number; name: string };
}

/** Matches the server's page size: a shorter page means there's nothing older. */
export const PAGE_SIZE = 100;

export default function ActivityFeed({ initial }: { initial: ActivityEntry[] }) {
    const [entries, setEntries] = useState(initial);
    const [hasOlder, setHasOlder] = useState(initial.length === PAGE_SIZE);
    const [loading, setLoading] = useState(false);
    const [error, setError] = useState<string | null>(null);

    async function loadOlder() {
        const oldest = entries.at(-1);

        if (!oldest) {
            return;
        }

        setLoading(true);
        setError(null);

        try {
            const response = await fetch(`/api/events?before=${oldest.id}`, {
                headers: { Accept: 'application/json' },
            });

            if (!response.ok) {
                throw new Error(`HTTP ${response.status}`);
            }

            const older = (await response.json()) as ActivityEntry[];

            setEntries((current) => [...current, ...older]);
            setHasOlder(older.length === PAGE_SIZE);
        } catch {
            setError("Couldn't load older activity. Try again.");
        } finally {
            setLoading(false);
        }
    }

    if (entries.length === 0) {
        return <p className="text-sm text-bark">No activity yet.</p>;
    }

    return (
        <div className="space-y-4">
            <ol aria-label="Activity" className="card divide-y-2 divide-ink">
                {entries.map((entry) => (
                    <li key={entry.id} className="px-4 py-3 text-sm">
                        <p>
                            <Link
                                href={`/lists/${entry.list.id}`}
                                className="font-semibold underline-offset-4 hover:underline"
                            >
                                {entry.item.name}
                            </Link>
                            <span className="text-bark"> on {entry.list.name}</span>
                        </p>
                        <p>
                            {describeEvent(entry)}
                            <span className="text-bark">
                                {' · '}
                                <time dateTime={entry.at} title={new Date(entry.at).toLocaleString()}>
                                    {timeAgo(entry.at)}
                                </time>
                            </span>
                        </p>
                    </li>
                ))}
            </ol>

            {error && <p className="error">{error}</p>}

            {hasOlder && (
                <button type="button" onClick={loadOlder} disabled={loading} className="btn btn-secondary w-full">
                    {loading ? 'Loading…' : 'Load older'}
                </button>
            )}
        </div>
    );
}
