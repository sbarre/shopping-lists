// Mirrors the server's `ORDER BY lower(name)` so local inserts and renames land where a reload would put them...
export function byName(a: { name: string }, b: { name: string }): number {
    const left = a.name.toLowerCase();
    const right = b.name.toLowerCase();

    return left < right ? -1 : left > right ? 1 : 0;
}

export function toBuyFirst(a: { name: string; purchased: boolean }, b: { name: string; purchased: boolean }): number {
    return Number(a.purchased) - Number(b.purchased) || byName(a, b);
}
