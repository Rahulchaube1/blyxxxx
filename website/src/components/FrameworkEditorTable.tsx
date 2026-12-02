"use client";

import { useEffect, useState } from "react";
import type { FrameworkEditor, StoreListing } from "@/lib/framework-editors";

type Row = FrameworkEditor & { slug: string; title: string };
type StoreVersion = { available: boolean; version: string | null; integrity: "verified" | "different" | "unavailable" | null };
type LiveVersions = { checkedAt: string; marketplace: StoreVersion; openVsx: StoreVersion };

function Listing({ snapshot, live, url }: { snapshot: StoreListing; live?: StoreVersion; url: string }) {
    if (live && !live.available) return <span>Temporarily unavailable</span>;
    const version = live ? live.version : snapshot.version;
    if (!version) return <span>{live ? "No public listing" : "Pending"}</span>;
    const proof = live ? live.integrity : (snapshot.verified ? "verified" : null);
    const notes = { verified: " (verified)", different: " (checksum differs)", unavailable: " (download unavailable)" };
    return <a href={snapshot.url ?? url}>{version}{proof && notes[proof]}</a>;
}

function EditorRow({ row, ready }: { row: Row; ready: boolean }) {
    const [busy, setBusy] = useState(false);
    const [result, setResult] = useState<LiveVersions>();
    const [failed, setFailed] = useState(false);
    async function check() {
        setBusy(true);
        setFailed(false);
        try {
            const response = await fetch("/api/framework-editors/" + row.slug);
            if (!response.ok) throw new Error();
            setResult(await response.json());
        } catch {
            setFailed(true);
        } finally {
            setBusy(false);
        }
    }
    return <tr id={row.slug}><th scope="row">
        <a href={"https://nest.blyx-lang.space/packages/" + row.slug + ".html"}>{row.title}</a>
        <div><button type="button" disabled={!ready || busy} onClick={check}>{busy ? "Checking…" : "Check stores now"}</button></div>
        <div aria-live="polite">
            {failed && <p>Couldn’t retrieve store versions. Please try again.</p>}
            {result && !failed && <small>Checked {new Date(result.checkedAt).toLocaleTimeString()}</small>}
        </div></th>
        <td><a href={row.vsix}>Download {row.version}</a><details><summary>SHA-256</summary>
            <code style={{ overflowWrap: "anywhere" }}>{row.sha256}</code></details></td>
        <td><Listing snapshot={row.marketplace} live={result?.marketplace} url={"https://marketplace.visualstudio.com/items?itemName=" + row.id} /></td>
        <td><Listing snapshot={row.openVsx} live={result?.openVsx} url={"https://open-vsx.org/extension/" + row.id.replace(".", "/")} /></td>
    </tr>;
}

export default function FrameworkEditorTable({ rows }: { rows: Row[] }) {
    const [search, setSearch] = useState("");
    const [ready, setReady] = useState(false);
    useEffect(() => setReady(true), []);
    const words = search.toLowerCase().trim().split(/\s+/).filter(Boolean);
    const shown = rows.filter((row) => words.every((word) => (row.title + " " + row.slug + " " + row.id).toLowerCase().includes(word)));
    return <section aria-label="Framework editor downloads">
        <div className="filters"><label>Find an editor
            <input type="search" disabled={!ready} value={search} onChange={(event) => setSearch(event.target.value)} placeholder="Framework name or extension ID" />
        </label><span role="status">{shown.length} {shown.length === 1 ? "editor" : "editors"}</span></div>
        <div className="table-box"><table><thead><tr><th scope="col">Framework</th><th scope="col">Verified VSIX</th>
            <th scope="col">VS Marketplace</th><th scope="col">Open VSX</th></tr></thead>
            <tbody>{shown.map((row) => <EditorRow key={row.slug} row={row} ready={ready} />)}</tbody></table></div>
        {!shown.length && <p>No editors match this search. <button onClick={() => setSearch("")}>Clear search</button></p>}
    </section>;
}
