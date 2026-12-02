import { createHash } from "node:crypto";
import { frameworkEditors, type FrameworkEditor } from "@/lib/framework-editors";

const gallery = "https://marketplace.visualstudio.com/_apis/public/gallery/extensionquery";
const fileHosts = new Set(["rahulchaube.gallerycdn.vsassets.io", "open-vsx.org", "openvsx.eclipsecontent.org"]);
type Published = { version: string; download?: string } | null;

async function marketplace(id: string): Promise<Published> {
    const response = await fetch(gallery, {
        method: "POST", cache: "no-store", signal: AbortSignal.timeout(8000),
        headers: { Accept: "application/json;api-version=7.2-preview.1", "Content-Type": "application/json" },
        body: JSON.stringify({ filters: [{ criteria: [{ filterType: 7, value: id }], pageNumber: 1, pageSize: 1 }],
            assetTypes: [], flags: 641 }),
    });
    if (!response.ok) throw new Error("Marketplace lookup failed");
    const data = await response.json();
    const rows = data.results?.[0]?.extensions;
    if (!Array.isArray(rows)) throw new Error("Invalid Marketplace response");
    if (!rows.length) return null;
    const item = rows[0];
    const actualId = item.publisher?.publisherName + "." + item.extensionName;
    if (actualId.toLowerCase() !== id.toLowerCase() || typeof item.versions?.[0]?.version !== "string") {
        throw new Error("Unexpected Marketplace extension");
    }
    const latest = item.versions[0];
    return { version: latest.version, download: latest.assetUri && latest.assetUri + "/Microsoft.VisualStudio.Services.VSIXPackage" };
}

async function openVsx(id: string): Promise<Published> {
    const [publisher, name] = id.split(".");
    const response = await fetch("https://open-vsx.org/api/" + publisher + "/" + name + "/latest",
        { cache: "no-store", signal: AbortSignal.timeout(8000) });
    if (response.status === 404) return null;
    if (!response.ok) throw new Error("Open VSX lookup failed");
    const item = await response.json();
    if ((item.namespace + "." + item.name).toLowerCase() !== id.toLowerCase() || typeof item.version !== "string") {
        throw new Error("Unexpected Open VSX extension");
    }
    return { version: item.version, download: item.files?.download };
}

async function integrity(url: string | undefined, release: FrameworkEditor) {
    if (!url) return "unavailable";
    const signal = AbortSignal.timeout(10000);
    try {
        let target = new URL(url);
        for (let hop = 0; hop < 3; hop++) {
            if (target.protocol !== "https:" || target.username || target.password || target.port || !fileHosts.has(target.hostname)) return "unavailable";
            const file = await fetch(target, { cache: "no-store", redirect: "manual", credentials: "omit", signal });
            const location = file.headers.get("location");
            if (file.status >= 300 && file.status < 400 && location) {
                await file.body?.cancel();
                target = new URL(location, target);
                continue;
            }
            if (!file.ok || !file.body) return "unavailable";
            const reader = file.body.getReader();
            const hash = createHash("sha256");
            let bytes = 0;
            while (true) {
                const { value, done } = await reader.read();
                if (done) break;
                bytes += value.byteLength;
                if (bytes > release.bytes) {
                    await reader.cancel();
                    return "different";
                }
                hash.update(value);
            }
            return bytes === release.bytes && hash.digest("hex") === release.sha256 ? "verified" : "different";
        }
    } catch {
        return "unavailable";
    }
    return "unavailable";
}

async function lookup(provider: (id: string) => Promise<Published>, release: FrameworkEditor) {
    try {
        const result = await provider(release.id);
        return { available: true, version: result?.version ?? null,
            integrity: result?.version === release.version ? await integrity(result.download, release) : null };
    } catch {
        return { available: false, version: null, integrity: null };
    }
}

export async function GET(_request: Request, { params }: { params: Promise<{ slug: string }> }) {
    const { slug } = await params;
    if (!Object.hasOwn(frameworkEditors, slug)) return Response.json({ error: "Unknown framework" }, { status: 404 });
    const release = frameworkEditors[slug];
    const [vs, ovsx] = await Promise.all([lookup(marketplace, release), lookup(openVsx, release)]);
    const complete = [vs, ovsx].every((s) => s.available && (!s.integrity || s.integrity === "verified"));
    return Response.json({ id: release.id, checkedAt: new Date().toISOString(), marketplace: vs, openVsx: ovsx },
        { headers: { "Cache-Control": complete ? "public, s-maxage=120" : "no-store" } });
}
