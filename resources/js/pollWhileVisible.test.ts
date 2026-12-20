import { renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import { usePollWhileVisible } from './pollWhileVisible';

let visibility: DocumentVisibilityState = 'visible';

function setVisibility(state: DocumentVisibilityState) {
    visibility = state;
    document.dispatchEvent(new Event('visibilitychange'));
}

describe('usePollWhileVisible', () => {
    beforeEach(() => {
        vi.useFakeTimers();
        visibility = 'visible';
        Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => visibility });
    });

    afterEach(() => {
        vi.useRealTimers();
    });

    it('polls at once, then every interval while visible', () => {
        const poll = vi.fn();

        renderHook(() => usePollWhileVisible(poll, 15000));
        expect(poll).toHaveBeenCalledTimes(1);

        vi.advanceTimersByTime(30000);
        expect(poll).toHaveBeenCalledTimes(3);
    });

    it('stops while hidden and polls at once on becoming visible again', () => {
        const poll = vi.fn();

        renderHook(() => usePollWhileVisible(poll, 15000));
        setVisibility('hidden');
        vi.advanceTimersByTime(60000);
        expect(poll).toHaveBeenCalledTimes(1);

        setVisibility('visible');
        expect(poll).toHaveBeenCalledTimes(2);

        vi.advanceTimersByTime(15000);
        expect(poll).toHaveBeenCalledTimes(3);
    });

    it('does not poll while disabled, and polls at once when enabled', () => {
        const poll = vi.fn();
        const { rerender } = renderHook(({ enabled }) => usePollWhileVisible(poll, 15000, enabled), {
            initialProps: { enabled: false },
        });

        vi.advanceTimersByTime(30000);
        expect(poll).not.toHaveBeenCalled();

        rerender({ enabled: true });
        expect(poll).toHaveBeenCalledTimes(1);
    });

    it('stops on unmount', () => {
        const poll = vi.fn();
        const { unmount } = renderHook(() => usePollWhileVisible(poll, 15000));

        unmount();
        vi.advanceTimersByTime(30000);
        expect(poll).toHaveBeenCalledTimes(1);
    });

    it('uses the latest callback without restarting the timer', () => {
        const first = vi.fn();
        const second = vi.fn();
        const { rerender } = renderHook(({ poll }) => usePollWhileVisible(poll, 15000), {
            initialProps: { poll: first },
        });

        vi.advanceTimersByTime(10000);
        rerender({ poll: second });
        vi.advanceTimersByTime(5000);

        expect(first).toHaveBeenCalledTimes(1);
        expect(second).toHaveBeenCalledTimes(1);
    });
});
