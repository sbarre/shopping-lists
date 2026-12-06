import { render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vite-plus/test';

import ItemHistory from './ItemHistory';

function respondWith(response: Response) {
    const fetch = vi.fn(() => Promise.resolve(response));

    vi.stubGlobal('fetch', fetch);

    return fetch;
}

describe('ItemHistory', () => {
    afterEach(() => {
        vi.unstubAllGlobals();
    });

    it("loads the item's events and lists them newest first, as sentences with times", async () => {
        const twoHoursAgo = new Date(Date.now() - 2 * 3600 * 1000).toISOString();
        const fetch = respondWith(
            new Response(
                JSON.stringify([
                    {
                        id: 2,
                        action: 'updated',
                        changes: { purchased: { from: false, to: true } },
                        at: twoHoursAgo,
                        actor: { id: 1, name: 'Sam' },
                    },
                    { id: 1, action: 'created', changes: {}, at: twoHoursAgo, actor: null },
                ]),
            ),
        );

        render(<ItemHistory itemId={12} />);

        expect(screen.getByText('Loading history…')).toBeTruthy();

        const entries = await screen.findAllByRole('listitem');
        expect(fetch).toHaveBeenCalledWith('/api/items/12/events', expect.anything());
        expect(entries.map((entry) => entry.textContent)).toEqual([
            'Sam marked this bought · 2h ago',
            'A former user added this · 2h ago',
        ]);
        expect(entries[0].querySelector('time')?.getAttribute('dateTime')).toBe(twoHoursAgo);
    });

    it('says so when the history cannot be loaded', async () => {
        respondWith(new Response('', { status: 404 }));

        render(<ItemHistory itemId={12} />);

        expect(await screen.findByText(/Couldn't load the history/)).toBeTruthy();
    });
});
