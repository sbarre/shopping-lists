import { describe, expect, it } from 'vite-plus/test';

import { nextState, retag, startingStates } from './bulkEdit';

const dairy = { id: 1, name: 'Dairy' };
const bakery = { id: 2, name: 'Bakery' };
const frozen = { id: 3, name: 'Frozen' };
const hidden = { id: 9, name: 'Not offered here' };

const milk = { groups: [dairy, hidden], stores: [] };
const bread = { groups: [dairy, bakery], stores: [] };

describe('startingStates', () => {
    it('ticks what every selected item has, leaves what none has, and marks the rest mixed', () => {
        expect(startingStates([milk, bread], 'groups', [dairy.id, bakery.id, frozen.id])).toEqual({
            [dairy.id]: 'checked',
            [bakery.id]: 'mixed',
            [frozen.id]: 'unchecked',
        });
    });
});

describe('nextState', () => {
    it('cycles a mixed start through checked and unchecked back to mixed', () => {
        expect(nextState('mixed', 'mixed')).toBe('checked');
        expect(nextState('checked', 'mixed')).toBe('unchecked');
        expect(nextState('unchecked', 'mixed')).toBe('mixed');
    });

    it('toggles a checked or unchecked start without ever becoming mixed', () => {
        expect(nextState('checked', 'checked')).toBe('unchecked');
        expect(nextState('unchecked', 'checked')).toBe('checked');
        expect(nextState('unchecked', 'unchecked')).toBe('checked');
    });
});

describe('retag', () => {
    it('adds ticked tags, removes unticked ones, and keeps mixed and unoffered ones as they are', () => {
        const states = { [dairy.id]: 'unchecked', [bakery.id]: 'mixed', [frozen.id]: 'checked' } as const;

        expect(retag(milk, 'groups', states)).toEqual([hidden.id, frozen.id]);
        expect(retag(bread, 'groups', states)).toEqual([bakery.id, frozen.id]);
    });

    it("doesn't add a tag the item already has twice", () => {
        expect(retag(bread, 'groups', { [dairy.id]: 'checked' })).toEqual([dairy.id, bakery.id]);
    });
});
