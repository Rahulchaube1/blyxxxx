// Fragments stay in the browser. Keep the encoded size bounded before decoding.
const prefix = "#code=v1.";
export const maxProgramBytes = 12 * 1024;

export function sharedProgram(hash: string): string | undefined {
    if (!hash.startsWith("#code=")) return undefined;
    if (!hash.startsWith(prefix)) throw new Error("This program link uses an unknown format.");
    const payload = hash.slice(prefix.length);
    if (payload.length > Math.ceil(maxProgramBytes * 4 / 3))
        throw new Error("This program link exceeds the 12 KiB limit.");
    if (!/^[a-zA-Z0-9_-]*$/.test(payload) || payload.length % 4 === 1)
        throw new Error("This program link is incomplete or damaged.");
    try {
        const bytes = Uint8Array.from(atob(payload.replace(/-/g, "+").replace(/_/g, "/")), c => c.charCodeAt(0));
        return new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(bytes);
    } catch {
        throw new Error("This program link is incomplete or damaged.");
    }
}

export function programLink(origin: string, example: string, source: string, original: string): string {
    const url = new URL("/play", origin);
    url.searchParams.set("example", example);
    if (source === original) return url.href;
    if (source.length > maxProgramBytes) throw new Error("A share link can hold up to 12 KiB of Blyx source.");
    const bytes = new TextEncoder().encode(source);
    if (bytes.length > maxProgramBytes) throw new Error("A share link can hold up to 12 KiB of Blyx source.");
    const encoded = btoa(String.fromCharCode(...bytes)).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
    url.hash = prefix + encoded;
    return url.href;
}
