export type Status = 'all' | 'to-buy' | 'bought';

export interface ItemFilter {
    status: Status;
    storeId: number | null;
    text: string;
}

export const NO_FILTER: ItemFilter = { status: 'all', storeId: null, text: '' };

/** Where the list page starts, and what "Clear filters" goes back to. */
export const STARTING_FILTER: ItemFilter = { ...NO_FILTER, status: 'to-buy' };

interface Filterable {
    name: string;
    purchased: boolean;
    stores: { id: number }[];
}

/**
 * The API's filter semantics (intent/models.md) applied to items already
 * loaded, plus the name filter. Given the list's offered store ids, only those
 * stores count, as on a list.
 */
export function filterItems<T extends Filterable>(items: T[], filter: ItemFilter, offeredStoreIds?: number[]): T[] {
    const text = filter.text.trim().toLowerCase();
    const counted = (item: T) =>
        offeredStoreIds ? item.stores.filter((store) => offeredStoreIds.includes(store.id)) : item.stores;

    return items.filter(
        (item) =>
            (filter.status === 'all' || item.purchased === (filter.status === 'bought')) &&
            (filter.storeId === null ||
                counted(item).length === 0 ||
                counted(item).some((store) => store.id === filter.storeId)) &&
            item.name.toLowerCase().includes(text),
    );
}
