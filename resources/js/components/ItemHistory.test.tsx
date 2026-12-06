import { render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vite-plus/test';

import ItemHistory, { LastUpdatedBy } from './ItemHistory';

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

        render(<ItemHistory itemId={12} listId={3} />);

        expect(screen.getByText('Loading history…')).toBeTruthy();

        const entries = await screen.findAllByRole('listitem');
        expect(fetch).toHaveBeenCalledWith('/api/items/12/events', expect.anything());
        expect(entries.map((entry) => entry.textContent)).toEqual([
            'Sam marked this bought · 2h ago',
            'A former user added this · 2h ago',
        ]);
        expect(entries[0].querySelector('time')?.getAttribute('dateTime')).toBe(twoHoursAgo);
    });

    it('says which list a change happened on when it was another one', async () => {
        const at = new Date().toISOString();
        respondWith(
            new Response(
                JSON.stringify([
                    {
                        id: 2,
                        action: 'updated',
                        changes: { purchased: { from: false, to: true } },
                        at,
                        actor: { id: 1, name: 'Sam' },
                        list: { id: 5, name: 'Costco' },
                    },
                    { id: 1, action: 'created', changes: {}, at, actor: null, list: { id: 3, name: 'Weekly' } },
                ]),
            ),
        );

        render(<ItemHistory itemId={12} listId={3} />);

        const entries = await screen.findAllByRole('listitem');
        expect(entries.map((entry) => entry.textContent)).toEqual([
            'Sam marked this bought on Costco · just now',
            'A former user added this · just now',
        ]);
    });

    it('says so when the history cannot be loaded', async () => {
        respondWith(new Response('', { status: 404 }));

        render(<ItemHistory itemId={12} listId={3} />);

        expect(await screen.findByText(/Couldn't load the history/)).toBeTruthy();
    });
});

describe('LastUpdatedBy', () => {
    afterEach(() => {
        vi.unstubAllGlobals();
    });

    const at = new Date().toISOString();

    it("names whoever made the item's newest change", async () => {
        const fetch = respondWith(
            new Response(
                JSON.stringify([
                    { id: 2, action: 'updated', changes: {}, at, actor: { id: 2, name: 'Alex' } },
                    { id: 1, action: 'created', changes: {}, at, actor: { id: 1, name: 'Sam' } },
                ]),
            ),
        );

        render(<LastUpdatedBy itemId={12} />);

        expect(await screen.findByText('Last updated by Alex')).toBeTruthy();
        expect(fetch).toHaveBeenCalledWith('/api/items/12/events', expect.anything());
    });

    it('says "a former user" once that account is gone', async () => {
        respondWith(new Response(JSON.stringify([{ id: 1, action: 'created', changes: {}, at, actor: null }])));

        render(<LastUpdatedBy itemId={12} />);

        expect(await screen.findByText('Last updated by a former user')).toBeTruthy();
    });

    it('shows nothing while loading or when loading fails', async () => {
        const fetch = respondWith(new Response('', { status: 500 }));

        const { container } = render(<LastUpdatedBy itemId={12} />);

        expect(container.textContent).toBe('');
        await vi.waitFor(() => expect(fetch).toHaveBeenCalled());
        await new Promise((resolve) => setTimeout(resolve, 0));
        expect(container.textContent).toBe('');
    });
});
