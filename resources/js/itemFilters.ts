export type Status = 'all' | 'to-buy' | 'bought';

export interface ItemFilter {
    status: Status;
    storeId: number | null;
    text: string;
}

export const NO_FILTER: ItemFilter = { status: 'all', storeId: null, text: '' };

interface Filterable {
    name: string;
    purchased: boolean;
    stores: { id: number }[];
}

/** The API's filter semantics (intent/models.md) applied to items already loaded, plus the name filter. */
export function filterItems<T extends Filterable>(items: T[], filter: ItemFilter): T[] {
    const text = filter.text.trim().toLowerCase();

    return items.filter(
        (item) =>
            (filter.status === 'all' || item.purchased === (filter.status === 'bought')) &&
            (filter.storeId === null ||
                item.stores.length === 0 ||
                item.stores.some((store) => store.id === filter.storeId)) &&
            item.name.toLowerCase().includes(text),
    );
}
