import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import AddItemForm from './AddItemForm';

function renderForm(succeeds = true) {
    const onAdd = vi.fn(() => Promise.resolve(succeeds));

    render(<AddItemForm toBuyHere={[]} onAdd={onAdd} />);

    return {
        onAdd,
        name: screen.getByRole('combobox', { name: 'Item name' }) as HTMLInputElement,
        quantity: screen.getByRole('textbox', { name: 'Quantity' }) as HTMLInputElement,
    };
}

describe('AddItemForm', () => {
    beforeEach(() => {
        // The typeahead searches as you type; no suggestions are needed here.
        vi.stubGlobal(
            'fetch',
            vi.fn(() => Promise.resolve(new Response('[]'))),
        );
    });

    afterEach(() => {
        vi.unstubAllGlobals();
    });

    it('adds on Enter, then clears and keeps focus in the name field for the next item', async () => {
        const { onAdd, name } = renderForm();

        await userEvent.type(name, 'Milk{Enter}');

        expect(onAdd).toHaveBeenCalledWith({ name: 'Milk' });
        await waitFor(() => expect(name.value).toBe(''));
        expect(document.activeElement).toBe(name);

        await userEvent.keyboard('Eggs{Enter}');
        expect(onAdd).toHaveBeenLastCalledWith({ name: 'Eggs' });
    });

    it('returns focus to the name field after adding with the button', async () => {
        const { onAdd, name, quantity } = renderForm();

        await userEvent.type(name, 'Flour');
        await userEvent.type(quantity, ' 2 ');
        await userEvent.click(screen.getByRole('button', { name: 'Add' }));

        expect(onAdd).toHaveBeenCalledWith({ name: 'Flour', quantity: '2' });
        await waitFor(() => expect(document.activeElement).toBe(name));
        expect(quantity.value).toBe('');
    });

    it('keeps the typed text and the focus when adding fails', async () => {
        const { name } = renderForm(false);

        await userEvent.type(name, 'Milk{Enter}');

        await waitFor(() => expect(document.activeElement).toBe(name));
        expect(name.value).toBe('Milk');
    });

    it('adds a picked suggestion the same way, with any quantity typed', async () => {
        vi.stubGlobal(
            'fetch',
            vi.fn(() => Promise.resolve(new Response(JSON.stringify([{ id: 3, name: 'Crisps' }])))),
        );
        const { onAdd, name, quantity } = renderForm();

        await userEvent.type(quantity, '2');
        await userEvent.type(name, 'cri');
        await userEvent.click(await screen.findByRole('option', { name: 'Crisps' }));

        expect(onAdd).toHaveBeenCalledWith({ name: 'Crisps', quantity: '2' });
        await waitFor(() => expect(name.value).toBe(''));
        expect(document.activeElement).toBe(name);
    });
});
