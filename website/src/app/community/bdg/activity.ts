"use client";
import { useState, useEffect } from "react";

export type Usage = {
    active: number;
    runs: number;
    observed: string;
    countries: [string, number][];
};
type Snapshot = { ecosystem: { total: number; observed: string }; playground: Usage | null };

export function useActivity() {
    const [data, setData] = useState<Snapshot>();
    const [offline, setOffline] = useState(false);
    useEffect(() => {
        const controller = new AbortController();
        let loading = false;
        async function refresh() {
            if (loading || document.hidden) return;
            loading = true;
            try {
                const res = await fetch("/api/adoption", { signal: AbortSignal.any([controller.signal, AbortSignal.timeout(15000)]) });
                if (!res.ok) throw new Error();
                const { ecosystem, playground } = await res.json() as Snapshot;
                if (!Number.isSafeInteger(ecosystem?.total) || !Number.isFinite(Date.parse(ecosystem.observed)))
                    throw new Error();
                if (playground) {
                    playground.countries = playground.countries.filter(([code, n]) => /^[A-Z]{2}$/.test(code) && n >= 5)
                        .sort((a, b) => b[1] - a[1]);
                }
                if (!controller.signal.aborted) {
                    setData({ ecosystem, playground });
                    setOffline(false);
                }
            } catch {
                if (!controller.signal.aborted) setOffline(true);
            } finally {
                loading = false;
            }
        }
        refresh();
        const interval = setInterval(refresh, 30000);
        document.addEventListener("visibilitychange", refresh);
        return () => {
            clearInterval(interval);
            controller.abort();
            document.removeEventListener("visibilitychange", refresh);
        };
    }, []);
    return { data, offline };
}

export const asNumber = (n: number | undefined) => n == null ? "—" : n.toLocaleString("en-US");
export function time(stamp: string) {
    return new Date(stamp).toLocaleString("en-GB", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit", timeZone: "UTC" }) + " UTC";
}
