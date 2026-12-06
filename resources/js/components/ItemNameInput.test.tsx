import { useState } from 'react';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import ItemNameInput, { type Match } from './ItemNameInput';

/** An item on the current list that's still to buy. */
const TO_BUY_HERE = 5;

function match(id: number, name: string): Match {
    return { id, name };
}

/** A fake `/api/items` whose responses the test releases one at a time. */
function stubSearch() {
    const requests: { query: string; respond: (matches: Match[]) => void }[] = [];

    const fetch = vi.fn((url: string, init: RequestInit) => {
        return new Promise<Response>((resolve, reject) => {
            init.signal?.addEventListener('abort', () => reject(new DOMException('Aborted', 'AbortError')));
            const params = new URL(url, 'http://localhost').searchParams;

            requests.push({
                query: params.get('q') ?? '',
                respond: (matches) => resolve(new Response(JSON.stringify(matches), { status: 200 })),
            });
        });
    });

    vi.stubGlobal('fetch', fetch);

    return { fetch, requests };
}

function renderInput() {
    const onPick = vi.fn();
    const onSubmit = vi.fn();

    function Harness() {
        const [value, setValue] = useState('');

        return (
            <form
                onSubmit={(event) => {
                    event.preventDefault();
                    onSubmit(value);
                }}
            >
                <ItemNameInput already={[TO_BUY_HERE]} value={value} onChange={setValue} onPick={onPick} />
            </form>
        );
    }

    render(<Harness />);

    return { input: screen.getByRole('combobox', { name: 'Item name' }), onPick, onSubmit };
}

async function typeAndRespond(
    input: HTMLElement,
    text: string,
    search: ReturnType<typeof stubSearch>,
    matches: Match[],
) {
    await userEvent.type(input, text);
    await waitFor(() => expect(search.requests.at(-1)?.query).toBe(text.trim()));
    search.requests.at(-1)!.respond(matches);
    await screen.findByRole('listbox');
}

describe('ItemNameInput', () => {
    let search: ReturnType<typeof stubSearch>;

    beforeEach(() => {
        search = stubSearch();
    });

    afterEach(() => {
        vi.unstubAllGlobals();
    });

    it('does not search until a non-blank character is typed', async () => {
        const { input } = renderInput();

        await userEvent.type(input, '   ');
        await new Promise((resolve) => setTimeout(resolve, 300));

        expect(search.fetch).not.toHaveBeenCalled();
        expect(screen.queryByRole('listbox')).toBeNull();
    });

    it('shows up to 8 names', async () => {
        const { input } = renderInput();
        const many = Array.from({ length: 10 }, (_, index) => match(index + 10, `Milk ${index}`));

        await typeAndRespond(input, 'milk', search, [match(1, 'Oat milk'), ...many]);

        const options = screen.getAllByRole('option');
        expect(options).toHaveLength(8);
        expect(options[0].textContent).toBe('Oat milk');
        expect(input.getAttribute('aria-expanded')).toBe('true');
    });

    it('picking a match hands it over instead of adding a new item', async () => {
        const { input, onPick, onSubmit } = renderInput();
        const oatMilk = match(1, 'Oat milk');

        await typeAndRespond(input, 'milk', search, [oatMilk]);
        await userEvent.click(screen.getByRole('option', { name: /Oat milk/ }));

        expect(onPick).toHaveBeenCalledWith(oatMilk);
        expect(onSubmit).not.toHaveBeenCalled();
        expect(screen.queryByRole('listbox')).toBeNull();
    });

    it('marks an item already to buy on this list, and picking it only closes the suggestions and clears the input', async () => {
        const { input, onPick, onSubmit } = renderInput();

        await typeAndRespond(input, 'milk', search, [match(1, 'Oat milk'), match(TO_BUY_HERE, 'Milk')]);

        expect(screen.getAllByRole('option').map((option) => option.textContent)).toEqual([
            'Oat milk',
            'MilkAlready on the list',
        ]);

        await userEvent.click(screen.getByRole('option', { name: /Already on the list/ }));
        expect(screen.queryByRole('listbox')).toBeNull();
        expect((input as HTMLInputElement).value).toBe('');

        await typeAndRespond(input, 'milk', search, [match(1, 'Oat milk'), match(TO_BUY_HERE, 'Milk')]);
        await userEvent.keyboard('{ArrowDown}{ArrowDown}{Enter}');
        expect(screen.queryByRole('listbox')).toBeNull();
        expect((input as HTMLInputElement).value).toBe('');

        expect(onPick).not.toHaveBeenCalled();
        expect(onSubmit).not.toHaveBeenCalled();
    });

    it('arrow keys highlight matches and Enter picks the highlighted one', async () => {
        const { input, onPick, onSubmit } = renderInput();
        const [oatMilk, soyMilk] = [match(1, 'Oat milk'), match(2, 'Soy milk')];

        await typeAndRespond(input, 'milk', search, [oatMilk, soyMilk]);

        await userEvent.keyboard('{ArrowDown}{ArrowDown}');
        const highlighted = screen.getByRole('option', { selected: true });
        expect(highlighted.textContent).toContain('Soy milk');
        expect(input.getAttribute('aria-activedescendant')).toBe(highlighted.id);

        await userEvent.keyboard('{ArrowUp}{Enter}');

        expect(onPick).toHaveBeenCalledWith(oatMilk);
        expect(onSubmit).not.toHaveBeenCalled();
    });

    it('Enter without a highlighted match still adds the typed item', async () => {
        const { input, onPick, onSubmit } = renderInput();

        await typeAndRespond(input, 'milk', search, [match(1, 'Oat milk')]);
        await userEvent.keyboard('{Enter}');

        expect(onSubmit).toHaveBeenCalledWith('milk');
        expect(onPick).not.toHaveBeenCalled();
    });

    it('Escape and leaving the input close the suggestions', async () => {
        const { input } = renderInput();

        await typeAndRespond(input, 'milk', search, [match(1, 'Oat milk')]);
        await userEvent.keyboard('{Escape}');
        expect(screen.queryByRole('listbox')).toBeNull();

        await userEvent.keyboard('{ArrowDown}');
        expect(screen.getByRole('listbox')).toBeTruthy();

        await userEvent.tab();
        expect(screen.queryByRole('listbox')).toBeNull();
    });

    it('discards results for an outdated query', async () => {
        const { input } = renderInput();

        await userEvent.type(input, 'mi');
        await waitFor(() => expect(search.requests).toHaveLength(1));
        await userEvent.type(input, 'lk');
        await waitFor(() => expect(search.requests.at(-1)?.query).toBe('milk'));

        // The newer answer arrives first; the slow, outdated one must not overwrite it.
        search.requests.at(-1)!.respond([match(2, 'Oat milk')]);
        expect((await screen.findByRole('option')).textContent).toContain('Oat milk');

        search.requests[0].respond([match(1, 'Mint')]);
        await new Promise((resolve) => setTimeout(resolve, 50));

        expect(screen.getByRole('option').textContent).toContain('Oat milk');
        expect(screen.queryByRole('option', { name: /Mint/ })).toBeNull();
    });
});
