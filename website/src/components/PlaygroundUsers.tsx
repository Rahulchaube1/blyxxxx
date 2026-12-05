"use client";

import { useEffect, useState } from "react";
import styles from "../app/adoption/metrics.module.css";

export type PlaygroundSample = { active: number; observed: string };

export default function PlaygroundUsers({ initial, compact }: { initial: PlaygroundSample | null; compact: boolean }) {
    const [sample, setSample] = useState(initial);
    useEffect(() => {
        const lifetime = new AbortController();
        let busy = false;
        async function refresh() {
            if (document.hidden || busy) return;
            busy = true;
            try {
                const response = await fetch("/api/playground/activity", {
                    cache: "no-store", signal: AbortSignal.any([lifetime.signal, AbortSignal.timeout(10000)]),
                });
                if (!response.ok) throw new Error("Activity feed unavailable");
                const next = await response.json();
                if (!Number.isSafeInteger(next.active) || next.active < 0 || !Number.isFinite(Date.parse(next.observed)))
                    throw new Error("Invalid activity sample");
                if (!lifetime.signal.aborted) setSample(next);
            } catch {
                if (!lifetime.signal.aborted) setSample(null);
            } finally { busy = false; }
        }
        void refresh();
        const timer = window.setInterval(refresh, 15000);
        document.addEventListener("visibilitychange", refresh);
        window.addEventListener("online", refresh);
        return () => {
            lifetime.abort();
            window.clearInterval(timer);
            document.removeEventListener("visibilitychange", refresh);
            window.removeEventListener("online", refresh);
        };
    }, []);

    const Heading = compact ? "h3" : "h2";
    return <section id="live-users" className={styles.ecosystem} aria-labelledby="live-users-title">
        <div>
            <Heading id="live-users-title">Live playground users</Heading>
            <strong className={styles.total} aria-live="polite" aria-atomic="true">{sample ? sample.active.toLocaleString("en-US") : "—"}</strong>
            <p>Active browsers in the last 15 minutes</p>
        </div>
        <div>
            <p>Each opted-in browser counts once when someone successfully runs Blyx in the playground. Offline CLI and editor use is outside this count.</p>
            <p className={styles.sampleTime}>{sample ? <>Measured <time dateTime={sample.observed}>{new Date(sample.observed).toISOString().slice(0, 19).replace("T", " ")} UTC</time>. </> : "Live count temporarily unavailable. "}Checks every 15 seconds.</p>
            <a href="/adoption#method">How usage is counted →</a>
        </div>
    </section>;
}
