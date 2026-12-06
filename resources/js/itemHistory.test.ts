import { describe, expect, it } from 'vite-plus/test';

import { describeEvent, timeAgo, type ItemEvent } from './itemHistory';

const sam = { id: 1, name: 'Sam' };

function event(changes: Record<string, unknown>, overrides: Partial<ItemEvent> = {}): ItemEvent {
    return { id: 1, action: 'updated', changes, at: '2026-12-06T12:00:00Z', actor: sam, ...overrides };
}

describe('describeEvent', () => {
    it('names the actor, or a former user once their account is gone', () => {
        expect(describeEvent(event({}, { action: 'created' }))).toBe('Sam added this');
        expect(describeEvent(event({}, { action: 'created', actor: null }))).toBe('A former user added this');
    });

    it('says "removed this" when the item was taken off its list', () => {
        expect(describeEvent(event({}, { action: 'deleted' }))).toBe('Sam removed this');
    });

    it('says where it happened when that was another list than this one', () => {
        const onCostco = event({ purchased: { from: false, to: true } }, { list: { id: 2, name: 'Costco' } });

        expect(describeEvent(onCostco, 1)).toBe('Sam marked this bought on Costco');
        expect(describeEvent(onCostco, 2)).toBe('Sam marked this bought');
        expect(describeEvent(onCostco)).toBe('Sam marked this bought');
    });

    it('describes purchase toggles', () => {
        expect(describeEvent(event({ purchased: { from: false, to: true } }))).toBe('Sam marked this bought');
        expect(describeEvent(event({ purchased: { from: true, to: false } }))).toBe('Sam marked this not bought');
    });

    it('describes renames and quantity changes', () => {
        expect(describeEvent(event({ name: { from: 'Milk', to: 'Oat milk' } }))).toBe(
            'Sam renamed it from Milk to Oat milk',
        );
        expect(describeEvent(event({ quantity: { from: '1', to: '1.5' } }))).toBe(
            'Sam changed the quantity from 1 to 1.5',
        );
    });

    it('describes notes changes without quoting them', () => {
        expect(describeEvent(event({ notes: { from: null, to: 'The blue one' } }))).toBe('Sam changed the notes');
        expect(describeEvent(event({ notes: { from: 'The blue one', to: null } }))).toBe('Sam cleared the notes');
    });

    it('describes group and store changes, including clearing them', () => {
        expect(describeEvent(event({ groups: { from: [], to: ['Dairy', 'Produce'] } }))).toBe(
            'Sam set the groups to Dairy, Produce',
        );
        expect(describeEvent(event({ stores: { from: ['Costco'], to: [] } }))).toBe('Sam cleared the stores');
    });

    it('joins several changes with "and", in a stable order', () => {
        expect(
            describeEvent(
                event({
                    quantity: { from: '1', to: '2' },
                    purchased: { from: false, to: true },
                }),
            ),
        ).toBe('Sam marked this bought and changed the quantity from 1 to 2');
    });
});

describe('timeAgo', () => {
    const now = new Date('2026-12-06T12:00:00Z');
    const ago = (seconds: number) => new Date(now.getTime() - seconds * 1000).toISOString();

    it('is "just now" under a minute', () => {
        expect(timeAgo(ago(59), now)).toBe('just now');
    });

    it('counts minutes, hours, and days up to a week', () => {
        expect(timeAgo(ago(5 * 60), now)).toBe('5m ago');
        expect(timeAgo(ago(2 * 3600 + 59), now)).toBe('2h ago');
        expect(timeAgo(ago(6 * 86400), now)).toBe('6d ago');
    });

    it('shows the date after a week', () => {
        const at = ago(8 * 86400);

        expect(timeAgo(at, now)).toBe(new Date(at).toLocaleDateString());
    });
});
