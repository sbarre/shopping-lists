import { useState } from 'react';
import { Link, router } from '@inertiajs/react';

import { api, errorMessage } from '../../api';
import SiteFooter from '../../components/SiteFooter';
import TagChoices from '../../components/TagChoices';

interface Option {
    id: number;
    name: string;
}

interface Props {
    list: { id: number; name: string; shared: boolean };
    visibleTo: number[];
    groupIds: number[];
    storeIds: number[];
    users: Option[];
    groups: Option[];
    stores: Option[];
}

export default function Edit({
    list,
    visibleTo: initialVisibleTo,
    users,
    groups,
    stores,
    groupIds: initialGroupIds,
    storeIds: initialStoreIds,
}: Props) {
    const [name, setName] = useState(list.name);
    const [shared, setShared] = useState(list.shared);
    const [visibleTo, setVisibleTo] = useState(initialVisibleTo);
    const [groupIds, setGroupIds] = useState(initialGroupIds);
    const [storeIds, setStoreIds] = useState(initialStoreIds);
    const [error, setError] = useState<string | null>(null);
    const [deleting, setDeleting] = useState(false);

    async function submit(event: React.FormEvent) {
        event.preventDefault();
        setError(null);

        const body: Record<string, unknown> = { name, shared, groups: groupIds, stores: storeIds };

        if (!shared) {
            body.visible_to = visibleTo;
        }

        const response = await api(`/api/lists/${list.id}`, 'PATCH', body);

        if (!response.ok) {
            setError(await errorMessage(response, 'Could not update the list.'));

            return;
        }

        router.visit(`/lists/${list.id}`);
    }

    async function remove() {
        if (!window.confirm('Delete this list? Its items stay available to add to other lists.')) {
            return;
        }

        setDeleting(true);

        const response = await api(`/api/lists/${list.id}`, 'DELETE', {});

        if (!response.ok) {
            setDeleting(false);
            setError(await errorMessage(response, 'Could not delete the list.'));

            return;
        }

        router.visit('/');
    }

    function toggleUser(id: number, checked: boolean) {
        setVisibleTo((current) => (checked ? [...current, id] : current.filter((entry) => entry !== id)));
    }

    return (
        <div className="min-h-screen">
            <header className="mx-auto flex max-w-lg items-center gap-2 px-4 pt-6">
                <Link
                    href={`/lists/${list.id}`}
                    aria-label="Back to the list"
                    className="link px-1 text-2xl leading-none no-underline"
                >
                    ‹
                </Link>
                <h1 className="text-2xl">Edit list</h1>
            </header>

            <main className="mx-auto max-w-lg px-4 py-6">
                <form onSubmit={submit} className="card space-y-6 p-6">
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

                    <label className="flex items-center gap-2 text-sm">
                        <input type="checkbox" checked={shared} onChange={(event) => setShared(event.target.checked)} />
                        Share with everyone
                    </label>

                    {!shared && users.length > 0 && (
                        <fieldset>
                            <legend className="label mb-2">Visible to</legend>

                            <div className="space-y-2">
                                {users.map((user) => (
                                    <label key={user.id} className="flex items-center gap-2 text-sm">
                                        <input
                                            type="checkbox"
                                            checked={visibleTo.includes(user.id)}
                                            onChange={(event) => toggleUser(user.id, event.target.checked)}
                                        />
                                        {user.name}
                                    </label>
                                ))}
                            </div>

                            <p className="mt-2 text-xs text-bark">You will always see your own lists.</p>
                        </fieldset>
                    )}

                    <TagChoices legend="Groups" options={groups} chosen={groupIds} onChange={setGroupIds} />
                    <TagChoices legend="Stores" options={stores} chosen={storeIds} onChange={setStoreIds} />

                    {error && <p className="error">{error}</p>}

                    <button type="submit" className="btn btn-primary w-full">
                        Save changes
                    </button>
                </form>

                <button type="button" onClick={remove} disabled={deleting} className="btn btn-danger mt-6 w-full">
                    {deleting ? 'Deleting…' : 'Delete list'}
                </button>
            </main>

            <SiteFooter />
        </div>
    );
}
