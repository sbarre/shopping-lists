import { useEffect, useState } from 'react';

import { describeEvent, timeAgo, type ItemEvent } from '../itemHistory';

type State = { status: 'loading' } | { status: 'failed' } | { status: 'loaded'; events: ItemEvent[] };

/** The item's events, newest first, fetched when the component mounts. */
function useItemEvents(itemId: number): State {
    const [state, setState] = useState<State>({ status: 'loading' });

    useEffect(() => {
        const controller = new AbortController();

        fetch(`/api/items/${itemId}/events`, { headers: { Accept: 'application/json' }, signal: controller.signal })
            .then(async (response) => {
                if (!response.ok) {
                    throw new Error(`HTTP ${response.status}`);
                }

                setState({ status: 'loaded', events: (await response.json()) as ItemEvent[] });
            })
            .catch(() => {
                if (!controller.signal.aborted) {
                    setState({ status: 'failed' });
                }
            });

        return () => controller.abort();
    }, [itemId]);

    return state;
}

export function LastUpdatedBy({ itemId }: { itemId: number }) {
    const state = useItemEvents(itemId);
    const newest = state.status === 'loaded' ? state.events[0] : undefined;

    if (!newest) {
        return null;
    }

    return <p className="text-sm text-bark">Last updated by {newest.actor?.name ?? 'a former user'}</p>;
}

/** `listId` is the list it's seen from: changes made on other lists say where. */
export default function ItemHistory({ itemId, listId }: { itemId: number; listId: number }) {
    const state = useItemEvents(itemId);

    if (state.status === 'loading') {
        return <p className="text-sm text-bark">Loading history…</p>;
    }

    if (state.status === 'failed') {
        return <p className="error">Couldn't load the history. Close the sheet and try again.</p>;
    }

    return (
        <ol aria-label="Item history" className="max-h-80 divide-y-2 divide-ink overflow-y-auto border-2 border-ink">
            {state.events.map((event) => (
                <li key={event.id} className="bg-paper px-3 py-2 text-sm">
                    {describeEvent(event, listId)}
                    <span className="text-bark">
                        {' · '}
                        <time dateTime={event.at} title={new Date(event.at).toLocaleString()}>
                            {timeAgo(event.at)}
                        </time>
                    </span>
                </li>
            ))}
        </ol>
    );
}
