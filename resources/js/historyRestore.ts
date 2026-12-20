// Inertia redraws a page from browser history on back/forward without asking the server,
// so a page can check this on mount to fetch its data fresh. Imported by app.tsx so the
// listener is in place before the first back or forward.
let restored = false;

if (typeof window !== 'undefined') {
    window.addEventListener('popstate', () => {
        restored = true;
    });
    // A restore from history sends no request; any visit that does is an ordinary one...
    document.addEventListener('inertia:start', () => {
        restored = false;
    });
}

/** True once after a back or forward navigation, then false until the next one. */
export function shownFromHistory(): boolean {
    const was = restored;

    restored = false;

    return was;
}
