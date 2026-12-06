import { Link, Form } from '@inertiajs/react';

import SiteFooter from '../components/SiteFooter';

interface List {
    id: number;
    name: string;
    shared: boolean;
    items_count: number;
}

interface Props {
    lists: List[];
    /** The shared APP_NAME. */
    name: string;
}

export default function Home({ lists, name }: Props) {
    return (
        <div className="min-h-screen">
            <header className="mx-auto flex max-w-lg items-center justify-between px-4 pt-6">
                <h1 className="text-2xl">{name}</h1>

                <div className="flex items-center gap-4">
                    <Link href="/settings" className="link text-sm">
                        Settings
                    </Link>
                    <Form action="/logout" method="post">
                        {({ processing }) => (
                            <button type="submit" disabled={processing} className="link text-sm disabled:opacity-50">
                                Sign out
                            </button>
                        )}
                    </Form>
                </div>
            </header>

            <main className="mx-auto max-w-lg px-4 py-6">
                <Link href="/lists/new" className="btn btn-primary mb-6 w-full">
                    New list
                </Link>

                {lists.length === 0 ? (
                    <p className="text-sm text-bark">No lists yet. Create one to get started.</p>
                ) : (
                    <ul className="card divide-y-2 divide-ink">
                        {lists.map((list) => (
                            <li key={list.id}>
                                <Link
                                    href={`/lists/${list.id}`}
                                    className="flex items-center justify-between gap-3 px-4 py-4 hover:bg-white"
                                >
                                    <div>
                                        <p className="font-semibold">{list.name}</p>
                                        <p className="text-xs text-bark">
                                            {list.items_count} {list.items_count === 1 ? 'item' : 'items'}
                                            {!list.shared && <span className="badge ml-2">Private</span>}
                                        </p>
                                    </div>

                                    <span aria-hidden className="text-xl font-bold">
                                        ›
                                    </span>
                                </Link>
                            </li>
                        ))}
                    </ul>
                )}
            </main>

            <SiteFooter />
        </div>
    );
}
