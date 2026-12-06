import { Link } from '@inertiajs/react';

import ActivityFeed, { type ActivityEntry } from '../components/ActivityFeed';
import SiteFooter from '../components/SiteFooter';

export default function Activity({ events }: { events: ActivityEntry[] }) {
    return (
        <div className="min-h-screen">
            <header className="mx-auto flex max-w-lg items-center gap-2 px-4 pt-6">
                <Link href="/" aria-label="Back to lists" className="link px-1 text-2xl leading-none no-underline">
                    ‹
                </Link>
                <h1 className="text-2xl">Activity</h1>
            </header>

            <main className="mx-auto max-w-lg px-4 py-6">
                <ActivityFeed initial={events} />
            </main>

            <SiteFooter />
        </div>
    );
}
