import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vite-plus/test';

import TagChoices from './TagChoices';

vi.mock('@inertiajs/react', () => ({
    Link: ({ href, children, ...rest }: { href: string; children: React.ReactNode }) => (
        <a href={href} {...rest}>
            {children}
        </a>
    ),
}));

const options = [
    { id: 1, name: 'Costco' },
    { id: 2, name: 'Walmart' },
];

describe('TagChoices', () => {
    it('ticks the chosen options and reports the new choice when one changes', async () => {
        const onChange = vi.fn();
        render(<TagChoices legend="Stores" options={options} chosen={[2]} onChange={onChange} />);

        expect((screen.getByRole('checkbox', { name: 'Walmart' }) as HTMLInputElement).checked).toBe(true);

        await userEvent.click(screen.getByRole('checkbox', { name: 'Costco' }));
        expect(onChange).toHaveBeenLastCalledWith([2, 1]);

        await userEvent.click(screen.getByRole('checkbox', { name: 'Walmart' }));
        expect(onChange).toHaveBeenLastCalledWith([]);
    });

    it('points to Settings when there is nothing to choose from', () => {
        render(<TagChoices legend="Groups" options={[]} chosen={[]} onChange={() => {}} />);

        expect(screen.getByText(/No groups yet/)).toBeTruthy();
        expect(screen.getByRole('link', { name: 'Add some in Settings' }).getAttribute('href')).toBe('/settings');
    });
});
