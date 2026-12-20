import { describe, expect, it } from 'vite-plus/test';

import { shownFromHistory } from './historyRestore';

describe('shownFromHistory', () => {
    it('is false on an ordinary visit', () => {
        expect(shownFromHistory()).toBe(false);
    });

    it('is true once after going back or forward', () => {
        window.dispatchEvent(new PopStateEvent('popstate'));

        expect(shownFromHistory()).toBe(true);
        expect(shownFromHistory()).toBe(false);
    });

    it('is false again once an ordinary visit starts after going back', () => {
        // Back from one list to another, then the ‹ link home: Home's visit is an ordinary one...
        window.dispatchEvent(new PopStateEvent('popstate'));
        document.dispatchEvent(new CustomEvent('inertia:start'));

        expect(shownFromHistory()).toBe(false);
    });
});
