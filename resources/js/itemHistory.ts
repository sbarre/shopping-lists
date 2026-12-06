export interface ItemEvent {
    id: number;
    action: 'created' | 'updated' | 'deleted';
    changes: Record<string, unknown>;
    at: string;
    actor: { id: number; name: string } | null;
    /** The list the change was made through. */
    list?: { id: number; name: string };
}

interface Change<T> {
    from: T;
    to: T;
}

/** An `updated` event's changes: only the fields that changed. */
interface Changes {
    purchased?: Change<boolean>;
    name?: Change<string>;
    quantity?: Change<string>;
    notes?: Change<string | null>;
    groups?: Change<string[]>;
    stores?: Change<string[]>;
}

const and = new Intl.ListFormat('en', { type: 'conjunction' });

/**
 * One audit event as a sentence, such as "Sam marked this bought". Seen from
 * list `here`, a change made on another list says where: "… on Costco".
 */
export function describeEvent(event: ItemEvent, here?: number): string {
    const where = here !== undefined && event.list && event.list.id !== here ? ` on ${event.list.name}` : '';

    return describeChange(event) + where;
}

function describeChange(event: ItemEvent): string {
    const who = event.actor?.name ?? 'A former user';

    if (event.action === 'created') {
        return `${who} added this`;
    }

    if (event.action === 'deleted') {
        return `${who} removed this`;
    }

    const changes = event.changes as Changes;
    const phrases: string[] = [];

    if (changes.purchased) {
        phrases.push(changes.purchased.to ? 'marked this bought' : 'marked this not bought');
    }

    if (changes.name) {
        phrases.push(`renamed it from ${changes.name.from} to ${changes.name.to}`);
    }

    if (changes.quantity) {
        phrases.push(`changed the quantity from ${changes.quantity.from} to ${changes.quantity.to}`);
    }

    if (changes.notes) {
        phrases.push(changes.notes.to === null ? 'cleared the notes' : 'changed the notes');
    }

    for (const field of ['groups', 'stores'] as const) {
        const names = changes[field]?.to;

        if (names) {
            phrases.push(names.length === 0 ? `cleared the ${field}` : `set the ${field} to ${names.join(', ')}`);
        }
    }

    return `${who} ${phrases.length > 0 ? and.format(phrases) : 'updated this'}`;
}

/** "just now", "5m ago", "2h ago", "6d ago", then the date. */
export function timeAgo(at: string, now: Date = new Date()): string {
    const seconds = (now.getTime() - new Date(at).getTime()) / 1000;

    if (seconds < 60) {
        return 'just now';
    }

    if (seconds < 3600) {
        return `${Math.floor(seconds / 60)}m ago`;
    }

    if (seconds < 86400) {
        return `${Math.floor(seconds / 3600)}h ago`;
    }

    if (seconds < 7 * 86400) {
        return `${Math.floor(seconds / 86400)}d ago`;
    }

    return new Date(at).toLocaleDateString();
}
