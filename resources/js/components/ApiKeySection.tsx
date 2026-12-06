import { useEffect, useState } from 'react';

const block = 'block border-2 border-ink bg-paper p-3 font-mono break-all select-all';

export default function ApiKeySection() {
    const [apiKey, setApiKey] = useState<string | null>(null);
    const mcpUrl = `${window.location.origin}/api/mcp`;

    useEffect(() => {
        void fetch('/api/me', { headers: { Accept: 'application/json' } })
            .then((response) => (response.ok ? response.json() : null))
            .then((me: { api_key: string } | null) => setApiKey(me?.api_key ?? null));
    }, []);

    return (
        <section className="card space-y-4 p-6">
            <h2 className="text-xl">API key</h2>
            <p className="text-sm text-bark">
                Call the API as yourself by sending <code className="font-mono">Authorization: Bearer &lt;key&gt;</code>
                . Keep it secret: it works like your password.
            </p>
            {apiKey && <code className={block}>{apiKey}</code>}
            <h3 className="text-base">MCP server URL</h3>
            <p className="text-sm text-bark">Connect an agent here, sending the same key, to manage your lists.</p>
            <code className={block}>{mcpUrl}</code>
        </section>
    );
}
