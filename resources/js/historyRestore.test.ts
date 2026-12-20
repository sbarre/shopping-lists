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
});
