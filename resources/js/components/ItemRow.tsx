import { useEffect, useId, useRef, useState } from 'react';
import { DocumentTextIcon, PencilSquareIcon } from '@heroicons/react/24/solid';

export interface Tag {
    id: number;
    name: string;
}

export interface Item {
    id: number;
    name: string;
    quantity: string;
    purchased: boolean;
    notes?: string | null;
    groups: Tag[];
    stores: Tag[];
}

/** How long ticking an item waits before it's marked bought, so a mis-tap can be undone. Matches `animate-fill-from-right`. */
export const BOUGHT_DELAY_MS = 1500;

interface Props {
    item: Item;
    /** The groups and stores this list offers: the only tags its rows show. */
    offered: { groups: Tag[]; stores: Tag[] };
    onToggle: (item: Item, purchased: boolean) => void;
    onEdit: (item: Item) => void;
    /** Given in select mode (intent/bulk_edit.md): the whole row selects, and does nothing else. */
    selection?: { selected: boolean; onSelect: (selected: boolean) => void };
    /** True while this item is open in the item sheet. */
    editing?: boolean;
}

export default function ItemRow({ item, offered, onToggle, onEdit, selection, editing = false }: Props) {
    const tags = [
        ...item.groups.filter((group) => offered.groups.some((tag) => tag.id === group.id)),
        ...item.stores.filter((store) => offered.stores.some((tag) => tag.id === store.id)),
    ];
    const notesId = useId();
    const [showingNotes, setShowingNotes] = useState(false);
    const [ticking, setTicking] = useState(false);
    const bought = item.purchased || ticking;
    const latest = useRef({ item, onToggle });
    const cancelled = useRef(false);

    useEffect(() => {
        latest.current = { item, onToggle };
    });

    useEffect(() => {
        if (!ticking) {
            return;
        }

        let saved = false;
        const save = () => {
            saved = true;
            latest.current.onToggle(latest.current.item, true);
        };
        const timer = setTimeout(() => {
            save();
            setTicking(false);
        }, BOUGHT_DELAY_MS);

        return () => {
            clearTimeout(timer);

            // The row went away mid-countdown: the tick was meant, so save it now...
            if (!saved && !cancelled.current) {
                save();
            }
        };
    }, [ticking]);

    function check(checked: boolean) {
        if (ticking) {
            cancelled.current = true;
            setTicking(false);
        } else if (checked) {
            cancelled.current = false;
            setTicking(true);
        } else {
            onToggle(item, false);
        }
    }

    const details = (
        <>
            <span className="flex items-center gap-1.5">
                <span className={`truncate text-base ${bought ? 'text-bark line-through' : ''}`}>
                    {item.name}
                    {item.quantity !== '1' && <span className="font-mono text-bark"> ×{item.quantity}</span>}
                </span>
                {item.notes && <DocumentTextIcon aria-hidden className="size-4 shrink-0 text-bark" />}
            </span>
            {tags.length > 0 && (
                <span className="block text-xs text-bark">{tags.map((tag) => tag.name).join(' · ')}</span>
            )}
        </>
    );

    if (selection) {
        return (
            <li className={selection.selected ? 'bg-sprout' : undefined}>
                <label className="flex cursor-pointer items-center gap-4 py-3 pr-4 pl-4">
                    <input
                        type="checkbox"
                        checked={selection.selected}
                        onChange={(event) => selection.onSelect(event.target.checked)}
                        aria-label={`Select ${item.name}`}
                    />
                    <span className="min-w-0 flex-1">{details}</span>
                </label>
            </li>
        );
    }

    return (
        <li aria-current={editing || undefined} className={editing ? 'bg-ochre/30' : undefined}>
            <div className="relative isolate flex items-stretch gap-1 pr-2">
                {ticking && (
                    <span
                        aria-hidden
                        className="absolute inset-0 -z-10 origin-right animate-fill-from-right bg-kraft motion-reduce:animate-none"
                    />
                )}
                <label className="flex shrink-0 cursor-pointer items-center pr-3 pl-4">
                    <input
                        type="checkbox"
                        checked={bought}
                        onChange={(event) => check(event.target.checked)}
                        aria-label={`Mark ${item.name} as ${bought ? 'not bought' : 'bought'}`}
                    />
                </label>

                {item.notes ? (
                    <button
                        type="button"
                        onClick={() => setShowingNotes((showing) => !showing)}
                        aria-expanded={showingNotes}
                        aria-controls={notesId}
                        className="min-w-0 flex-1 cursor-pointer py-3 text-left"
                    >
                        {details}
                    </button>
                ) : (
                    <span className="min-w-0 flex-1 self-center py-3">{details}</span>
                )}

                <button
                    type="button"
                    onClick={() => onEdit(item)}
                    aria-label={`Edit ${item.name}`}
                    className="shrink-0 cursor-pointer self-center p-2 text-bark hover:text-ink"
                >
                    <PencilSquareIcon aria-hidden className="size-6" />
                </button>
            </div>

            {item.notes && (
                // Rows from 0fr to 1fr slide to the notes' natural height...
                <div
                    id={notesId}
                    inert={!showingNotes}
                    className={`grid transition-[grid-template-rows] duration-200 ease-out motion-reduce:transition-none ${
                        showingNotes ? 'grid-rows-[1fr]' : 'grid-rows-[0fr]'
                    }`}
                >
                    <div className="overflow-hidden">
                        <p className="pr-4 pb-3 pl-12 text-sm whitespace-pre-line text-ink">{item.notes}</p>
                    </div>
                </div>
            )}
        </li>
    );
}
