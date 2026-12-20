import { useEffect, useRef } from 'react';

/**
 * Calls `poll` at once and then every `intervalMs`, but only while the page is
 * visible and `enabled`; becoming visible again polls at once.
 */
export function usePollWhileVisible(poll: () => void, intervalMs: number, enabled = true): void {
    const latest = useRef(poll);

    useEffect(() => {
        latest.current = poll;
    });

    useEffect(() => {
        if (!enabled) {
            return;
        }

        let timer: ReturnType<typeof setInterval> | null = null;
        const stop = () => {
            if (timer !== null) {
                clearInterval(timer);
                timer = null;
            }
        };
        const start = () => {
            stop();
            latest.current();
            timer = setInterval(() => latest.current(), intervalMs);
        };
        const onVisibilityChange = () => (document.visibilityState === 'visible' ? start() : stop());

        if (document.visibilityState === 'visible') {
            start();
        }

        document.addEventListener('visibilitychange', onVisibilityChange);

        return () => {
            stop();
            document.removeEventListener('visibilitychange', onVisibilityChange);
        };
    }, [intervalMs, enabled]);
}
