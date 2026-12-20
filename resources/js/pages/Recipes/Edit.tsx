import { useRef, useState } from 'react';
import { Link, router } from '@inertiajs/react';
import { LinkIcon, XMarkIcon } from '@heroicons/react/24/solid';

import { api, errorMessage } from '../../api';
import ItemNameInput from '../../components/ItemNameInput';
import SiteFooter from '../../components/SiteFooter';

interface Named {
    id: number;
    name: string;
}

interface Recipe {
    id: number;
    name: string;
    description: string | null;
    source_url: string | null;
    list: Named | null;
    items: Named[];
}

interface Props {
    /** `null` on the new recipe page. */
    recipe: Recipe | null;
    /** The lists the user can see. */
    lists: Named[];
}

/** A draft item: catalogue items have an id, new ones don't until saved. */
interface DraftItem {
    id?: number;
    name: string;
}

function byName(a: DraftItem, b: DraftItem) {
    return a.name.localeCompare(b.name, undefined, { sensitivity: 'base' });
}

/** The URL to link to, when it's a web link: never a `javascript:` or other scheme. */
function webLink(text: string) {
    try {
        const url = new URL(text.trim());

        return url.protocol === 'http:' || url.protocol === 'https:' ? url.href : null;
    } catch {
        return null;
    }
}

function itemsCount(count: number) {
    return `${count} ${count === 1 ? 'item' : 'items'}`;
}

/** Creates and edits a recipe; nothing is saved until "Save" (intent/recipes.md). */
export default function Edit({ recipe, lists }: Props) {
    const [saved, setSaved] = useState(recipe);
    const [name, setName] = useState(recipe?.name ?? '');
    const [description, setDescription] = useState(recipe?.description ?? '');
    const [sourceUrl, setSourceUrl] = useState(recipe?.source_url ?? '');
    const [listId, setListId] = useState(recipe?.list?.id ?? null);
    const [items, setItems] = useState<DraftItem[]>(recipe?.items ?? []);
    const [adding, setAdding] = useState('');
    const [error, setError] = useState<string | null>(null);
    const [notice, setNotice] = useState<string | null>(null);
    const [busy, setBusy] = useState(false);
    const addInput = useRef<HTMLInputElement>(null);

    const body = {
        name,
        description: description.trim() === '' ? null : description,
        source_url: sourceUrl.trim() === '' ? null : sourceUrl.trim(),
        list: listId,
        items: items.map((item) => item.name),
    };
    const unsaved =
        saved === null ||
        JSON.stringify(body) !==
            JSON.stringify({
                name: saved.name,
                description: saved.description,
                source_url: saved.source_url,
                list: saved.list?.id ?? null,
                items: saved.items.map((item) => item.name),
            });
    const canActOnList = !unsaved && !busy && saved?.list != null;

    function add(item: DraftItem) {
        const name = item.name.trim();

        if (name !== '' && !items.some((existing) => existing.name.toLowerCase() === name.toLowerCase())) {
            setItems([...items, { ...item, name }].sort(byName));
        }

        setAdding('');
        addInput.current?.focus();
    }

    async function save(event: React.FormEvent) {
        event.preventDefault();
        setError(null);
        setNotice(null);
        setBusy(true);

        const response = await api(saved ? `/api/recipes/${saved.id}` : '/api/recipes', saved ? 'PUT' : 'POST', body);
        setBusy(false);

        if (!response.ok) {
            setError(await errorMessage(response, 'Could not save the recipe.'));

            return;
        }

        const stored = (await response.json()) as Recipe;

        if (!saved) {
            router.visit(`/recipes/${stored.id}`);

            return;
        }

        setSaved(stored);
        setItems(stored.items);
    }

    async function markItems(method: 'POST' | 'DELETE') {
        if (!saved?.list) {
            return;
        }

        setError(null);
        setNotice(null);
        setBusy(true);

        const response = await api(`/api/recipes/${saved.id}/to-buy`, method, {});
        setBusy(false);

        if (!response.ok) {
            setError(await errorMessage(response, 'Could not update the list.'));

            return;
        }

        const count = itemsCount(saved.items.length);
        setNotice(
            method === 'POST' ? `Added ${count} to ${saved.list.name}` : `Marked ${count} bought on ${saved.list.name}`,
        );
    }

    async function remove() {
        if (!saved || !window.confirm('Delete this recipe? Its items stay on the list.')) {
            return;
        }

        setBusy(true);

        const response = await api(`/api/recipes/${saved.id}`, 'DELETE', {});

        if (!response.ok) {
            setBusy(false);
            setError(await errorMessage(response, 'Could not delete the recipe.'));

            return;
        }

        router.visit('/');
    }

    return (
        <div className="min-h-screen">
            <header className="mx-auto flex max-w-lg items-center gap-2 px-4 pt-6 lg:mx-0">
                <Link href="/" aria-label="Back to home" className="link px-1 text-2xl leading-none no-underline">
                    ‹
                </Link>
                <h1 className="text-2xl">{saved ? saved.name : 'New recipe'}</h1>
            </header>

            <main className="mx-auto max-w-lg space-y-6 px-4 py-6 lg:mx-0 lg:grid lg:max-w-[68rem] lg:grid-cols-2 lg:items-start lg:gap-x-8 lg:gap-y-6 lg:space-y-0">
                <form onSubmit={save} className="card space-y-4 p-6">
                    <div>
                        <label htmlFor="name" className="label">
                            Name
                        </label>
                        <input
                            id="name"
                            value={name}
                            onChange={(event) => setName(event.target.value)}
                            autoComplete="off"
                            className="field"
                        />
                    </div>

                    <div>
                        <label htmlFor="description" className="label">
                            Description
                        </label>
                        <textarea
                            id="description"
                            rows={3}
                            value={description}
                            onChange={(event) => setDescription(event.target.value)}
                            className="field"
                        />
                    </div>

                    <div>
                        <label htmlFor="source_url" className="label">
                            Source URL
                        </label>
                        <div className="flex gap-2">
                            <input
                                id="source_url"
                                type="url"
                                inputMode="url"
                                autoComplete="off"
                                value={sourceUrl}
                                onChange={(event) => setSourceUrl(event.target.value)}
                                placeholder="https://"
                                className="field min-w-0 flex-1"
                            />
                            {webLink(sourceUrl) && (
                                <a
                                    href={webLink(sourceUrl)!}
                                    target="_blank"
                                    rel="noopener noreferrer"
                                    aria-label="Open source URL"
                                    className="btn btn-recipe shrink-0 px-3 py-0"
                                >
                                    <LinkIcon aria-hidden className="size-5" />
                                </a>
                            )}
                        </div>
                    </div>

                    <div>
                        <label htmlFor="list" className="label">
                            List
                        </label>
                        <select
                            id="list"
                            value={listId ?? ''}
                            onChange={(event) =>
                                setListId(event.target.value === '' ? null : Number(event.target.value))
                            }
                            className="field"
                        >
                            <option value="">Choose a list</option>
                            {lists.map((list) => (
                                <option key={list.id} value={list.id}>
                                    {list.name}
                                </option>
                            ))}
                        </select>
                    </div>

                    {error && <p className="error">{error}</p>}

                    <button type="submit" disabled={busy} className="btn btn-recipe w-full">
                        Save
                    </button>

                    {saved && (
                        <div className="flex gap-2">
                            <button
                                type="button"
                                onClick={() => void markItems('POST')}
                                disabled={!canActOnList}
                                className="btn btn-secondary flex-1"
                            >
                                Add to list
                            </button>
                            <button
                                type="button"
                                onClick={() => void markItems('DELETE')}
                                disabled={!canActOnList}
                                className="btn btn-secondary flex-1"
                            >
                                Remove from list
                            </button>
                        </div>
                    )}

                    {notice && (
                        <p role="status" className="text-sm text-clay">
                            {notice}
                        </p>
                    )}
                </form>

                {/* On wide screens the items sit beside the form, spanning its row and the delete button's... */}
                <section className="space-y-4 lg:row-span-2">
                    <form
                        onSubmit={(event) => {
                            event.preventDefault();
                            add({ name: adding });
                        }}
                        className="flex"
                    >
                        <ItemNameInput
                            ref={addInput}
                            already={items.flatMap((item) => (item.id === undefined ? [] : [item.id]))}
                            alreadyLabel="Already in the recipe"
                            value={adding}
                            onChange={setAdding}
                            onPick={add}
                        />
                    </form>

                    {items.length === 0 ? (
                        <p className="text-sm text-bark">No items yet. Add some above.</p>
                    ) : (
                        <ul aria-label="Recipe items" className="card divide-y-2 divide-ink">
                            {items.map((item) => (
                                <li key={item.name} className="flex items-center gap-2 px-4 py-3">
                                    <span className="flex-1 font-semibold">{item.name}</span>
                                    {item.id === undefined && <span className="badge">New</span>}
                                    <button
                                        type="button"
                                        onClick={() => setItems(items.filter((other) => other !== item))}
                                        aria-label={`Remove ${item.name}`}
                                        className="text-bark hover:text-ink"
                                    >
                                        <XMarkIcon aria-hidden className="size-6" />
                                    </button>
                                </li>
                            ))}
                        </ul>
                    )}
                </section>

                {saved && (
                    <button type="button" onClick={remove} disabled={busy} className="btn btn-danger w-full">
                        Delete recipe
                    </button>
                )}
            </main>

            <SiteFooter className="lg:mx-0" />
        </div>
    );
}
