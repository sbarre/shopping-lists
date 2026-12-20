import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vite-plus/test';

import BulkSheet from './BulkSheet';

const dairy = { id: 1, name: 'Dairy' };
const bakery = { id: 2, name: 'Bakery' };
const costco = { id: 5, name: 'Costco' };
const elsewhere = { id: 9, name: 'Elsewhere' };

function entry(id: number, name: string, groups: (typeof dairy)[], stores: (typeof dairy)[] = []) {
    return { id, list_id: 3, name, quantity: '1', purchased: false, notes: null, groups, stores };
}

const milk = entry(7, 'Milk', [dairy], [elsewhere]);
const bread = entry(8, 'Bread', [dairy, bakery]);
const crisps = entry(9, 'Crisps', [dairy]);

/** PATCHes answer with the sent tags applied, except for the item ids in `failing`. */
function stubPatches(failing: number[] = []) {
    const fetch = vi.fn((url: string, init: RequestInit) => {
        const id = Number(url.split('/').at(-1));

        if (failing.includes(id)) {
            return Promise.resolve(new Response('{}', { status: 500 }));
        }

        const sent = JSON.parse(init.body as string) as { groups: number[]; stores: number[] };
        const item = [milk, bread, crisps].find((candidate) => candidate.id === id)!;
        const all = [dairy, bakery, costco, elsewhere];

        return Promise.resolve(
            new Response(
                JSON.stringify({
                    ...item,
                    groups: all.filter((tag) => sent.groups.includes(tag.id)),
                    stores: all.filter((tag) => sent.stores.includes(tag.id)),
                }),
            ),
        );
    });

    vi.stubGlobal('fetch', fetch);

    return fetch;
}

function renderSheet(items = [milk, bread, crisps]) {
    const onClose = vi.fn();
    const onSaved = vi.fn();

    render(
        <BulkSheet
            items={items}
            listId={3}
            groups={[dairy, bakery]}
            stores={[costco]}
            onClose={onClose}
            onSaved={onSaved}
        />,
    );

    return { onClose, onSaved };
}

const box = (name: string) => screen.getByRole('checkbox', { name }) as HTMLInputElement;

describe('BulkSheet', () => {
    afterEach(() => {
        vi.unstubAllGlobals();
    });

    it("starts each of the list's tags from what the selected items have", () => {
        stubPatches();
        renderSheet();

        expect(screen.getByRole('heading', { name: 'Edit 3 items' })).toBeTruthy();
        expect(box('Dairy').checked).toBe(true);
        expect(box('Bakery').indeterminate).toBe(true);
        expect(box('Costco').checked).toBe(false);
        expect(screen.queryByRole('checkbox', { name: 'Elsewhere' })).toBeNull();
    });

    it('cycles a mixed checkbox back to "leave as is"', async () => {
        stubPatches();
        renderSheet();

        await userEvent.click(box('Bakery'));
        expect([box('Bakery').checked, box('Bakery').indeterminate]).toEqual([true, false]);

        await userEvent.click(box('Bakery'));
        expect([box('Bakery').checked, box('Bakery').indeterminate]).toEqual([false, false]);

        await userEvent.click(box('Bakery'));
        expect(box('Bakery').indeterminate).toBe(true);
    });

    it('saves only the items that change, each with its full new groups and stores', async () => {
        const fetch = stubPatches();
        const { onSaved } = renderSheet();

        await userEvent.click(box('Costco'));
        await userEvent.click(box('Bakery'));
        await userEvent.click(box('Bakery'));
        await userEvent.click(box('Bakery'));
        await userEvent.click(box('Dairy'));
        await userEvent.click(box('Dairy'));
        await userEvent.click(screen.getByRole('button', { name: 'Save' }));

        await waitFor(() => expect(onSaved).toHaveBeenCalled());

        // Ticking Costco changes all three; Bakery went back to mixed and Dairy back to checked...
        expect(fetch.mock.calls.map(([url, init]) => [url, init.method, init.body])).toEqual([
            [
                '/api/lists/3/items/7',
                'PATCH',
                JSON.stringify({ groups: [dairy.id], stores: [elsewhere.id, costco.id] }),
            ],
            ['/api/lists/3/items/8', 'PATCH', JSON.stringify({ groups: [dairy.id, bakery.id], stores: [costco.id] })],
            ['/api/lists/3/items/9', 'PATCH', JSON.stringify({ groups: [dairy.id], stores: [costco.id] })],
        ]);
        expect(onSaved.mock.lastCall?.[0].map((item: { stores: unknown[] }) => item.stores.length)).toEqual([2, 1, 1]);
        expect(onSaved.mock.lastCall?.[1]).toEqual([]);
    });

    it('starts again from the new selection when it changes while open', async () => {
        const fetch = stubPatches();
        const onSaved = vi.fn();
        const sheet = (items: (typeof milk)[]) => (
            <BulkSheet
                items={items}
                listId={3}
                groups={[dairy, bakery]}
                stores={[costco]}
                onClose={() => {}}
                onSaved={onSaved}
            />
        );
        const { rerender } = render(sheet([milk, crisps]));

        expect(box('Bakery').checked).toBe(false);

        // Bread, with Bakery, joins the selection beside the open panel...
        rerender(sheet([milk, crisps, bread]));

        expect(screen.getByRole('heading', { name: 'Edit 3 items' })).toBeTruthy();
        expect(box('Bakery').indeterminate).toBe(true);

        await userEvent.click(screen.getByRole('button', { name: 'Save' }));

        await waitFor(() => expect(onSaved).toHaveBeenCalledWith([], []));
        expect(fetch).not.toHaveBeenCalled();
    });

    it("doesn't send items that end up unchanged", async () => {
        const fetch = stubPatches();
        const { onSaved } = renderSheet();

        await userEvent.click(box('Dairy'));
        await userEvent.click(box('Dairy'));
        await userEvent.click(screen.getByRole('button', { name: 'Save' }));

        await waitFor(() => expect(onSaved).toHaveBeenCalledWith([], []));
        expect(fetch).not.toHaveBeenCalled();
    });

    it('reports which items could not be saved', async () => {
        stubPatches([bread.id]);
        const { onSaved } = renderSheet();

        await userEvent.click(box('Costco'));
        await userEvent.click(screen.getByRole('button', { name: 'Save' }));

        await waitFor(() => expect(onSaved).toHaveBeenCalled());
        expect(onSaved.mock.lastCall?.[0].map((item: { id: number }) => item.id)).toEqual([milk.id, crisps.id]);
        expect(onSaved.mock.lastCall?.[1]).toEqual([bread.id]);
    });

    it('closes without saving on Escape', async () => {
        const fetch = stubPatches();
        const { onClose } = renderSheet();

        await userEvent.click(box('Costco'));
        await userEvent.keyboard('{Escape}');

        expect(onClose).toHaveBeenCalledOnce();
        expect(fetch).not.toHaveBeenCalled();
    });

    it('closes without saving from the Close button', async () => {
        const fetch = stubPatches();
        const { onClose } = renderSheet();

        await userEvent.click(box('Costco'));
        await userEvent.click(screen.getByRole('button', { name: 'Close' }));

        expect(onClose).toHaveBeenCalledOnce();
        expect(fetch).not.toHaveBeenCalled();
    });

    it('says "item" for one', () => {
        stubPatches();
        renderSheet([milk]);

        expect(screen.getByRole('heading', { name: 'Edit 1 item' })).toBeTruthy();
    });
});
