"use client";
import { useEffect, useState } from "react";
import styles from "@/app/adoption/metrics.module.css";
import type { LanguageCounts } from "@/lib/language-counters";

const channels = [
    ["marketplace", "VS Marketplace installs", "https://marketplace.visualstudio.com/items?itemName=RahulChaube.blyx-language"],
    ["openVsx", "Open VSX downloads", "https://open-vsx.org/extension/RahulChaube/blyx-language"],
    ["cargo", "Compiler crate downloads", "https://crates.io/crates/blyxc"],
] as const;
function latest(a: LanguageCounts["cargo"], b: LanguageCounts["cargo"]) {
    return b && (!a || Date.parse(b.observed) >= Date.parse(a.observed)) ? b : a;
}

export default function LanguageActivity({ initial }: { initial: LanguageCounts }) {
    const [counts, setCounts] = useState(initial);
    useEffect(() => {
        const controller = new AbortController();
        let busy = false;
        async function refresh() {
            if (document.hidden || busy) return;
            busy = true;
            try {
                const r = await fetch("/api/adoption?scope=language", { signal: AbortSignal.any([controller.signal, AbortSignal.timeout(10000)]) });
                if (!r.ok) return;
                const next: LanguageCounts = await r.json();
                if (!controller.signal.aborted) setCounts(previous => ({
                    marketplace: latest(previous.marketplace, next.marketplace),
                    openVsx: latest(previous.openVsx, next.openVsx),
                    cargo: latest(previous.cargo, next.cargo),
                }));
            } catch { /* Keep the last dated public reading when a registry is unavailable. */ }
            finally { busy = false; }
        }
        const interval = setInterval(refresh, 60000);
        document.addEventListener("visibilitychange", refresh);
        return () => { controller.abort(); clearInterval(interval); document.removeEventListener("visibilitychange", refresh); };
    }, []);
    return <section className="block" aria-labelledby="language-activity">
        <div className="section-head"><h2 id="language-activity">Language downloads and installs</h2><a href="/adoption#breakdown">All channels and counting method →</a></div>
        <dl className={styles.metrics}>{channels.map(([key, label, href]) => {
            const reading = counts[key];
            return <div key={key}><dt><a href={href}>{label}</a>
                <small className={styles.sourceTime}>{key === "cargo" ? "blyxc · all versions" : "Blyx Language editor"}{reading && <> · Checked <time dateTime={reading.observed}>{reading.observed.slice(0,16).replace("T", " ")} UTC</time></>}</small></dt>
                <dd>{reading ? reading.value.toLocaleString("en-US") : "See registry"}</dd></div>;
        })}</dl>
        <p className="subtle">Each registry counts independently. Reinstalls and automated downloads can count again. The number of individual developers is unknown.</p>
    </section>;
}
