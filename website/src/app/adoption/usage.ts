import "server-only";
import { neon } from "@neondatabase/serverless";
import { revalidateTag, unstable_cache } from "next/cache";
import * as blob from "./blob-usage";

export const utcDay = () => new Date().toISOString().slice(0, 10);
const summaryTag = "blyx-playground-activity";

type Usage = {
    active: number; observed: string; browsers: number; runs: number;
    examples: Record<string, number>; countries: [string, number][]; linkedin: number | null;
};

function database() {
    const url = process.env.BLYX_ACTIVITY_DATABASE_URL;
    return url ? neon(url, { fetchOptions: { cache: "no-store", signal: AbortSignal.timeout(6000) } }) : null;
}

export async function record(day: string, bucket: number, count: number, country: string, referral: blob.Referral, kind: string) {
    const sql = database();
    try {
        if (sql) await sql`SELECT blyx_usage.record_run(${day}, ${bucket}, ${count}, ${country}, ${referral}, ${kind})`;
        else await blob.record(day, bucket, Math.min(count, 255), country, referral, kind);
    } finally {
        revalidateTag(summaryTag, { expire: 0 });
    }
}

async function summarize(day: string): Promise<Usage> {
    const sql = database();
    if (!sql) return blob.summarize(day);
    const [row] = await sql`SELECT blyx_usage.summary() AS sample`;
    const sample = row.sample as Usage;
    return { ...sample, observed: new Date(sample.observed).toISOString() };
}

const activeSummary = unstable_cache(summarize, ["blyx-playground-sample-v2"], { revalidate: 15, tags: [summaryTag] });
// An empty window stays empty until the next write. Let the database sleep while
// visitors view the homepage, and check its health periodically even when idle.
const idleSummary = unstable_cache(async (day: string) => {
    const sample = await summarize(day);
    return sample.active === 0 ? sample : null;
}, ["blyx-playground-idle-v2"], { revalidate: 900, tags: [summaryTag] });

export async function usageSummary(day: string) {
    const idle = await idleSummary(day);
    const sample = idle ?? await activeSummary(day);
    // After a quiet period Next can hand back an old result during revalidation.
    if (Date.now() - Date.parse(sample.observed) > (idle ? 915000 : 45000)) return summarize(day);
    return sample;
}

export async function playgroundActivity() {
    const { active, observed } = await usageSummary(utcDay());
    return { active, observed };
}

// Only the visible map requests this snapshot. Bypass the homepage's idle cache:
// the worldwide total and country markers must describe the same 15-minute window.
export async function mapActivity() {
    const sql = database();
    if (!sql) {
        // The fallback stores country totals by day, without per-slot locations.
        const { active, observed, browsers, runs, countries } = await blob.summarize(utcDay());
        return { active, observed, browsers, runs, countries, activeCountries: null };
    }
    const [row] = await sql`
        WITH recent AS (
            SELECT DISTINCT ON (bucket) country
            FROM blyx_usage.daily_browser
            WHERE utc_day BETWEEN (statement_timestamp() AT TIME ZONE 'UTC')::date - 1
                              AND (statement_timestamp() AT TIME ZONE 'UTC')::date
              AND last_seen > statement_timestamp() - interval '15 minutes'
              AND last_seen <= statement_timestamp()
            ORDER BY bucket, last_seen DESC, utc_day DESC
        ), regions AS (
            SELECT country, count(*) AS n FROM recent
            WHERE country ~ '^[A-Z]{2}$'
            GROUP BY country HAVING count(*) >= 5
        )
        SELECT blyx_usage.summary() AS sample,
            (SELECT jsonb_agg(jsonb_build_array(country, n) ORDER BY n DESC, country)
               FROM regions) AS regions
    `;
    const { active, observed, browsers, runs, countries } = row.sample as Usage;
    return { active, observed: new Date(observed).toISOString(), browsers, runs, countries,
        activeCountries: (row.regions ?? []) as [string, number][] };
}
