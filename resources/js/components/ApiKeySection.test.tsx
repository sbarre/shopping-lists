import { act, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vite-plus/test';

import ApiKeySection from './ApiKeySection';

function respondWith(response: Response) {
    const fetch = vi.fn(() => Promise.resolve(response));

    vi.stubGlobal('fetch', fetch);

    return fetch;
}

describe('ApiKeySection', () => {
    afterEach(() => {
        vi.unstubAllGlobals();
    });

    it('shows the API key and the MCP URL to connect an agent', async () => {
        respondWith(new Response(JSON.stringify({ api_key: 'abc123' })));

        render(<ApiKeySection />);

        expect(await screen.findByText('abc123')).toBeTruthy();
        expect(screen.getByText(`${window.location.origin}/api/mcp`)).toBeTruthy();
        expect(screen.getByRole('heading', { name: 'API key' })).toBeTruthy();
        expect(screen.getByText('MCP server URL')).toBeTruthy();
    });

    it('shows no key when /api/me fails', async () => {
        const fetch = respondWith(new Response(JSON.stringify({ api_key: 'abc123' }), { status: 401 }));

        render(<ApiKeySection />);
        await act(() => new Promise((resolve) => setTimeout(resolve, 0)));

        expect(fetch).toHaveBeenCalledWith('/api/me', expect.anything());
        expect(screen.queryByText('abc123')).toBeNull();
        expect(screen.getByRole('heading', { name: 'API key' })).toBeTruthy();
    });
});
