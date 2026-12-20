import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vite-plus/test';

import TagFilter, { ClearFilter, TagFacet } from './TagFilter';

const stores = [
    { id: 7, name: 'Costco' },
    { id: 9, name: 'Co-op' },
];

function renderFilter(chosenId: number | null, options = stores, noun: 'store' | 'group' | 'recipe' = 'store') {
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

    it('shows the chosen store, and choosing "Any store" clears it', async () => {
        const { onClear } = renderFilter(7);
        const select = screen.getByRole('combobox', { name: 'Filter by store' }) as HTMLSelectElement;

        expect(select.selectedOptions[0].textContent).toBe('Costco');

        await userEvent.selectOptions(select, 'Any store');
        expect(onClear).toHaveBeenCalledOnce();
    });

    it('speaks of recipes when filtering by recipe', async () => {
        const { onSelect } = renderFilter(null, [{ id: 3, name: 'Pancakes' }], 'recipe');
        const select = screen.getByRole('combobox', { name: 'Filter by recipe' }) as HTMLSelectElement;

        expect(select.selectedOptions[0].textContent).toBe('Any recipe');

        await userEvent.selectOptions(select, 'Pancakes');
        expect(onSelect).toHaveBeenCalledWith(3);
    });

    it('shows no choice when the remembered one is unknown', () => {
        renderFilter(42);
        const select = screen.getByRole('combobox', { name: 'Filter by store' }) as HTMLSelectElement;

        expect(select.selectedOptions[0].textContent).toBe('Any store');
    });

    it('renders nothing when there is nothing to choose', () => {
        const { container } = render(
            <TagFilter noun="store" options={[]} chosenId={null} onSelect={() => {}} onClear={() => {}} />,
        );

        expect(container.childElementCount).toBe(0);
    });
});

describe('ClearFilter', () => {
    it('names the filter, cut to 10 characters, and clears it', async () => {
        const onClear = vi.fn();

        render(<ClearFilter noun="recipe" name="Banana pancakes" onClear={onClear} />);
        const button = screen.getByRole('button', { name: 'Showing Banana pancakes. Clear recipe filter' });

        expect(button.textContent).toContain('Banana pan…');

        await userEvent.click(button);
        expect(onClear).toHaveBeenCalledOnce();
    });

    it('keeps a short name whole', () => {
        render(<ClearFilter noun="store" name="Costco" onClear={() => {}} />);

        expect(screen.getByRole('button').textContent).toContain('Costco');
        expect(screen.getByRole('button').textContent).not.toContain('…');
    });
});

function isChosen(name: string, scope: HTMLElement = document.body) {
    return (within(scope).getByRole('radio', { name }) as HTMLInputElement).checked;
}

function renderFacet(chosenId: number | null, options = stores, noun: 'store' | 'group' | 'recipe' = 'store') {
    const onSelect = vi.fn();
    const onClear = vi.fn();

    render(<TagFacet noun={noun} options={options} chosenId={chosenId} onSelect={onSelect} onClear={onClear} />);

    return { onSelect, onClear };
}

describe('TagFacet', () => {
    it('lists every store under a "Stores" heading, with "Any store" chosen to start', async () => {
        const { onSelect } = renderFacet(null);
        const facet = screen.getByRole('group', { name: 'Stores' });

        expect(
            within(facet)
                .getAllByRole('radio')
                .map((radio) => radio.closest('label')?.textContent),
        ).toEqual(['Any store', 'Costco', 'Co-op']);
        expect(isChosen('Any store')).toBe(true);

        await userEvent.click(screen.getByRole('radio', { name: 'Co-op' }));
        expect(onSelect).toHaveBeenCalledWith(9);
    });

    it('shows the chosen store, and "Any store" clears it', async () => {
        const { onClear } = renderFacet(7);

        expect(isChosen('Costco')).toBe(true);

        await userEvent.click(screen.getByRole('radio', { name: 'Any store' }));
        expect(onClear).toHaveBeenCalledOnce();
    });

    it('clears the chosen store when it is clicked again', async () => {
        const { onSelect, onClear } = renderFacet(7);

        await userEvent.click(screen.getByRole('radio', { name: 'Costco' }));

        expect(onClear).toHaveBeenCalledOnce();
        expect(onSelect).not.toHaveBeenCalled();
    });

    it('does nothing when "Any store" is clicked while already chosen', async () => {
        const { onSelect, onClear } = renderFacet(null);

        await userEvent.click(screen.getByRole('radio', { name: 'Any store' }));

        expect(onClear).not.toHaveBeenCalled();
        expect(onSelect).not.toHaveBeenCalled();
    });

    it('speaks of groups and recipes', () => {
        renderFacet(null, [{ id: 1, name: 'Dairy' }], 'group');
        renderFacet(null, [{ id: 3, name: 'Pancakes' }], 'recipe');

        expect(isChosen('Any group', screen.getByRole('group', { name: 'Groups' }))).toBe(true);
        expect(isChosen('Any recipe', screen.getByRole('group', { name: 'Recipes' }))).toBe(true);
    });

    it('shows "Any store" when the remembered one is unknown', () => {
        renderFacet(42);

        expect(isChosen('Any store')).toBe(true);
    });

    it('renders nothing when there is nothing to choose', () => {
        const { container } = render(
            <TagFacet noun="store" options={[]} chosenId={null} onSelect={() => {}} onClear={() => {}} />,
        );

        expect(container.childElementCount).toBe(0);
    });
});
