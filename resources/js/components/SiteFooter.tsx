import { Link } from '@inertiajs/react';

/** `className` adds to the footer's own classes, e.g. to align it on a wide-screen layout. */
export default function SiteFooter({ className = '' }: { className?: string }) {
    return (
        <footer className={`mx-auto max-w-lg px-4 pb-10 ${className}`}>
            <nav aria-label="Site" className="flex gap-4 border-t-2 border-ink pt-4">
                <Link href="/activity" className="link text-sm">
                    Activity
                </Link>
            </nav>
        </footer>
    );
}
