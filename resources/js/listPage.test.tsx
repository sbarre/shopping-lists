import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vite-plus/test';

import { BOUGHT_DELAY_MS } from './components/ItemRow';
import Show from './pages/Lists/Show';

vi.mock('@inertiajs/react', () => ({
    Link: ({ href, children, ...rest }: { href: string; children: React.ReactNode }) => (
        <a href={href} {...rest}>
            {children}
        </a>
    ),
    router: { visit: vi.fn(), reload: vi.fn(), put: vi.fn(), delete: vi.fn() },
}));

const list = { id: 1, name: 'Weekly' };

type Tag = { id: number; name: string };

function entry(id: number, name: string, purchased: boolean, stores: Tag[] = [], groups: Tag[] = []) {
    return { id, list_id: list.id, name, quantity: '1', purchased, groups, stores };
}

/** Search suggests `matches`; adding answers with `added`; everything else succeeds. */
function stubApi(matches: { id: number; name: string }[], added?: { status: number; body: unknown }) {
    const fetch = vi.fn((url: string, init?: RequestInit) => {
        if (url.startsWith('/api/items?')) {
            return Promise.resolve(new Response(JSON.stringify(matches)));
        }

        if (init?.method === 'POST' && added) {
            return Promise.resolve(new Response(JSON.stringify(added.body), { status: added.status }));
        }

        return Promise.resolve(new Response('[]'));
    });

    vi.stubGlobal('fetch', fetch);

    return fetch;
}

function renderPage(
    items: ReturnType<typeof entry>[],
    storeFilter: number | null = null,
    stores: Tag[] = [],
    groupFilter: number | null = null,
    groups: Tag[] = [],
    recipes: (Tag & { item_ids: number[] })[] = [],
) {
    render(
        <Show
            list={list}
            items={items}
            groups={groups}
            stores={stores}
            recipes={recipes}
            storeFilter={storeFilter}
            groupFilter={groupFilter}
        />,
    );
}

/** Each part's subtitle with the names of its rows. */
function parts(): [string, string[]][] {
    return screen.getAllByRole('list').map((part) => [
        part.getAttribute('aria-label') ?? '',
        within(part)
            .getAllByRole('checkbox')
            .map((checkbox) => checkbox.getAttribute('aria-label')!.replace(/^Mark (.*) as .*$/, '$1')),
    ]);
}

async function pick(typed: string, option: string | RegExp) {
    await userEvent.type(screen.getByRole('combobox', { name: 'Item name' }), typed);
    await userEvent.click(await screen.findByRole('option', { name: option }));
}

describe('List page', () => {
    afterEach(() => {
        vi.unstubAllGlobals();
        vi.useRealTimers();
    });

    it('adds a picked suggestion to the list by name', async () => {
        const fetch = stubApi([{ id: 3, name: 'Crisps' }], { status: 201, body: entry(3, 'Crisps', false) });
        renderPage([entry(7, 'Eggs', false)]);

        await pick('Cri', 'Crisps');

        expect(await screen.findByRole('checkbox', { name: 'Mark Crisps as bought' })).toBeTruthy();
        expect(fetch).toHaveBeenCalledWith(
            '/api/lists/1/items',
            expect.objectContaining({ method: 'POST', body: JSON.stringify({ name: 'Crisps' }) }),
        );
    });

    it('shows an item bought here as to buy again rather than adding a second row', async () => {
        stubApi([{ id: 7, name: 'Eggs' }], { status: 200, body: entry(7, 'Eggs', false) });
        renderPage([entry(7, 'Eggs', true)]);

        await pick('Egg', 'Eggs');

        expect(await screen.findByRole('checkbox', { name: 'Mark Eggs as bought' })).toBeTruthy();
        expect(within(screen.getByRole('list')).getAllByRole('listitem')).toHaveLength(1);
    });

    it('does nothing when the picked suggestion is already to buy here', async () => {
        const fetch = stubApi([{ id: 7, name: 'Eggs' }]);
        renderPage([entry(7, 'Eggs', false)]);

        await pick('Egg', /Eggs.*Already on the list/);

        expect(screen.queryByRole('listbox')).toBeNull();
        expect(fetch.mock.calls.filter(([, init]) => init?.method === 'POST')).toHaveLength(0);
        expect((screen.getByRole('combobox', { name: 'Item name' }) as HTMLInputElement).value).toBe('');
    });

    it("ticks an item through this list's address once the undo time is up, then hides it", async () => {
        vi.useFakeTimers();
        const fetch = stubApi([]);
        renderPage([entry(7, 'Eggs', false)]);

        act(() => {
            fireEvent.click(screen.getByRole('checkbox', { name: 'Mark Eggs as bought' }));
        });
        expect(fetch.mock.calls.filter(([, init]) => init?.method === 'PATCH')).toHaveLength(0);
        expect(screen.getByRole('checkbox', { name: /Eggs/ })).toBeTruthy();

        act(() => {
            vi.advanceTimersByTime(BOUGHT_DELAY_MS);
        });

        expect(fetch).toHaveBeenCalledWith(
            '/api/lists/1/items/7',
            expect.objectContaining({ method: 'PATCH', body: JSON.stringify({ purchased: true }) }),
        );
        expect(screen.queryByRole('checkbox', { name: /Eggs/ })).toBeNull();
    });

    it("treats a remembered store this list doesn't offer as no filter", () => {
        const costco = { id: 1, name: 'Costco' };
        stubApi([]);
        renderPage([entry(7, 'Eggs', false, [costco]), entry(8, 'Milk', false)], 2, [costco]);

        expect(screen.getAllByRole('checkbox')).toHaveLength(2);
    });

    it("splits the list by the chosen store: that store's items first, then the untagged ones under Other", async () => {
        const costco = { id: 1, name: 'Costco' };
        stubApi([]);
        renderPage(
            [entry(7, 'Milk', false, [costco]), entry(8, 'Eggs', false), entry(9, 'Bread', true, [costco])],
            costco.id,
            [costco],
        );
        await userEvent.click(screen.getByRole('radio', { name: 'All' }));

        const names = (list: HTMLElement) =>
            within(list)
                .getAllByRole('listitem')
                .map((row) => row.textContent);

        expect(screen.getAllByRole('heading', { level: 2 }).map((heading) => heading.textContent)).toEqual([
            'Costco',
            'Other',
        ]);
        expect(names(screen.getByRole('list', { name: 'Costco' }))).toEqual(['MilkCostco', 'BreadCostco']);
        expect(names(screen.getByRole('list', { name: 'Other' }))).toEqual(['Eggs']);
    });

    it('leaves out a part with nothing in it', () => {
        const costco = { id: 1, name: 'Costco' };
        stubApi([]);
        renderPage([entry(8, 'Eggs', false)], costco.id, [costco]);

        expect(screen.queryByRole('heading', { name: 'Costco' })).toBeNull();
        expect(screen.getByRole('list', { name: 'Other' })).toBeTruthy();
    });

    it("splits by the chosen group without hiding other groups' items", () => {
        const dairy = { id: 4, name: 'Dairy' };
        const bakery = { id: 5, name: 'Bakery' };
        stubApi([]);
        renderPage(
            [entry(7, 'Milk', false, [], [dairy]), entry(8, 'Eggs', false), entry(9, 'Bread', false, [], [bakery])],
            null,
            [],
            dairy.id,
            [dairy, bakery],
        );

        expect(parts()).toEqual([
            ['Dairy', ['Milk']],
            ['Other', ['Bread', 'Eggs']],
        ]);
    });

    it('splits by group within the store when both are chosen, then everything else', () => {
        const costco = { id: 1, name: 'Costco' };
        const dairy = { id: 4, name: 'Dairy' };
        const bakery = { id: 5, name: 'Bakery' };
        stubApi([]);
        renderPage(
            [
                entry(7, 'Milk', false, [costco], [dairy]),
                entry(8, 'Crisps', false, [costco]),
                entry(9, 'Cheese', false, [], [dairy]),
                entry(10, 'Eggs', false),
                entry(11, 'Bagels', false, [costco], [bakery]),
                entry(12, 'Bread', false, [], [bakery]),
            ],
            costco.id,
            [costco],
            dairy.id,
            [dairy, bakery],
        );

        expect(parts()).toEqual([
            ['Dairy - Costco', ['Milk']],
            ['Other - Costco', ['Bagels', 'Crisps']],
            ['Other', ['Bread', 'Cheese', 'Eggs']],
        ]);
    });

    it('keeps the store, group, and recipe filters in the nav bar, in that order, and Edit in the header', () => {
        stubApi([]);
        renderPage(
            [],
            null,
            [{ id: 1, name: 'Costco' }],
            null,
            [{ id: 4, name: 'Dairy' }],
            [{ id: 3, name: 'Pancakes', item_ids: [] }],
        );

        const bar = screen.getByRole('navigation', { name: 'List tools' });
        const controls = [...bar.querySelectorAll('select, a, button')].map(
            (control) => control.getAttribute('aria-label') ?? control.textContent,
        );

        expect(controls).toEqual(['Filter by store', 'Filter by group', 'Filter by recipe']);
        expect(within(screen.getByRole('banner')).getByRole('link', { name: 'Edit list' }).getAttribute('href')).toBe(
            '/lists/1/edit',
        );
    });

    it("shows only the chosen recipe's items, alongside the store filter, until its button clears it", async () => {
        const costco = { id: 1, name: 'Costco' };
        const coop = { id: 2, name: 'Co-op' };
        stubApi([]);
        renderPage(
            [entry(7, 'Flour', false, [costco]), entry(8, 'Eggs', false, [coop]), entry(9, 'Milk', false, [costco])],
            costco.id,
            [costco, coop],
            null,
            [],
            [{ id: 3, name: 'Banana pancakes', item_ids: [7, 8] }],
        );

        await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Filter by recipe' }), 'Banana pancakes');
        expect(parts()).toEqual([['Costco', ['Flour']]]);

        const chips = screen.getAllByRole('button', { name: /^Showing / }).map((chip) => chip.textContent);
        expect(chips).toEqual(['Costco×', 'Banana pan…×']);

        await userEvent.click(screen.getByRole('button', { name: 'Showing Banana pancakes. Clear recipe filter' }));
        expect(parts()).toEqual([['Costco', ['Flour', 'Milk']]]);
        expect(screen.queryByRole('button', { name: /Clear recipe filter/ })).toBeNull();
    });
});

describe('List page status filter', () => {
    afterEach(() => {
        vi.unstubAllGlobals();
    });

    it('starts on To buy, and Clear filters goes back to it', async () => {
        stubApi([]);
        renderPage([entry(7, 'Eggs', false), entry(8, 'Milk', true)]);

        expect((screen.getByRole('radio', { name: 'To buy' }) as HTMLInputElement).checked).toBe(true);
        expect(screen.getAllByRole('checkbox').map((box) => box.getAttribute('aria-label'))).toEqual([
            'Mark Eggs as bought',
        ]);

        await userEvent.click(screen.getByRole('radio', { name: 'All' }));
        await userEvent.type(screen.getByRole('searchbox', { name: 'Filter items by name' }), 'zzz');
        expect(screen.getByText('No items match these filters.')).toBeTruthy();

        await userEvent.click(screen.getByRole('button', { name: 'Clear filters' }));
        expect((screen.getByRole('radio', { name: 'To buy' }) as HTMLInputElement).checked).toBe(true);
        expect(screen.getAllByRole('checkbox')).toHaveLength(1);
    });

    it('says when nothing is left to buy', () => {
        stubApi([]);
        renderPage([entry(8, 'Milk', true)]);

        expect(screen.getByText('Nothing left to buy.')).toBeTruthy();
        expect(screen.queryByRole('button', { name: 'Clear filters' })).toBeNull();
    });
});

describe('Bulk edit on the list page', () => {
    const costco = { id: 1, name: 'Costco' };

    /** PATCHes answer with the sent stores applied; items in `failing` fail. */
    function stubPatches(items: ReturnType<typeof entry>[], failing: number[] = []) {
        const fetch = vi.fn((url: string, init?: RequestInit) => {
            const id = Number(url.split('/').at(-1));

            if (init?.method !== 'PATCH') {
                return Promise.resolve(new Response('[]'));
            }

            if (failing.includes(id)) {
                return Promise.resolve(new Response('{}', { status: 500 }));
            }

            const sent = JSON.parse(init.body as string) as { stores: number[] };
            const item = items.find((candidate) => candidate.id === id)!;

            return Promise.resolve(
                new Response(JSON.stringify({ ...item, stores: [costco].filter((s) => sent.stores.includes(s.id)) })),
            );
        });

        vi.stubGlobal('fetch', fetch);

        return fetch;
    }

    const eggs = entry(7, 'Eggs', false);
    const milk = entry(8, 'Milk', false);

    function renderList() {
        render(
            <Show
                list={list}
                items={[eggs, milk]}
                groups={[]}
                stores={[costco]}
                recipes={[]}
                storeFilter={null}
                groupFilter={null}
            />,
        );
    }

    async function select(...names: string[]) {
        await userEvent.click(screen.getByRole('button', { name: 'Bulk edit' }));

        for (const name of names) {
            await userEvent.click(screen.getByText(name));
        }
    }

    afterEach(() => {
        vi.unstubAllGlobals();
    });

    it('switches into select mode and out again with Cancel or Escape, starting with nothing selected', async () => {
        stubPatches([eggs, milk]);
        renderList();

        const nameRow = screen.getByRole('searchbox', { name: 'Filter items by name' }).parentElement!.parentElement;
        expect(screen.getByRole('button', { name: 'Bulk edit' }).parentElement).toBe(nameRow);

        await select();
        expect(screen.queryByRole('checkbox', { name: /Mark Eggs/ })).toBeNull();
        expect((screen.getByRole('button', { name: 'Edit 0 items' }) as HTMLButtonElement).disabled).toBe(true);

        await userEvent.click(screen.getByRole('checkbox', { name: 'Select Eggs' }));
        expect((screen.getByRole('button', { name: 'Edit 1 item' }) as HTMLButtonElement).disabled).toBe(false);

        await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
        expect(screen.getByRole('checkbox', { name: 'Mark Eggs as bought' })).toBeTruthy();
        expect(screen.queryByRole('button', { name: /^Edit \d/ })).toBeNull();

        await select('Eggs');
        await userEvent.keyboard('{Escape}');
        expect(screen.getByRole('checkbox', { name: 'Mark Eggs as bought' })).toBeTruthy();

        await select();
        expect(screen.getByRole('button', { name: 'Edit 0 items' })).toBeTruthy();
    });

    it('closes only the bulk sheet on Escape, staying in select mode', async () => {
        const fetch = stubPatches([eggs, milk]);
        renderList();

        await select('Eggs');
        await userEvent.click(screen.getByRole('button', { name: 'Edit 1 item' }));
        await userEvent.keyboard('{Escape}');

        expect(screen.queryByRole('heading', { name: 'Edit 1 item' })).toBeNull();
        expect((screen.getByRole('checkbox', { name: 'Select Eggs' }) as HTMLInputElement).checked).toBe(true);
        expect(fetch.mock.calls.filter(([, init]) => init?.method === 'PATCH')).toHaveLength(0);
    });

    it('has no select button when the list offers no groups or stores', () => {
        stubPatches([eggs]);
        render(
            <Show
                list={list}
                items={[eggs]}
                groups={[]}
                stores={[]}
                recipes={[]}
                storeFilter={null}
                groupFilter={null}
            />,
        );

        expect(screen.queryByRole('button', { name: 'Bulk edit' })).toBeNull();
    });

    it('deselects an item a filter hides', async () => {
        stubPatches([eggs, milk]);
        renderList();

        await select('Eggs', 'Milk');
        await userEvent.type(screen.getByRole('searchbox', { name: 'Filter items by name' }), 'egg');
        expect(screen.getByRole('button', { name: 'Edit 1 item' })).toBeTruthy();

        await userEvent.click(screen.getByRole('button', { name: 'Clear name filter' }));
        expect((screen.getByRole('checkbox', { name: 'Select Milk' }) as HTMLInputElement).checked).toBe(false);
    });

    it('bulk-edits the selected items, shows their new tags, and leaves select mode', async () => {
        const fetch = stubPatches([eggs, milk]);
        renderList();

        await select('Eggs', 'Milk');
        await userEvent.click(screen.getByRole('button', { name: 'Edit 2 items' }));
        await userEvent.click(screen.getByRole('checkbox', { name: 'Costco' }));
        await userEvent.click(screen.getByRole('button', { name: 'Save' }));

        expect(await screen.findByRole('checkbox', { name: 'Mark Eggs as bought' })).toBeTruthy();
        expect(within(screen.getByRole('list')).getAllByText('Costco')).toHaveLength(2);
        expect(fetch.mock.calls.filter(([, init]) => init?.method === 'PATCH')).toHaveLength(2);
    });

    it('keeps the items that failed selected and says how many', async () => {
        stubPatches([eggs, milk], [milk.id]);
        renderList();

        await select('Eggs', 'Milk');
        await userEvent.click(screen.getByRole('button', { name: 'Edit 2 items' }));
        await userEvent.click(screen.getByRole('checkbox', { name: 'Costco' }));
        await userEvent.click(screen.getByRole('button', { name: 'Save' }));

        expect(await screen.findByText("1 item couldn't be saved. Try again.")).toBeTruthy();
        expect((screen.getByRole('checkbox', { name: 'Select Milk' }) as HTMLInputElement).checked).toBe(true);
        expect((screen.getByRole('checkbox', { name: 'Select Eggs' }) as HTMLInputElement).checked).toBe(false);
        expect(within(screen.getByRole('list')).getAllByText('Costco')).toHaveLength(1);
    });
});

describe('List page kept in step with other people', () => {
    const costco = { id: 1, name: 'Costco' };
    const eggs = entry(7, 'Eggs', false);
    const milk = entry(8, 'Milk', false);

    /** Serves the list's items (or a failure status); echoes PATCHes and answers POSTs with `added`. */
    function stubServer(items: ReturnType<typeof entry>[], added?: ReturnType<typeof entry>) {
        const server = { items, status: 200, hold: null as Promise<void> | null };
        const fetch = vi.fn(async (url: string, init?: RequestInit) => {
            if (url === `/api/lists/${list.id}`) {
                const answer = { status: server.status, items: server.items };

                await server.hold;

                return answer.status === 200
                    ? new Response(JSON.stringify({ ...list, items: answer.items }))
                    : new Response('{}', { status: answer.status });
            }

            if (init?.method === 'POST' && added) {
                return new Response(JSON.stringify(added), { status: 201 });
            }

            return new Response('[]');
        });

        vi.stubGlobal('fetch', fetch);

        return { server, refreshes: () => fetch.mock.calls.filter(([url]) => url === `/api/lists/${list.id}`).length };
    }

    function renderList(items = [eggs, milk]) {
        render(
            <Show
                list={list}
                items={items}
                groups={[]}
                stores={[costco]}
                recipes={[]}
                storeFilter={null}
                groupFilter={null}
            />,
        );
    }

    async function becomeVisible() {
        await act(async () => document.dispatchEvent(new Event('visibilitychange')));
    }

    afterEach(() => {
        vi.unstubAllGlobals();
    });

    it('shows changes made elsewhere as soon as it appears', async () => {
        stubServer([{ ...eggs, purchased: true }, milk]);
        renderList();

        await waitFor(() => expect(screen.queryByText('Eggs')).toBeNull());
        expect(screen.getByText('Milk')).toBeTruthy();
    });

    it('refreshes at once when the page becomes visible again', async () => {
        const { server, refreshes } = stubServer([eggs, milk]);
        renderList();
        await waitFor(() => expect(refreshes()).toBe(1));

        server.items = [eggs, milk, entry(9, 'Bread', false)];
        await becomeVisible();

        expect(await screen.findByText('Bread')).toBeTruthy();
    });

    it('drops a refresh that overlaps a change of its own', async () => {
        let release = () => {};
        const { server } = stubServer([eggs, milk], entry(3, 'Crisps', false));

        server.hold = new Promise((resolve) => (release = resolve));
        renderList();

        await userEvent.type(screen.getByRole('combobox', { name: 'Item name' }), 'Crisps{Enter}');
        expect(await screen.findByText('Crisps')).toBeTruthy();

        // The refresh sent on appearing answers only now, without the item just added...
        await act(async () => release());

        expect(screen.getByText('Crisps')).toBeTruthy();
    });

    it('keeps a tick through a refresh that lands during its countdown', async () => {
        vi.useFakeTimers();
        stubServer([eggs, milk]);
        renderList();
        await act(async () => {});

        act(() => {
            fireEvent.click(screen.getByRole('checkbox', { name: 'Mark Eggs as bought' }));
        });
        await becomeVisible();

        expect(screen.getByRole('checkbox', { name: 'Mark Eggs as not bought' })).toBeTruthy();

        // Let the countdown finish here, so the tick isn't saved as the page is torn down...
        await act(async () => vi.advanceTimersByTime(BOUGHT_DELAY_MS));
        vi.useRealTimers();
    });

    it('keeps a tick that saved while an older refresh was out', async () => {
        vi.useFakeTimers();
        let release = () => {};
        const { server } = stubServer([eggs, milk]);

        server.hold = new Promise((resolve) => (release = resolve));
        renderList();

        act(() => {
            fireEvent.click(screen.getByRole('checkbox', { name: 'Mark Eggs as bought' }));
        });
        await act(async () => vi.advanceTimersByTime(BOUGHT_DELAY_MS));
        expect(screen.queryByText('Eggs')).toBeNull();

        // The refresh sent on appearing answers only now, with Eggs still to buy...
        await act(async () => release());

        expect(screen.queryByText('Eggs')).toBeNull();
        vi.useRealTimers();
    });

    it('drops a refresh that was already out when the bulk sheet opened', async () => {
        let release = () => {};
        const { server } = stubServer([milk]);

        server.hold = new Promise((resolve) => (release = resolve));
        renderList();

        await userEvent.click(screen.getByRole('button', { name: 'Bulk edit' }));
        await userEvent.click(screen.getByText('Eggs'));
        await userEvent.click(screen.getByRole('button', { name: 'Edit 1 item' }));

        // The refresh sent on appearing answers now, with Eggs gone elsewhere...
        await act(async () => release());

        expect(screen.getByRole('heading', { name: 'Edit 1 item' })).toBeTruthy();
    });

    it('tells the open item sheet when someone else changed its item, keeping the draft', async () => {
        const { server, refreshes } = stubServer([eggs, milk]);
        renderList();
        await waitFor(() => expect(refreshes()).toBe(1));

        await userEvent.click(screen.getByRole('button', { name: 'Edit Eggs' }));
        await userEvent.type(screen.getByRole('textbox', { name: 'Name' }), ' large');

        server.items = [{ ...eggs, name: 'Free-range eggs' }, milk];
        await becomeVisible();

        expect((await screen.findByRole('status')).textContent).toBe(
            'Someone else changed this item while you were editing. Saving replaces their changes.',
        );
        expect((screen.getByRole('textbox', { name: 'Name' }) as HTMLInputElement).value).toBe('Eggs large');
    });

    it('says when the list is no longer available, and stops refreshing', async () => {
        const { server, refreshes } = stubServer([eggs, milk]);

        server.status = 404;
        renderList();

        expect(await screen.findByText('This list is no longer available.')).toBeTruthy();

        await becomeVisible();
        expect(refreshes()).toBe(1);
    });

    it('holds refreshes while the bulk sheet is open, and refreshes when it closes', async () => {
        const { refreshes } = stubServer([eggs, milk]);
        renderList();
        await waitFor(() => expect(refreshes()).toBe(1));

        await userEvent.click(screen.getByRole('button', { name: 'Bulk edit' }));
        await userEvent.click(screen.getByText('Eggs'));
        await userEvent.click(screen.getByRole('button', { name: 'Edit 1 item' }));
        await becomeVisible();
        expect(refreshes()).toBe(1);

        await userEvent.keyboard('{Escape}');
        await waitFor(() => expect(refreshes()).toBe(2));
    });
});

describe('List page panels', () => {
    const costco = { id: 1, name: 'Costco' };
    const eggs = entry(7, 'Eggs', false);
    const milk = entry(8, 'Milk', false);

    function renderList() {
        vi.stubGlobal(
            'fetch',
            vi.fn(() => Promise.resolve(new Response('[]'))),
        );
        render(
            <Show
                list={list}
                items={[eggs, milk]}
                groups={[]}
                stores={[costco]}
                recipes={[]}
                storeFilter={null}
                groupFilter={null}
            />,
        );
    }

    afterEach(() => {
        vi.unstubAllGlobals();
    });

    it("closes the item sheet from the open item's own edit button, and switches from another's", async () => {
        renderList();

        await userEvent.click(screen.getByRole('button', { name: 'Edit Eggs' }));
        await userEvent.click(screen.getByRole('button', { name: 'Edit Milk' }));
        expect((screen.getByRole('textbox', { name: 'Name' }) as HTMLInputElement).value).toBe('Milk');

        await userEvent.click(screen.getByRole('button', { name: 'Edit Milk' }));
        expect(screen.queryByRole('textbox', { name: 'Name' })).toBeNull();
    });

    it('closes the item sheet when entering select mode', async () => {
        renderList();

        await userEvent.click(screen.getByRole('button', { name: 'Edit Eggs' }));
        await userEvent.click(screen.getByRole('button', { name: 'Bulk edit' }));

        expect(screen.queryByRole('textbox', { name: 'Name' })).toBeNull();
    });

    it('closes the bulk sheet when Cancel leaves select mode', async () => {
        renderList();

        await userEvent.click(screen.getByRole('button', { name: 'Bulk edit' }));
        await userEvent.click(screen.getByText('Eggs'));
        await userEvent.click(screen.getByRole('button', { name: 'Edit 1 item' }));
        await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));

        expect(screen.queryByRole('heading', { name: /^Edit \d/ })).toBeNull();
    });
});
