import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vite-plus/test';

import StoreFilter from './StoreFilter';

const stores = [
    { id: 7, name: 'Costco' },
    { id: 9, name: 'Co-op' },
];

function renderFilter(storeId: number | null, storeOptions = stores) {
    const onSelect = vi.fn();
    const onClear = vi.fn();

    render(<StoreFilter stores={storeOptions} storeId={storeId} onSelect={onSelect} onClear={onClear} />);

    return { onSelect, onClear };
}

describe('StoreFilter', () => {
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

    it('falls back to the dropdown when the remembered store is unknown', () => {
        renderFilter(42);

        expect(screen.getByRole('combobox', { name: 'Filter by store' })).toBeTruthy();
    });

    it('renders nothing when there are no stores', () => {
        const { container } = render(<StoreFilter stores={[]} storeId={null} onSelect={() => {}} onClear={() => {}} />);

        expect(container.childElementCount).toBe(0);
    });
});
