import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import ItemSheet from './ItemSheet';

vi.mock('@inertiajs/react', () => ({
    Link: ({ href, children, ...rest }: { href: string; children: React.ReactNode }) => (
        <a href={href} {...rest}>
            {children}
        </a>
    ),
}));

const dairy = { id: 1, name: 'Dairy' };
const costco = { id: 1, name: 'Costco' };
const walmart = { id: 2, name: 'Walmart' };

const milk = {
    id: 7,
    list_id: 3,
    name: 'Milk',
    quantity: '1',
    purchased: false,
    notes: null,
    groups: [],
    stores: [costco, walmart],
};

function renderSheet(offered = { groups: [dairy], stores: [costco] }) {
    const onDeleted = vi.fn();
    const onSaved = vi.fn();
    const onClose = vi.fn();
    const sheet = (changedElsewhere: 'changed' | 'removed' | null = null) => (
        <ItemSheet
            item={milk}
            listId={3}
            groups={offered.groups}
            stores={offered.stores}
            onClose={onClose}
            onSaved={onSaved}
            onDeleted={onDeleted}
            changedElsewhere={changedElsewhere}
        />
    );
    const { rerender } = render(sheet());

    return {
        onDeleted,
        onSaved,
        onClose,
        rerender: (changedElsewhere: 'changed' | 'removed' | null) => rerender(sheet(changedElsewhere)),
    };
}

describe('ItemSheet', () => {
    let fetch: ReturnType<typeof vi.fn>;

    beforeEach(() => {
        fetch = vi.fn(() => Promise.resolve(new Response(JSON.stringify(milk))));
        vi.stubGlobal('fetch', fetch);
    });

    afterEach(() => {
        vi.unstubAllGlobals();
    });

    it("offers only this list's tags, and keeps the item's others when saving", async () => {
        const { onSaved } = renderSheet();

        expect(screen.queryByRole('checkbox', { name: 'Walmart' })).toBeNull();
        expect(screen.getByText(/Changes apply on every list/)).toBeTruthy();

        await userEvent.click(screen.getByRole('checkbox', { name: 'Costco' }));
        await userEvent.click(screen.getByRole('checkbox', { name: 'Dairy' }));
        await userEvent.type(screen.getByRole('textbox', { name: 'Notes' }), 'The blue one');
        await userEvent.click(screen.getByRole('button', { name: 'Save' }));

        expect(fetch).toHaveBeenCalledWith(
            '/api/lists/3/items/7',
            expect.objectContaining({
                method: 'PATCH',
                body: JSON.stringify({
                    name: 'Milk',
                    quantity: '1',
                    notes: 'The blue one',
                    groups: [dairy.id],
                    stores: [walmart.id],
                }),
            }),
        );
        await waitFor(() => expect(onSaved).toHaveBeenCalled());
    });

    it('puts name and quantity on one line without a Name title, with two-line notes below', () => {
        renderSheet();

        const name = screen.getByRole('textbox', { name: 'Name' });
        const quantity = screen.getByRole('textbox', { name: 'Quantity' });

        expect(name.parentElement).toBe(quantity.parentElement);
        expect(quantity.getAttribute('placeholder')).toBe('Qty');
        expect(screen.queryByText('Name')).toBeNull();
        expect(screen.getByRole('textbox', { name: 'Notes' }).getAttribute('rows')).toBe('2');
    });

    it('closes without saving on Escape', async () => {
        const { onClose } = renderSheet();

        await userEvent.type(screen.getByRole('textbox', { name: 'Name' }), ' 2%');
        await userEvent.keyboard('{Escape}');

        expect(onClose).toHaveBeenCalledOnce();
        expect(fetch).not.toHaveBeenCalledWith('/api/lists/3/items/7', expect.objectContaining({ method: 'PATCH' }));
    });

    it('closes without saving from the Close button', async () => {
        const { onClose } = renderSheet();

        await userEvent.type(screen.getByRole('textbox', { name: 'Name' }), ' 2%');
        await userEvent.click(screen.getByRole('button', { name: 'Close' }));

        expect(onClose).toHaveBeenCalledOnce();
        expect(fetch).not.toHaveBeenCalledWith('/api/lists/3/items/7', expect.objectContaining({ method: 'PATCH' }));
    });

    it('offers Close in the history too', async () => {
        fetch.mockImplementation(() => Promise.resolve(new Response('[]')));
        const { onClose } = renderSheet();

        await userEvent.click(screen.getByRole('button', { name: 'History' }));
        await userEvent.click(screen.getByRole('button', { name: 'Close' }));

        expect(onClose).toHaveBeenCalledOnce();
    });

    it('says when someone else changed the item, keeping the draft', async () => {
        const { rerender } = renderSheet();

        await userEvent.type(screen.getByRole('textbox', { name: 'Name' }), ' 2%');
        rerender('changed');

        expect(screen.getByRole('status').textContent).toBe(
            'Someone else changed this item while you were editing. Saving replaces their changes.',
        );
        expect((screen.getByRole('textbox', { name: 'Name' }) as HTMLInputElement).value).toBe('Milk 2%');
    });

    it('says when the item was taken off the list', () => {
        const { rerender } = renderSheet();

        rerender('removed');

        expect(screen.getByRole('status').textContent).toBe('Someone took this item off the list.');
    });

    it('says nothing while no one else has changed the item', () => {
        renderSheet();

        expect(screen.queryByRole('status')).toBeNull();
    });

    it('takes the item off this list after confirming', async () => {
        const confirm = vi.fn(() => true);
        vi.stubGlobal('confirm', confirm);
        const { onDeleted } = renderSheet();

        await userEvent.click(screen.getByRole('button', { name: 'Remove' }));

        expect(confirm).toHaveBeenCalledWith(expect.stringContaining('off this list'));
        expect(fetch).toHaveBeenCalledWith('/api/lists/3/items/7', expect.objectContaining({ method: 'DELETE' }));
        await waitFor(() => expect(onDeleted).toHaveBeenCalledWith(7));
    });

    it('points to Edit list when this list offers no groups or stores', () => {
        renderSheet({ groups: [], stores: [] });

        expect(screen.queryByRole('group', { name: 'Groups' })).toBeNull();
        expect(screen.getByRole('link', { name: 'Edit list' }).getAttribute('href')).toBe('/lists/3/edit');
    });
});
