export async function api(path: string, method: string, body: unknown): Promise<Response> {
    return fetch(path, {
        method,
        headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
        body: JSON.stringify(body),
    });
}

export async function errorMessage(response: Response, fallback: string): Promise<string> {
    try {
        const body = await response.json();
        const errors = body.errors as Record<string, string[]> | undefined;
        const first = errors && Object.values(errors)[0];

        return (first && first[0]) || body.message || fallback;
    } catch {
        return fallback;
    }
}
