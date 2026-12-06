import { describe, expect, it } from 'vite-plus/test';

import { filterItems, NO_FILTER, type ItemFilter } from './itemFilters';

const costco = { id: 1, name: 'Costco' };
const coop = { id: 2, name: 'Co-op' };

const dairy = { id: 1, name: 'Dairy' };
const bakery = { id: 2, name: 'Bakery' };

const items = [
    { id: 1, name: 'Oat milk', purchased: false, stores: [costco], groups: [dairy] },
    { id: 2, name: 'Bread', purchased: true, stores: [], groups: [bakery] },
    { id: 3, name: 'Semi-skimmed Milk', purchased: true, stores: [coop], groups: [dairy] },
    { id: 4, name: 'Eggs', purchased: false, stores: [costco, coop], groups: [] },
];

function names(filter: Partial<ItemFilter>): string[] {
    return filterItems(items, { ...NO_FILTER, ...filter }).map((item) => item.name);
}

describe('filterItems', () => {
    it('shows everything with no filter', () => {
        expect(names({})).toEqual(['Oat milk', 'Bread', 'Semi-skimmed Milk', 'Eggs']);
    });

    it('matches the purchased flag exactly for To buy and Bought', () => {
        expect(names({ status: 'to-buy' })).toEqual(['Oat milk', 'Eggs']);
        expect(names({ status: 'bought' })).toEqual(['Bread', 'Semi-skimmed Milk']);
    });

    it("shows a store's items plus items with no store, hiding other stores' items", () => {
        expect(names({ storeId: costco.id })).toEqual(['Oat milk', 'Bread', 'Eggs']);
        expect(names({ storeId: coop.id })).toEqual(['Bread', 'Semi-skimmed Milk', 'Eggs']);
    });

    it("counts only the list's offered stores, so an item with none of them passes as untagged", () => {
        const costcoOnly = [costco.id];

        expect(filterItems(items, { ...NO_FILTER, storeId: costco.id }, costcoOnly).map((item) => item.name)).toEqual([
            'Oat milk',
            'Bread',
            'Semi-skimmed Milk',
            'Eggs',
        ]);
    });

    it('matches names as a trimmed, case-insensitive substring', () => {
        expect(names({ text: 'MILK' })).toEqual(['Oat milk', 'Semi-skimmed Milk']);
        expect(names({ text: '  milk  ' })).toEqual(['Oat milk', 'Semi-skimmed Milk']);
        expect(names({ text: 'costco' })).toEqual([]);
        expect(names({ text: '   ' })).toHaveLength(items.length);
    });

    it('combines filters conjunctively', () => {
        expect(names({ status: 'to-buy', storeId: coop.id, text: 'egg' })).toEqual(['Eggs']);
        expect(names({ status: 'bought', storeId: costco.id, text: 'milk' })).toEqual([]);
    });
});
