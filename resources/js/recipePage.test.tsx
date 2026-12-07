import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vite-plus/test';

import Home from './pages/Home';
import Edit from './pages/Recipes/Edit';

const { visit } = vi.hoisted(() => ({ visit: vi.fn() }));

vi.mock('@inertiajs/react', () => ({
    Link: ({ href, children, ...rest }: { href: string; children: React.ReactNode }) => (
        <a href={href} {...rest}>
            {children}
        </a>
    ),
    router: { visit },
}));

const lists = [
    { id: 1, name: 'Weekly' },
    { id: 2, name: 'Costco' },
];

function item(id: number, name: string) {
    return { id, name, groups: [], stores: [] };
}

const pancakes = {
    id: 7,
    name: 'Pancakes',
    description: null,
    source_url: null,
    list: lists[0],
    items: [item(10, 'Eggs'), item(11, 'Flour')],
};

/** Search suggests `matches`; other requests answer with `answer`. */
function stubApi(matches: { id: number; name: string }[], answer: { status: number; body: unknown }) {
    const fetch = vi.fn((url: string, _init?: RequestInit) =>
        Promise.resolve(
            url.startsWith('/api/items?')
                ? new Response(JSON.stringify(matches))
                : new Response(answer.status === 204 ? null : JSON.stringify(answer.body), { status: answer.status }),
        ),
    );

    vi.stubGlobal('fetch', fetch);

    return fetch;
}

function sent(fetch: ReturnType<typeof stubApi>) {
    return fetch.mock.calls
        .filter(([url]) => !url.startsWith('/api/items?'))
        .map(([url, init]) => [url, init?.method, init?.body && JSON.parse(init.body as string)]);
}

function shownItems() {
    return within(screen.getByRole('list', { name: 'Recipe items' }))
        .getAllByRole('listitem')
        .map((row) => row.textContent);
}

afterEach(() => {
    vi.unstubAllGlobals();
    vi.clearAllMocks();
});

describe('the new recipe page', () => {
    it('builds a draft and saves it all at once', async () => {
        const fetch = stubApi([{ id: 11, name: 'Flour' }], { status: 201, body: { ...pancakes, id: 9 } });
        const user = userEvent.setup();
        render(<Edit recipe={null} lists={lists} />);

        await user.type(screen.getByLabelText('Name'), 'Pancakes');
        await user.type(screen.getByLabelText('Description'), 'Sunday mornings');
        await user.type(screen.getByLabelText('Source URL'), 'https://example.com/pancakes');
        await user.selectOptions(screen.getByLabelText('List'), 'Weekly');

        const add = screen.getByRole('combobox', { name: 'Item name' });
        await user.type(add, 'Fl');
        await user.click(await screen.findByRole('option', { name: 'Flour' }));
        await user.type(add, 'Eggs{Enter}');
        await user.type(add, 'Syrup{Enter}');

        expect((add as HTMLInputElement).value).toBe('');
        expect(shownItems()).toEqual(['EggsNew', 'Flour', 'SyrupNew']);

        await user.click(screen.getByRole('button', { name: 'Remove Syrup' }));
        expect(sent(fetch)).toEqual([]);
        expect(screen.queryByRole('button', { name: 'Add to list' })).toBeNull();
        expect(screen.queryByRole('button', { name: 'Delete recipe' })).toBeNull();

        await user.click(screen.getByRole('button', { name: 'Save' }));

        expect(sent(fetch)).toEqual([
            [
                '/api/recipes',
                'POST',
                {
                    name: 'Pancakes',
                    description: 'Sunday mornings',
                    source_url: 'https://example.com/pancakes',
                    list: 1,
                    items: ['Eggs', 'Flour'],
                },
            ],
        ]);
        expect(visit).toHaveBeenCalledWith('/recipes/9');
    });

    it('marks suggestions already in the recipe and adds nothing for them', async () => {
        stubApi([{ id: 10, name: 'Eggs' }], { status: 200, body: {} });
        const user = userEvent.setup();
        render(<Edit recipe={pancakes} lists={lists} />);

        const add = screen.getByRole('combobox', { name: 'Item name' });
        await user.type(add, 'Eg');
        const eggs = await screen.findByRole('option', { name: /Eggs/ });
        expect(eggs.textContent).toBe('EggsAlready in the recipe');

        await user.click(eggs);
        await user.type(add, 'flour{Enter}');

        expect(shownItems()).toEqual(['Eggs', 'Flour']);
        expect((screen.getByRole('button', { name: 'Add to list' }) as HTMLButtonElement).disabled).toBe(false);
    });

    it('keeps the draft and shows the error when saving fails', async () => {
        stubApi([], { status: 422, body: { errors: { name: ['Another recipe already has this name.'] } } });
        const user = userEvent.setup();
        render(<Edit recipe={null} lists={lists} />);

        await user.type(screen.getByLabelText('Name'), 'Pancakes');
        await user.selectOptions(screen.getByLabelText('List'), 'Weekly');
        await user.click(screen.getByRole('button', { name: 'Save' }));

        await screen.findByText('Another recipe already has this name.');
        expect((screen.getByLabelText('Name') as HTMLInputElement).value).toBe('Pancakes');
        expect(visit).not.toHaveBeenCalled();
    });
});

describe('an existing recipe', () => {
    it('links to its source URL beside the field, only for web links', async () => {
        const user = userEvent.setup();
        render(<Edit recipe={{ ...pancakes, source_url: 'https://example.com/pancakes' }} lists={lists} />);

        const link = screen.getByRole('link', { name: 'Open source URL' });
        expect(link.getAttribute('href')).toBe('https://example.com/pancakes');
        expect(link.getAttribute('target')).toBe('_blank');

        const field = screen.getByLabelText('Source URL');
        await user.clear(field);
        await user.type(field, 'javascript:alert(1)');
        expect(screen.queryByRole('link', { name: 'Open source URL' })).toBeNull();

        await user.clear(field);
        expect(screen.queryByRole('link', { name: 'Open source URL' })).toBeNull();
    });

    it('only acts on its list once the draft is saved', async () => {
        const fetch = stubApi([], { status: 200, body: { ...pancakes, items: [item(10, 'Eggs')] } });
        const user = userEvent.setup();
        render(<Edit recipe={pancakes} lists={lists} />);

        await user.click(screen.getByRole('button', { name: 'Remove Flour' }));
        expect((screen.getByRole('button', { name: 'Add to list' }) as HTMLButtonElement).disabled).toBe(true);
        expect((screen.getByRole('button', { name: 'Remove from list' }) as HTMLButtonElement).disabled).toBe(true);

        await user.click(screen.getByRole('button', { name: 'Save' }));
        expect(((await screen.findByRole('button', { name: 'Add to list' })) as HTMLButtonElement).disabled).toBe(
            false,
        );
        expect(visit).not.toHaveBeenCalled();

        await user.click(screen.getByRole('button', { name: 'Add to list' }));
        expect((await screen.findByRole('status')).textContent).toBe('Added 1 item to Weekly');

        await user.click(screen.getByRole('button', { name: 'Remove from list' }));
        await screen.findByText('Marked 1 item bought on Weekly');

        expect(sent(fetch)).toEqual([
            [
                '/api/recipes/7',
                'PUT',
                { name: 'Pancakes', description: null, source_url: null, list: 1, items: ['Eggs'] },
            ],
            ['/api/recipes/7/to-buy', 'POST', {}],
            ['/api/recipes/7/to-buy', 'DELETE', {}],
        ]);
    });

    it('cannot act on a list once its list is gone', () => {
        render(<Edit recipe={{ ...pancakes, list: null }} lists={lists} />);

        expect((screen.getByLabelText('List') as HTMLSelectElement).value).toBe('');
        expect((screen.getByRole('button', { name: 'Add to list' }) as HTMLButtonElement).disabled).toBe(true);
        expect((screen.getByRole('button', { name: 'Remove from list' }) as HTMLButtonElement).disabled).toBe(true);
    });

    it('is deleted after confirming', async () => {
        const fetch = stubApi([], { status: 204, body: null });
        const confirm = vi.fn(() => true);
        vi.stubGlobal('confirm', confirm);
        const user = userEvent.setup();
        render(<Edit recipe={pancakes} lists={lists} />);

        await user.click(screen.getByRole('button', { name: 'Delete recipe' }));

        expect(confirm).toHaveBeenCalled();
        expect(sent(fetch)).toEqual([['/api/recipes/7', 'DELETE', {}]]);
        expect(visit).toHaveBeenCalledWith('/');
    });
});

describe('home', () => {
    it('lists recipes below the lists, with New recipe after them', () => {
        render(
            <Home
                name="Groceries"
                lists={[{ id: 1, name: 'Weekly', shared: true, items_count: 3 }]}
                recipes={[
                    { id: 7, name: 'Pancakes', list: lists[0], items_count: 2 },
                    { id: 8, name: 'Soup', list: null, items_count: 1 },
                ]}
            />,
        );

        const links = screen.getAllByRole('link').map((link) => [link.textContent, link.getAttribute('href')]);

        expect(links.slice(1, -1)).toEqual([
            ['Weekly3 items›', '/lists/1'],
            ['New list', '/lists/new'],
            ['PancakesWeekly · 2 items›', '/recipes/7'],
            ['SoupNo list · 1 item›', '/recipes/8'],
            ['New recipe', '/recipes/new'],
        ]);
        screen.getByRole('heading', { name: 'Recipes' });
    });
});
