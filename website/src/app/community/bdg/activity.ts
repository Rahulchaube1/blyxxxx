"use client";

import { useEffect, useState } from "react";

type Regions = [string, number][];
export type Usage = {
    active: number;
    browsers: number;
    runs: number;
    observed: string;
    countries: Regions;
    activeCountries: Regions | null;
};
type Snapshot = { ecosystem: { total: number; observed: string }; playground: Omit<Usage, "activeCountries"> | null };

const count = (n: number) => Number.isSafeInteger(n) && n >= 0;
function eligible(rows: Regions) {
    return rows.filter(([code, n]) => /^[A-Z]{2}$/.test(code) && count(n) && n >= 5)
        .sort((a, b) => b[1] - a[1]);
}
function validate(sample: Usage) {
    if (!count(sample.active) || !count(sample.browsers) || !count(sample.runs) ||
        !Number.isFinite(Date.parse(sample.observed))) throw new Error("Invalid activity sample");
    return { ...sample, countries: eligible(sample.countries),
        activeCountries: sample.activeCountries === null ? null : eligible(sample.activeCountries) };
}

async function downloads(signal: AbortSignal) {
    const response = await fetch("/api/adoption", { signal });
    if (!response.ok) throw new Error();
    const data = await response.json() as Snapshot;
    if (!count(data.ecosystem?.total) || !Number.isFinite(Date.parse(data.ecosystem.observed))) throw new Error();
    return data;
}

async function mapSample(signal: AbortSignal) {
    const response = await fetch("/api/playground/activity?view=map", { signal, cache: "no-store" });
    if (!response.ok) throw new Error();
    return validate(await response.json());
}

// Poll the two sources independently. Registry delays must not block playground reports.
function useFeed<T>(read: (signal: AbortSignal) => Promise<T>, interval: number, enabled = true) {
    const [value, setValue] = useState<T>();
    const [offline, setOffline] = useState(false);
    useEffect(() => {
        if (!enabled) return;
        const controller = new AbortController();
        let loading = false;
        async function refresh() {
            if (loading || document.hidden) return;
            loading = true;
            try {
                const next = await read(AbortSignal.any([controller.signal, AbortSignal.timeout(12000)]));
                if (!controller.signal.aborted) {
                    setValue(next);
                    setOffline(false);
                }
            } catch {
                if (!controller.signal.aborted) setOffline(true);
            } finally {
                loading = false;
            }
        }
        refresh();
        const timer = setInterval(refresh, interval);
        document.addEventListener("visibilitychange", refresh);
        window.addEventListener("online", refresh);
        return () => {
            clearInterval(timer);
            controller.abort();
            document.removeEventListener("visibilitychange", refresh);
            window.removeEventListener("online", refresh);
        };
    }, [enabled, interval, read]);
    return { value, offline };
}

export function useActivity(live: boolean) {
    const summary = useFeed(downloads, 30000);
    const map = useFeed(mapSample, 15000, live);
    const previous = summary.value?.playground;
    const newer = map.value && (!previous || Date.parse(map.value.observed) >= Date.parse(previous.observed));
    const sample = live || newer ? map.value : previous;
    return { summary, map, sample };
}

export const asNumber = (n: number | undefined) => n == null ? "—" : n.toLocaleString("en-US");
export function time(stamp: string) {
    return new Date(stamp).toLocaleString("en-GB", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit", second: "2-digit", timeZone: "UTC" }) + " UTC";
}
