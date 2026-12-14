"use client";
import { useEffect, useState } from "react";
import { pldbEntry, rankRefreshSeconds } from "@/lib/pldb.mjs";
import type { PldbReading } from "@/lib/pldb-ranking";
import styles from "./PldbNotice.module.css";

export default function PldbNotice({ initial }: { initial: PldbReading | null }) {
    const [reading, setReading] = useState(initial);
    useEffect(() => {
        const controller = new AbortController();
        const interval = rankRefreshSeconds * 1000;
        let lastAttempt = initial ? Date.parse(initial.checkedAt) : 0;
        async function refresh() {
            const now = Date.now();
            if (document.hidden || now - lastAttempt < interval) return;
            lastAttempt = now;
            try {
                const response = await fetch("/api/pldb-ranking", {
                    cache: "no-store", signal: AbortSignal.any([controller.signal, AbortSignal.timeout(10000)]),
                });
                if (!response.ok) return;
                const next: PldbReading = await response.json();
                if (!controller.signal.aborted && Number.isSafeInteger(next?.rank) && next.rank > 0 && Number.isFinite(Date.parse(next.checkedAt))) {
                    setReading(previous => previous && previous.checkedAt > next.checkedAt ? previous : next);
                }
            } catch { /* The last verified reading keeps its original timestamp. */ }
        }
        void refresh();
        const timer = setInterval(refresh, interval);
        document.addEventListener("visibilitychange", refresh);
        return () => {
            controller.abort();
            clearInterval(timer);
            document.removeEventListener("visibilitychange", refresh);
        };
    }, [initial]);

    return <aside className={styles.reading} aria-labelledby="pldb-heading">
            <h3 id="pldb-heading"><a href={pldbEntry}>PLDB rank</a></h3>
            {reading ? <>
                <strong className={styles.rank}>#{reading.rank.toLocaleString("en-US")}</strong>
                <small>Last verified <time dateTime={reading.checkedAt}>{reading.checkedAt.slice(0,16).replace("T", " ")} UTC</time></small>
            </> : <p>Rank temporarily unavailable.</p>}
            <small>Checks every 15 minutes while this page is open.</small>
            <a href="https://pldb.io/pages/the-rankings-algorithm.html">How PLDB ranks languages →</a>
    </aside>;
}
