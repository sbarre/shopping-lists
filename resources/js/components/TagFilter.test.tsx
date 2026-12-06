import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vite-plus/test';

import TagFilter from './TagFilter';

const stores = [
    { id: 7, name: 'Costco' },
    { id: 9, name: 'Co-op' },
];

function renderFilter(chosenId: number | null, options = stores, noun: 'store' | 'group' = 'store') {
    const onSelect = vi.fn();
    const onClear = vi.fn();

    render(<TagFilter noun={noun} options={options} chosenId={chosenId} onSelect={onSelect} onClear={onClear} />);

    return { onSelect, onClear };
}

describe('TagFilter', () => {
    it('offers an "Any store" dropdown while no store is chosen', async () => {
        const { onSelect } = renderFilter(null);
        const select = screen.getByRole('combobox', { name: 'Filter by store' }) as HTMLSelectElement;

        expect(select.selectedOptions[0].textContent).toBe('Any store');

        await userEvent.selectOptions(select, 'Co-op');
        expect(onSelect).toHaveBeenCalledWith(9);
    });

    it('turns into a button with the store name that clears the filter', async () => {
        const { onClear } = renderFilter(7);

        expect(screen.queryByRole('combobox')).toBeNull();
        const button = screen.getByRole('button', { name: /Clear store filter/ });
        expect(button.textContent).toContain('Costco');

        await userEvent.click(button);
        expect(onClear).toHaveBeenCalledOnce();
    });

    it('speaks of groups when filtering by group', async () => {
        const dairy = { id: 3, name: 'Dairy' };
        const { onSelect } = renderFilter(null, [dairy], 'group');
        const select = screen.getByRole('combobox', { name: 'Filter by group' }) as HTMLSelectElement;

        expect(select.selectedOptions[0].textContent).toBe('Any group');

        await userEvent.selectOptions(select, 'Dairy');
        expect(onSelect).toHaveBeenCalledWith(3);
    });

    it('falls back to the dropdown when the remembered choice is unknown', () => {
        renderFilter(42);

        expect(screen.getByRole('combobox', { name: 'Filter by store' })).toBeTruthy();
    });

    it('renders nothing when there is nothing to choose', () => {
        const { container } = render(
            <TagFilter noun="store" options={[]} chosenId={null} onSelect={() => {}} onClear={() => {}} />,
        );

        expect(container.childElementCount).toBe(0);
    });
});
