import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vite-plus/test';

import ActivityFeed, { PAGE_SIZE, type ActivityEntry } from './ActivityFeed';

function entry(id: number, overrides: Partial<ActivityEntry> = {}): ActivityEntry {
    return {
        id,
        action: 'updated',
        changes: { purchased: { from: false, to: true } },
        at: new Date().toISOString(),
        actor: { id: 1, name: 'Sam' },
        item: { id: 10, name: 'Milk' },
        list: { id: 3, name: 'Weekly' },
        ...overrides,
    };
}

/** Event ids counting down from `from`, the way the feed pages them. */
function page(from: number, count: number): ActivityEntry[] {
    return Array.from({ length: count }, (_, index) => entry(from - index));
}

describe('ActivityFeed', () => {
    afterEach(() => {
        vi.unstubAllGlobals();
    });

    it('shows each event with its item, list, sentence, and time', () => {
        render(<ActivityFeed initial={[entry(1, { action: 'deleted', actor: null })]} />);

        const item = screen.getByRole('listitem');
        expect(item.textContent).toBe('Milk on WeeklyA former user deleted this · just now');
        expect(screen.getByRole('link', { name: 'Milk' }).getAttribute('href')).toBe('/lists/3');
    });

    it('says so when there is no activity', () => {
        render(<ActivityFeed initial={[]} />);

        expect(screen.getByText('No activity yet.')).toBeTruthy();
    });

    it('loads older activity after the oldest shown, until a short page', async () => {
        const fetch = vi
            .fn()
            .mockResolvedValueOnce(new Response(JSON.stringify(page(100, PAGE_SIZE))))
            .mockResolvedValueOnce(new Response(JSON.stringify(page(0, 1))));
        vi.stubGlobal('fetch', fetch);

        render(<ActivityFeed initial={page(200, PAGE_SIZE)} />);

        await userEvent.click(screen.getByRole('button', { name: 'Load older' }));
        expect(fetch).toHaveBeenLastCalledWith('/api/events?before=101', expect.anything());
        expect(await screen.findAllByRole('listitem')).toHaveLength(200);

        await userEvent.click(screen.getByRole('button', { name: 'Load older' }));
        expect(fetch).toHaveBeenLastCalledWith('/api/events?before=1', expect.anything());
        expect(await screen.findAllByRole('listitem')).toHaveLength(201);
        expect(screen.queryByRole('button', { name: 'Load older' })).toBeNull();
    });

    it('hides "Load older" when the first page is already short', () => {
        render(<ActivityFeed initial={page(5, 5)} />);

        expect(screen.queryByRole('button', { name: 'Load older' })).toBeNull();
    });

    it('keeps what it has and says so when loading older fails', async () => {
        vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response('', { status: 500 })));

        render(<ActivityFeed initial={page(200, PAGE_SIZE)} />);
        await userEvent.click(screen.getByRole('button', { name: 'Load older' }));

        expect(await screen.findByText(/Couldn't load older activity/)).toBeTruthy();
        expect(screen.getAllByRole('listitem')).toHaveLength(PAGE_SIZE);
        expect(screen.getByRole('button', { name: 'Load older' })).toBeTruthy();
    });
});
