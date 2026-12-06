import { useEffect, useState } from 'react';
import { Form, Link } from '@inertiajs/react';

import { api, errorMessage } from '../api';
import { byName } from '../sort';
import SiteFooter from '../components/SiteFooter';

interface Tag {
    id: number;
    name: string;
}

interface Props {
    groups: Tag[];
    stores: Tag[];
}

export default function Settings({ groups, stores }: Props) {
    return (
        <div className="min-h-screen">
            <header className="mx-auto flex max-w-lg items-center gap-2 px-4 pt-6">
                <Link href="/" aria-label="Back to lists" className="link px-1 text-2xl leading-none no-underline">
                    ‹
                </Link>
                <h1 className="text-2xl">Settings</h1>
                <Form action="/logout" method="post" className="ml-auto">
                    {({ processing }) => (
                        <button type="submit" disabled={processing} className="link text-sm disabled:opacity-50">
                            Sign out
                        </button>
                    )}
                </Form>
            </header>

            <main className="mx-auto max-w-lg space-y-8 px-4 py-6">
                <TagSection title="Groups" noun="group" endpoint="/api/groups" initial={groups} />
                <TagSection title="Stores" noun="store" endpoint="/api/stores" initial={stores} />
                <ApiKeySection />
            </main>

            <SiteFooter />
        </div>
    );
}

interface TagSectionProps {
    title: string;
    noun: string;
    endpoint: string;
    initial: Tag[];
}

function TagSection({ title, noun, endpoint, initial }: TagSectionProps) {
    const [tags, setTags] = useState(initial);
    const [name, setName] = useState('');
    const [editing, setEditing] = useState<Tag | null>(null);
    const [error, setError] = useState<string | null>(null);

    async function add(event: React.FormEvent) {
        event.preventDefault();
        setError(null);

        const response = await api(endpoint, 'POST', { name });

        if (!response.ok) {
            setError(await errorMessage(response, `Could not add the ${noun}.`));

            return;
        }

        const created = (await response.json()) as Tag;

        setTags((current) => [...current, created].sort(byName));
        setName('');
    }

    async function rename(event: React.FormEvent) {
        event.preventDefault();

        if (!editing) {
            return;
        }

        const previous = tags;

        setError(null);
        setTags((current) => current.map((tag) => (tag.id === editing.id ? editing : tag)).sort(byName));
        setEditing(null);

        const response = await api(`${endpoint}/${editing.id}`, 'PATCH', { name: editing.name });

        if (!response.ok) {
            setTags(previous);
            setError(await errorMessage(response, `Could not rename the ${noun}.`));
        }
    }

    async function remove(tag: Tag) {
        if (!window.confirm(`Delete "${tag.name}"? Items and lists keep existing and only lose this ${noun}.`)) {
            return;
        }

        const previous = tags;

        setError(null);
        setTags((current) => current.filter((entry) => entry.id !== tag.id));

        const response = await api(`${endpoint}/${tag.id}`, 'DELETE', {});

        if (!response.ok) {
            setTags(previous);
            setError(await errorMessage(response, `Could not delete the ${noun}.`));
        }
    }

    return (
        <section className="card space-y-4 p-6">
            <h2 className="text-xl">{title}</h2>

            <form onSubmit={add} className="flex gap-2">
                <input
                    value={name}
                    onChange={(event) => setName(event.target.value)}
                    placeholder={`New ${noun}…`}
                    aria-label={`New ${noun} name`}
                    autoComplete="off"
                    className="field min-w-0 flex-1"
                />
                <button type="submit" className="btn btn-primary py-2">
                    Add
                </button>
            </form>

            {error && <p className="error">{error}</p>}

            {tags.length === 0 ? (
                <p className="text-sm text-bark">No {noun}s yet. Add one above to tag items with it.</p>
            ) : (
                <ul className="divide-y-2 divide-ink border-2 border-ink">
                    {tags.map((tag) =>
                        editing?.id === tag.id ? (
                            <li key={tag.id}>
                                <form onSubmit={rename} className="flex gap-2 p-2">
                                    <input
                                        value={editing.name}
                                        onChange={(event) => setEditing({ ...editing, name: event.target.value })}
                                        aria-label={`Rename ${tag.name}`}
                                        autoFocus
                                        autoComplete="off"
                                        className="field min-w-0 flex-1"
                                    />
                                    <button type="submit" className="btn btn-primary py-2">
                                        Save
                                    </button>
                                    <button
                                        type="button"
                                        onClick={() => setEditing(null)}
                                        className="btn btn-secondary py-2"
                                    >
                                        Cancel
                                    </button>
                                </form>
                            </li>
                        ) : (
                            <li key={tag.id} className="flex items-center gap-2 bg-paper p-2 pl-3">
                                <span className="min-w-0 flex-1 truncate">{tag.name}</span>
                                <button
                                    type="button"
                                    onClick={() => setEditing(tag)}
                                    className="btn btn-secondary px-3 py-1.5"
                                >
                                    Rename
                                </button>
                                <button
                                    type="button"
                                    onClick={() => remove(tag)}
                                    aria-label={`Delete ${tag.name}`}
                                    className="btn btn-danger px-3 py-1.5"
                                >
                                    Delete
                                </button>
                            </li>
                        ),
                    )}
                </ul>
            )}
        </section>
    );
}

function ApiKeySection() {
    const [apiKey, setApiKey] = useState<string | null>(null);

    useEffect(() => {
        void fetch('/api/me', { headers: { Accept: 'application/json' } })
            .then((response) => (response.ok ? response.json() : null))
            .then((me: { api_key: string } | null) => setApiKey(me?.api_key ?? null));
    }, []);

    return (
        <section className="card space-y-4 p-6">
            <h2 className="text-xl">API key</h2>
            <p className="text-sm text-bark">
                Call the API as yourself by sending <code className="font-mono">Authorization: Bearer &lt;key&gt;</code>
                . Keep it secret: it works like your password.
            </p>
            {apiKey && (
                <code className="block border-2 border-ink bg-paper p-3 font-mono break-all select-all">{apiKey}</code>
            )}
        </section>
    );
}
