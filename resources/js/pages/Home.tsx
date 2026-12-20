import { useEffect } from 'react';
import { Link, router } from '@inertiajs/react';
import { Cog8ToothIcon } from '@heroicons/react/24/solid';

import SiteFooter from '../components/SiteFooter';
import { shownFromHistory } from '../historyRestore';

interface List {
    id: number;
    name: string;
    shared: boolean;
    items_count: number;
}

interface Recipe {
    id: number;
    name: string;
    list: { id: number; name: string } | null;
    items_count: number;
}

interface Props {
    lists: List[];
    recipes: Recipe[];
    /** The shared APP_NAME. */
    name: string;
}

export default function Home({ lists, recipes, name }: Props) {
    // Back/forward redraws this page from history; fetch the counts fresh (reload keeps state, so no remount)...
    useEffect(() => {
        if (shownFromHistory()) {
            router.reload({ showProgress: false });
        }
    }, []);

    return (
        <div className="min-h-screen">
            <header className="mx-auto flex max-w-lg items-center justify-between px-4 pt-6">
                <h1 className="text-2xl">{name}</h1>

                <Link href="/settings" aria-label="Settings" className="text-bark hover:text-ink">
                    <Cog8ToothIcon aria-hidden className="size-6" />
                </Link>
            </header>

            <main className="mx-auto max-w-lg px-4 py-6">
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

                <Link href="/lists/new" className="btn btn-primary mt-6 w-full">
                    New list
                </Link>

                <h2 className="mt-10 mb-4 text-xl">Recipes</h2>

                {recipes.length === 0 ? (
                    <p className="text-sm text-bark">
                        No recipes yet. A recipe adds a set of items to a list in one tap.
                    </p>
                ) : (
                    <ul className="card divide-y-2 divide-ink">
                        {recipes.map((recipe) => (
                            <li key={recipe.id}>
                                <Link
                                    href={`/recipes/${recipe.id}`}
                                    className="flex items-center justify-between gap-3 px-4 py-4 hover:bg-white"
                                >
                                    <div>
                                        <p className="font-semibold">{recipe.name}</p>
                                        <p className="text-xs text-bark">
                                            {recipe.list?.name ?? 'No list'} · {recipe.items_count}{' '}
                                            {recipe.items_count === 1 ? 'item' : 'items'}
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

                <Link href="/recipes/new" className="btn btn-recipe mt-6 w-full">
                    New recipe
                </Link>
            </main>

            <SiteFooter />
        </div>
    );
}
