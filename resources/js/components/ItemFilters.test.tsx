import { useState } from 'react';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vite-plus/test';

import { NO_FILTER, type ItemFilter } from '../itemFilters';
import ItemFilters from './ItemFilters';

function renderFilters() {
    const changes = vi.fn<(filter: ItemFilter) => void>();

    function Harness() {
        const [filter, setFilter] = useState(NO_FILTER);

        return (
            <ItemFilters
                filter={filter}
                onChange={(next) => {
                    changes(next);
                    setFilter(next);
                }}
            />
        );
    }

    render(<Harness />);

    return { latest: () => changes.mock.lastCall?.[0] };
}

describe('ItemFilters', () => {
    it('picks a status from the segmented control', async () => {
        const { latest } = renderFilters();

        expect((screen.getByRole('radio', { name: 'All' }) as HTMLInputElement).checked).toBe(true);

        await userEvent.click(screen.getByRole('radio', { name: 'To buy' }));
        expect(latest()).toEqual({ ...NO_FILTER, status: 'to-buy' });

        await userEvent.click(screen.getByRole('radio', { name: 'Bought' }));
        expect(latest()?.status).toBe('bought');
    });

    it('passes the typed name filter through', async () => {
        const { latest } = renderFilters();

        await userEvent.type(screen.getByRole('searchbox', { name: 'Filter items by name' }), 'milk');
        expect(latest()?.text).toBe('milk');
    });
});
