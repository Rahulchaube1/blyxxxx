import { readPldbRanking } from "@/lib/pldb-ranking";

export async function GET() {
    const reading = await readPldbRanking();
    return Response.json(reading, {
        status: reading ? 200 : 503,
        headers: { "Cache-Control": "no-store" },
    });
}
