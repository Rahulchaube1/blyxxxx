import { registries, languageReadings } from "@/lib/language-counters";
import { currentRelease, ecosystemDownloads } from "@/lib/ecosystem-downloads";
import { usageSummary, utcDay } from "@/app/adoption/usage";

export const dynamic = "force-dynamic";
export async function GET(request: Request) {
    if (new URL(request.url).searchParams.get("scope") === "language") {
        return Response.json(await languageReadings(), {headers: {"Cache-Control": "public, max-age=0, s-maxage=60, stale-while-revalidate=60"}});
    }
    const [registry, playground, archives, ecosystem] = await Promise.all([
        registries(), usageSummary(utcDay()).catch(() => null), currentRelease().catch(() => null), ecosystemDownloads(),
    ]);
    return Response.json({ registry, playground, archives, ecosystem }, { headers: {
        "Cache-Control": "public, max-age=0, must-revalidate",
        "Vercel-CDN-Cache-Control": "public, s-maxage=1, stale-while-revalidate=1",
    } });
}
