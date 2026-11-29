import { repository } from "@/lib/site";
import styles from "./metrics.module.css";

const dashboard = repository + "/blob/codex/github-traffic/README.md";
const dataUrl = "https://raw.githubusercontent.com/Rahulchaube1/blyxxxx/refs/heads/codex/github-traffic/index.json";
const featured = [["blyxxxx", "Blyx language"], ["blyx-direct", "Blyx Direct"], ["blyxtorch", "BlyxTorch"]] as const;
type Traffic = { count: number | null; uniques: number | null; observed_at: string | null; status: string };
type Snapshot = { fetched_at: string; repositories: Record<string, { views: Traffic; clones: Traffic }> };

async function snapshot(): Promise<Snapshot | null> {
    try {
        const response = await fetch(dataUrl, { next: { revalidate: 600 }, signal: AbortSignal.timeout(5000) });
        if (!response.ok) return null;
        const data = await response.json();
        if (data?.schema_version !== 1 || data.owner !== "Rahulchaube1" || data.window_days !== 14 ||
            !data.repositories || typeof data.repositories !== "object" || Array.isArray(data.repositories) ||
            !Number.isFinite(Date.parse(data.fetched_at))) return null;
        return data;
    } catch {
        return null;
    }
}

function value(metric: Traffic | undefined, key: "count" | "uniques") {
    const count = metric?.[key];
    if (typeof count !== "number" || !Number.isSafeInteger(count) || count < 0) return "Unavailable";
    return <>{count.toLocaleString("en-US")}{metric?.status === "stale" && metric.observed_at &&
        <small className={styles.sourceTime}>as of {metric.observed_at.slice(0, 10)} UTC</small>}</>;
}

export default async function GitHubTraffic() {
    const data = await snapshot();
    return <section className="block" id="github-traffic">
        <h2>GitHub repository traffic</h2>
        <p>GitHub reports page views and full clones over the past 14 days. Automated builds can clone repositories, and one person can visit several projects.</p>
        {data ? <div className={styles.table}><table>
            <caption className={styles.trafficCaption}>Snapshot from <time dateTime={data.fetched_at}>{data.fetched_at.slice(0, 16).replace("T", " ")} UTC</time></caption>
            <thead><tr><th scope="col">Repository</th><th scope="col">Page views</th><th scope="col">Unique visitors</th><th scope="col">Full clones</th><th scope="col">Unique cloners</th></tr></thead>
            <tbody>{featured.map(([slug, name]) => {
                const row = data.repositories[slug];
                return <tr key={slug}><th scope="row"><a href={dashboard + "#" + slug}>{name}</a></th>
                    <td>{value(row?.views, "count")}</td><td>{value(row?.views, "uniques")}</td>
                    <td>{value(row?.clones, "count")}</td><td>{value(row?.clones, "uniques")}</td></tr>;
            })}</tbody>
        </table></div> : <p>The latest snapshot could not be loaded here.</p>}
        <p><a href={dashboard}>See traffic for all public Blyx repositories</a> · <a href={dataUrl}>Download the data</a></p>
    </section>;
}
