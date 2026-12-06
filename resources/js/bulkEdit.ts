/** A bulk-edit checkbox: on every selected item, on none, or left as each item has it. */
export type TagState = 'checked' | 'unchecked' | 'mixed';

export type TagKind = 'groups' | 'stores';

interface Tagged {
    groups: { id: number }[];
    stores: { id: number }[];
}

/** How each offered tag's checkbox starts, from the selected items (intent/bulk_edit.md). */
export function startingStates(items: Tagged[], kind: TagKind, offered: number[]): Record<number, TagState> {
    return Object.fromEntries(
        offered.map((id) => {
            const having = items.filter((item) => item[kind].some((tag) => tag.id === id)).length;

            return [id, having === 0 ? 'unchecked' : having === items.length ? 'checked' : 'mixed'];
        }),
    );
}

/** A tap's next state; only a checkbox that started mixed can return to mixed. */
export function nextState(state: TagState, start: TagState): TagState {
    if (start === 'mixed') {
        return state === 'mixed' ? 'checked' : state === 'checked' ? 'unchecked' : 'mixed';
    }

    return state === 'checked' ? 'unchecked' : 'checked';
}

/** The item's new tag ids: unticked ones removed, ticked ones added, the rest kept in order. */
export function retag(item: Tagged, kind: TagKind, states: Record<number, TagState>): number[] {
    const kept = item[kind].map((tag) => tag.id).filter((id) => states[id] !== 'unchecked');
    const added = Object.entries(states)
        .filter(([id, state]) => state === 'checked' && !kept.includes(Number(id)))
        .map(([id]) => Number(id));

    return [...kept, ...added];
}
