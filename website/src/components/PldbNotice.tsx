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

    return <section id="news" className={"block " + styles.notice} aria-labelledby="news-title">
        <div>
            <h2 id="news-title">Blyx news</h2>
            <p>The Programming Language DataBase (PLDB) lists Blyx as an open-source language created by Rahul Chaube (born 2006, Nepal) — the first creator from Nepal indexed in PLDB and currently the youngest creator by recorded birth year on PLDB.</p>
            <div className="actions">
                <a href={pldbEntry}>View the Blyx entry on PLDB →</a>
                <a href="https://pldb.io/lists/creators.html#q=Rahul%20Chaube">PLDB creators list</a>
                <a href="https://rosettacode.org/wiki/Category:Blyx">Rosetta Code</a>
                <a href="https://pldb.io/pages/the-rankings-algorithm.html">How PLDB ranks languages</a>
            </div>
        </div>
        <div className={styles.reading}>
            <h3>PLDB rank</h3>
            {reading ? <>
                <strong className={styles.rank}>#{reading.rank.toLocaleString("en-US")}</strong>
                <small>Last verified <time dateTime={reading.checkedAt}>{reading.checkedAt.slice(0,16).replace("T", " ")} UTC</time></small>
            </> : <p>Rank temporarily unavailable.</p>}
            <small>Checks PLDB every 15 minutes while this page is open.</small>
        </div>
    </section>;
}
