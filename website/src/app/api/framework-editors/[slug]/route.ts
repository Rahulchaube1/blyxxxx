import { frameworkEditors } from "@/lib/framework-editors";

const gallery = "https://marketplace.visualstudio.com/_apis/public/gallery/extensionquery";

async function marketplace(id: string): Promise<string | null> {
    const response = await fetch(gallery, {
        method: "POST", cache: "no-store", signal: AbortSignal.timeout(8000),
        headers: { Accept: "application/json;api-version=7.2-preview.1", "Content-Type": "application/json" },
        body: JSON.stringify({ filters: [{ criteria: [{ filterType: 7, value: id }], pageNumber: 1, pageSize: 1 }],
            assetTypes: [], flags: 513 }),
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
    return item.versions[0].version;
}

async function openVsx(id: string): Promise<string | null> {
    const [publisher, name] = id.split(".");
    const response = await fetch("https://open-vsx.org/api/" + publisher + "/" + name + "/latest",
        { cache: "no-store", signal: AbortSignal.timeout(8000) });
    if (response.status === 404) return null;
    if (!response.ok) throw new Error("Open VSX lookup failed");
    const item = await response.json();
    if ((item.namespace + "." + item.name).toLowerCase() !== id.toLowerCase() || typeof item.version !== "string") {
        throw new Error("Unexpected Open VSX extension");
    }
    return item.version;
}

export async function GET(_request: Request, { params }: { params: Promise<{ slug: string }> }) {
    const { slug } = await params;
    if (!Object.hasOwn(frameworkEditors, slug)) return Response.json({ error: "Unknown framework" }, { status: 404 });
    const { id } = frameworkEditors[slug];
    const [vs, ovsx] = await Promise.allSettled([marketplace(id), openVsx(id)]);
    const result = (value: PromiseSettledResult<string | null>) => value.status === "fulfilled"
        ? { available: true, version: value.value } : { available: false, version: null };
    const complete = vs.status === "fulfilled" && ovsx.status === "fulfilled";
    return Response.json({ id, checkedAt: new Date().toISOString(), marketplace: result(vs), openVsx: result(ovsx) },
        { headers: { "Cache-Control": complete ? "public, s-maxage=120" : "no-store" } });
}
