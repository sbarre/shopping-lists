import { act, fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vite-plus/test';

import ItemRow, { BOUGHT_DELAY_MS, type Item, type Tag } from './ItemRow';

const milk: Item = {
    id: 1,
    name: 'Milk',
    quantity: '2',
    purchased: false,
    groups: [{ id: 1, name: 'Dairy' }],
    stores: [],
};

function renderRow(
    item = milk,
    offered: { groups: Tag[]; stores: Tag[] } = { groups: milk.groups, stores: [] },
    editing = false,
) {
    const onToggle = vi.fn();
    const onEdit = vi.fn();

    const { unmount } = render(
        <ul>
            <ItemRow item={item} offered={offered} onToggle={onToggle} onEdit={onEdit} editing={editing} />
        </ul>,
    );

    return { onToggle, onEdit, unmount };
}

describe('ItemRow', () => {
    it('marks the row being edited', () => {
        renderRow(milk, undefined, true);

        expect(screen.getByRole('listitem').getAttribute('aria-current')).toBe('true');
    });

    it('marks no row while none is being edited', () => {
        renderRow();

        expect(screen.getByRole('listitem').getAttribute('aria-current')).toBeNull();
    });

    it('toggles only from the checkbox and its padded, row-high tap area', async () => {
        const bought = { ...milk, purchased: true };
        const { onToggle, onEdit } = renderRow(bought);
        const checkbox = screen.getByRole('checkbox', { name: 'Mark Milk as not bought' });

        await userEvent.click(screen.getByText('Milk'));
        await userEvent.click(screen.getByText('Dairy'));
        expect(onToggle).not.toHaveBeenCalled();

        await userEvent.click(checkbox);
        expect(onToggle).toHaveBeenLastCalledWith(bought, false);

        // The padding around the checkbox belongs to its label...
        await userEvent.click(checkbox.closest('label')!);
        expect(onToggle).toHaveBeenCalledTimes(2);
        expect(onEdit).not.toHaveBeenCalled();
    });

    it('shows only the groups and stores this list offers', () => {
        const costco = { id: 1, name: 'Costco' };
        const walmart = { id: 2, name: 'Walmart' };

        renderRow({ ...milk, stores: [costco, walmart] }, { groups: [], stores: [costco] });

        expect(screen.getByText('Costco')).toBeTruthy();
        expect(screen.queryByText(/Walmart/)).toBeNull();
        expect(screen.queryByText(/Dairy/)).toBeNull();
    });

    it('marks a bought item not bought', async () => {
        const { onToggle } = renderRow({ ...milk, purchased: true });

        await userEvent.click(screen.getByRole('checkbox', { name: 'Mark Milk as not bought' }));

        expect(onToggle).toHaveBeenCalledWith(expect.objectContaining({ id: 1 }), false);
    });

    it('opens the editor from the edit button without toggling', async () => {
        const { onToggle, onEdit } = renderRow();

        await userEvent.click(screen.getByRole('button', { name: 'Edit Milk' }));

        expect(onEdit).toHaveBeenCalledWith(milk);
        expect(onToggle).not.toHaveBeenCalled();
    });

    it('marks an item with notes and opens and closes them in a drawer below the row', async () => {
        const { onToggle } = renderRow({ ...milk, notes: 'The blue one\nNot the red' });
        const opener = screen.getByRole('button', { name: /Milk/, expanded: false });
        const drawer = document.getElementById(opener.getAttribute('aria-controls')!)!;

        expect(opener.querySelector('svg')).toBeTruthy();
        expect(drawer.textContent).toBe('The blue one\nNot the red');
        // Closed, it stays in the page to slide, but out of reach...
        expect(drawer.hasAttribute('inert')).toBe(true);

        await userEvent.click(screen.getByText('Milk'));
        expect(opener.getAttribute('aria-expanded')).toBe('true');
        expect(drawer.hasAttribute('inert')).toBe(false);

        await userEvent.click(opener);
        expect(drawer.hasAttribute('inert')).toBe(true);
        expect(onToggle).not.toHaveBeenCalled();
    });

    it('has nothing to open for an item without notes', () => {
        renderRow();

        expect(screen.queryByRole('button', { name: /Milk/, expanded: false })).toBeNull();
        expect(screen.getAllByRole('button')).toHaveLength(1);
    });

    it('in select mode, selects from anywhere on the row and offers nothing else', async () => {
        const onToggle = vi.fn();
        const onEdit = vi.fn();
        const onSelect = vi.fn();

        render(
            <ul>
                <ItemRow
                    item={{ ...milk, notes: 'The blue one' }}
                    offered={{ groups: milk.groups, stores: [] }}
                    onToggle={onToggle}
                    onEdit={onEdit}
                    selection={{ selected: false, onSelect }}
                />
            </ul>,
        );

        expect(screen.queryByRole('checkbox', { name: /Mark Milk/ })).toBeNull();
        expect(screen.queryByRole('button')).toBeNull();

        await userEvent.click(screen.getByText('Dairy'));
        expect(onSelect).toHaveBeenLastCalledWith(true);

        await userEvent.click(screen.getByRole('checkbox', { name: 'Select Milk' }));
        expect(onSelect).toHaveBeenCalledTimes(2);
        expect(onToggle).not.toHaveBeenCalled();
    });
});

describe('ItemRow marking bought', () => {
    afterEach(() => {
        vi.useRealTimers();
    });

    function setUp() {
        vi.useFakeTimers();
        const { onToggle, unmount } = renderRow();

        return {
            onToggle,
            unmount,
            checkbox: () => screen.getByRole('checkbox', { name: /Mark Milk/ }) as HTMLInputElement,
        };
    }

    it('ticks at once but only marks the item bought when the undo time is up', async () => {
        const { onToggle, checkbox } = setUp();

        act(() => {
            fireEvent.click(checkbox());
        });
        expect(checkbox().checked).toBe(true);
        expect(screen.getByText('Milk').className).toContain('line-through');

        act(() => {
            vi.advanceTimersByTime(BOUGHT_DELAY_MS - 100);
        });
        expect(onToggle).not.toHaveBeenCalled();

        act(() => {
            vi.advanceTimersByTime(100);
        });
        expect(onToggle).toHaveBeenCalledExactlyOnceWith(milk, true);
    });

    it('cancels when the checkbox is tapped again before the time is up', async () => {
        const { onToggle, checkbox } = setUp();

        act(() => {
            fireEvent.click(checkbox());
        });
        act(() => {
            fireEvent.click(checkbox());
        });
        expect(checkbox().checked).toBe(false);

        act(() => {
            vi.advanceTimersByTime(BOUGHT_DELAY_MS * 2);
        });
        expect(onToggle).not.toHaveBeenCalled();
    });

    it('saves the tick straight away if the row goes away first', async () => {
        const { onToggle, unmount, checkbox } = setUp();

        act(() => {
            fireEvent.click(checkbox());
        });
        unmount();

        expect(onToggle).toHaveBeenCalledExactlyOnceWith(milk, true);
    });
});
