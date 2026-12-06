"use client";

import { useState } from "react";
import type { DirectoryEntry } from "@/lib/package-directory";
import { directoryFor, packageDirectories, type PackageCategory } from "@/lib/package-categories";
import { useHydrated } from "@/lib/useHydrated";
import { guideLink, nestRegistry, playLink } from "@/lib/site";

export default function PackageCatalog({ items, category }: { items: DirectoryEntry[]; category?: PackageCategory }) {
    const ready = useHydrated();
    const [query, setQuery] = useState("");
    const [group, setGroup] = useState("");
    const terms = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
    const groups = [...new Set(items.map((p) => p.group))];
    const matches = items.filter((p) => (!group || p.group === group) && terms.every((t) => p.search.includes(t)));
    const directory = category && directoryFor(category);
    const plural = directory?.title.toLowerCase() ?? "packages";
    const showResults = Boolean(category || terms.length || group);
    const sections = category
        ? groups.map((name) => ({ name, packages: matches.filter((p) => p.group === name) }))
        : packageDirectories.map((d) => ({ name: d.title, packages: matches.filter((p) => p.category === d.category) }));
    const firstLogos = new Set(sections.flatMap(section => section.packages).slice(0, 6).map(p => p.slug));
    return (
        <section aria-label={directory?.title ?? "Search the ecosystem"}>
            <div className="filters">
                <label>
                    Search {plural}
                    <input type="search" value={query} disabled={!ready} onChange={(e) => setQuery(e.target.value)} placeholder={directory?.placeholder ?? "Search by name, task, or function"} />
                </label>
                <label>
                    Task
                    <select value={group} disabled={!ready} onChange={(e) => setGroup(e.target.value)}>
                        <option value="">All tasks</option>
                        {groups.map((name) => <option key={name}>{name}</option>)}
                    </select>
                </label>
                <span role="status">{matches.length} {matches.length === 1 ? (category ?? "package") : plural}</span>
            </div>
            {showResults && sections.map(({ name, packages }) => {
                if (!packages.length) return null;
                return (
                    <section className="package-group" aria-label={name} key={name}>
                        <div className="section-head"><h2>{name}</h2></div>
                        <div className="grid package-grid">
                            {packages.map((p) => (
                                <article className={p.flightdeck ? "card flightdeck-workflow" : p.workbench ? "card workbench-package" : "card package-card"} key={p.slug}>
                                    <div className="package-heading">
                                        <span className="package-mark" aria-hidden="true">
                                            <span>{p.title.slice(0, 2).toUpperCase()}</span>
                                            <img className="package-logo" src={p.logo} width="72" height="72" alt="" loading={firstLogos.has(p.slug) ? "eager" : "lazy"}
                                                ref={img => { if (img?.complete && img.naturalWidth) img.dataset.ready = "true"; }}
                                                onLoad={event => { event.currentTarget.dataset.ready = "true"; }}
                                                onError={event => { event.currentTarget.hidden = true; }} />
                                        </span>
                                        <div><h3><a href={p.documentation}>{p.title}</a></h3>
                                            <small>{p.kind} · {p.version}</small></div>
                                    </div>
                                    <p>{p.description}</p>
                                    <div className="actions">
                                        <a href={p.documentation}>Install and use →</a>
                                        {p.workbench && <>
                                            <a href={nestRegistry + "/files/" + p.slug + "/" + p.version + ".zip"}>Download project {p.version}</a>
                                            {p.category === "library" && <a href={"/workbench/downloads/blyx-" + p.slug.replaceAll("_", "-") + "-" + p.downloadVersion + ".vsix"} download>Editor VSIX {p.downloadVersion}</a>}
                                        </>}
                                        {p.flightdeck ? <a href={nestRegistry + "/packages/" + p.slug + ".html"}>Install from Nest</a> : p.example ? <a href={playLink(p.example)}>Run example</a> : <a href={p.repository}>GitHub repository</a>}
                                        {p.category === "framework" && <a href={"/frameworks/editors#" + p.slug}>Install in editor</a>}
                                        {p.category === "framework" && !p.workbench && !p.flightdeck && <a href={guideLink(p.guide)}>Handbook</a>}
                                    </div>
                                </article>
                            ))}
                        </div>
                    </section>
                );
            })}
            {!matches.length && <p className="empty">No matching {plural}. <button onClick={() => { setQuery(""); setGroup(""); }}>Clear filters</button></p>}
        </section>
    );
}
