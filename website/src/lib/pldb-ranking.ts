import "server-only";
import { unstable_cache } from "next/cache";
import { parseBlyxRank, pldbEntry, rankRefreshSeconds } from "./pldb.mjs";

export type PldbReading = { rank: number; checkedAt: string };

const readSource = unstable_cache(async (): Promise<PldbReading> => {
    const response = await fetch(pldbEntry, {
        cache: "no-store",
        headers: { Accept: "text/html" },
        signal: AbortSignal.timeout(4500),
    });
    if (!response.ok) throw new Error("PLDB did not return the Blyx entry");
    const rank = parseBlyxRank(await response.text());
    if (rank === null) throw new Error("The Blyx entry has no readable rank");
    return { rank, checkedAt: new Date().toISOString() };
}, ["blyx-pldb-ranking-v1"], { revalidate: rankRefreshSeconds });

export async function readPldbRanking(): Promise<PldbReading | null> {
    // A failed fetch must never become a fresh dated measurement.
    try { return await readSource(); }
    catch { return null; }
}
