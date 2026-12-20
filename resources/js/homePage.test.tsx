import { render } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import { shownFromHistory } from './historyRestore';
import Home from './pages/Home';

const { reload } = vi.hoisted(() => ({ reload: vi.fn() }));

vi.mock('@inertiajs/react', () => ({
    Link: ({ href, children, ...rest }: { href: string; children: React.ReactNode }) => (
        <a href={href} {...rest}>
            {children}
        </a>
    ),
    router: { reload },
}));

function renderHome() {
    render(<Home name="Groceries" lists={[{ id: 1, name: 'Weekly', shared: true, items_count: 3 }]} recipes={[]} />);
}

describe('Home page', () => {
    beforeEach(() => {
        reload.mockClear();
        shownFromHistory();
    });

    it('reloads its data quietly when reached by going back or forward', () => {
        window.dispatchEvent(new PopStateEvent('popstate'));
        renderHome();

        expect(reload).toHaveBeenCalledOnce();
        expect(reload).toHaveBeenCalledWith({ showProgress: false });
    });

    it('does not reload on an ordinary visit', () => {
        renderHome();

        expect(reload).not.toHaveBeenCalled();
    });
});
