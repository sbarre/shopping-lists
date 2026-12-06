import { Link } from '@inertiajs/react';

export default function SiteFooter() {
    return (
        <footer className="mx-auto max-w-lg px-4 pb-10">
            <nav aria-label="Site" className="flex gap-4 border-t-2 border-ink pt-4">
                <Link href="/activity" className="link text-sm">
                    Activity
                </Link>
            </nav>
        </footer>
    );
}
