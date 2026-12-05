import { playgroundActivity } from "@/app/adoption/usage";

export const dynamic = "force-dynamic";

export async function GET() {
    const headers = {
        "Access-Control-Allow-Origin": "*",
        "Cache-Control": "public, max-age=0, must-revalidate",
        "Vercel-CDN-Cache-Control": "public, s-maxage=5, must-revalidate",
    };
    try {
        return Response.json(await playgroundActivity(), { headers });
    } catch {
        return Response.json({ active: null, observed: null }, {
            status: 503, headers: { "Access-Control-Allow-Origin": "*", "Cache-Control": "no-store" },
        });
    }
}
