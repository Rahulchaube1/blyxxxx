"use client";

import { useState } from "react";
import { ArrowRight, LineChart, Check, ChevronLeft, ChevronRight, Download, Globe2, Link2, MapPin, Search, Users, X } from "lucide-react";
import { chapters, findChapter, regions, type Chapter, type Region } from "./chapters";
import { World, countryName } from "./world";
import { Join } from "./join";
import { useActivity, time, asNumber } from "./activity";
import { website } from "@/lib/site";

function Invite({ group }: { group: Chapter }) {
    const [state, setState] = useState<"idle" | "copied" | "manual">("idle");
    const link = website + "/community/bdg?group=" + group.slug;
    async function copy() {
        try {
            await navigator.clipboard.writeText(link);
            setState("copied");
            window.setTimeout(() => setState("idle"), 3000);
        } catch { setState("manual"); }
    }
    if (state === "manual") return <input readOnly autoFocus value={link} aria-label="Invitation link" onFocus={e => e.target.select()} />;
    return <button type="button" className="bdg-invite" onClick={copy} title="Copy group invitation link"
        aria-label={(state === "copied" ? "Copied invitation to BDG " : "Invite someone to BDG ") + group.name} aria-live="polite">
        {state === "copied" ? <><Check size={16}/> Copied</> : <><Link2 size={16}/> Invite</>}
    </button>;
}

function ChapterView({ group, join, featured = false }: { group: Chapter; join: () => void; featured?: boolean }) {
    const Location = group.coords ? MapPin : Globe2;
    const Title = featured ? "h2" : "h3";
    return <>
        <div className="bdg-id">
            <img width={featured ? 118 : 90} height={featured ? 118 : 90} src={"/bdg/" + group.slug + ".webp"}
                loading={featured ? "eager" : "lazy"} alt={"Blyx penguin with " + group.icon}/>
            <div>
                <Title>BDG {group.name}</Title>
                <p><Location size={14} aria-hidden/>{group.location}</p>
            </div>
        </div>
        <p className="bdg-project">{group.description}</p>
        <div className="bdg-actions">
            <button type="button" className="button" onClick={join} aria-label={"Join group · BDG " + group.name}>Join group <ArrowRight size={16} aria-hidden/></button>
            <Invite key={group.slug} group={group} />
        </div>
    </>;
}

const normalize = (s: string) => s.trim().toLowerCase().replace(/[\s-]+/g, " ");

export default function Directory({ initial }: { initial: string }) {
    const [slug, setSlug] = useState(initial);
    const [joining, setJoining] = useState<Chapter>();
    const [minimized, setMinimized] = useState(false);
    function join(group: Chapter) {
        setJoining(open => open ?? group);
        setMinimized(false);
    }
    const [region, setRegion] = useState<Region>("All groups");
    const [query, setQuery] = useState("");
    const [activity, setActivity] = useState(false);
    const { data, offline } = useActivity();
    const sample = data?.playground;
    const matches = chapters.filter(g => {
        const location = ["BDG " + g.name, g.location, g.aliases, g.area, g.icon].join(" ");
        return normalize(location).includes(normalize(query)) && (region === "All groups" || g.area === region);
    });
    const current = matches.find(g => g.slug === slug) ?? matches[0];
    const index = matches.indexOf(current);
    const step = (n: number) => setSlug(matches[(index + n + matches.length) % matches.length].slug);
    function clear() { setQuery(""); setRegion("All groups"); setActivity(false); }
    const status = offline ? "Refresh failed" : !data ? "Checking activity…" : !sample ? "Playground unavailable" : "Activity feed";
    return <>
        <div className="bdg-stage">
            <section className="bdg-atlas" aria-label="Explore the world map">
                <div className="bdg-layer-bar">
                    <div role="group" aria-label="Map layer" className="bdg-switch">
                        <button type="button" aria-pressed={!activity} onClick={() => setActivity(false)}><Globe2 size={16}/> Groups</button>
                        <button type="button" aria-pressed={activity} onClick={() => setActivity(true)}><LineChart size={16}/> Live usage</button>
                    </div>
                    <span>{activity ? "PLAYGROUND" : matches.length + " GROUP" + (matches.length === 1 ? "" : "S")}</span>
                </div>
                <World key={activity ? "activity" : region + query} activity={activity} groups={matches} current={current}
                    usage={sample} select={g => setSlug(g.slug)} />
            </section>
            {activity ? <aside className="bdg-spot bdg-reading">
                <span className="bdg-kicker">Worldwide · 7 days</span>
                <h2>Playground activity</h2>
                {sample?.countries.length ? <ul>{sample.countries.map(([code, count]) =>
                    <li key={code}><span>{countryName(code)}</span><strong>{asNumber(count)}</strong></li>)}</ul> :
                    <p>{!data && !offline ? "Checking for reports…" : !sample ? "Playground reports are temporarily unavailable." : "No country has reached the reporting threshold yet."}</p>}
                <p>Each opted-in browser counts once per day it runs a program. Countries appear at five browser-days. Downloads are worldwide only.</p>
                {sample && <small>Measured {time(sample.observed)}</small>}
                <a href="/adoption#method">How activity is counted →</a>
            </aside> : <aside className="bdg-spot" aria-label="Selected group">
                {current ? <>
                    <div className="bdg-step">
                        <span className="bdg-kicker">Group {index + 1} of {matches.length}</span>
                        <div>
                            <button className="bdg-icon" type="button" aria-label="Previous group" disabled={matches.length < 2} onClick={() => step(-1)}><ChevronLeft size={18}/></button>
                            <button className="bdg-icon" type="button" aria-label="Next group" disabled={matches.length < 2} onClick={() => step(1)}><ChevronRight size={18}/></button>
                        </div>
                    </div>
                    <div className="bdg-featured" aria-live="polite">
                        <ChapterView group={current} featured join={() => join(current)} />
                    </div>
                </> : <><h2>No groups found</h2><button className="button" onClick={clear}>Clear filters</button></>}
            </aside>}
        </div>
        <section className="bdg-counts" aria-label="Blyx usage worldwide">
            <dl>
                <div><dt><Download aria-hidden/> Downloads &amp; installs</dt><dd>{asNumber(data?.ecosystem.total)}</dd></div>
                <div><dt><Users aria-hidden/> Active browsers · 15 min</dt><dd>{asNumber(sample?.active)}</dd></div>
                <div><dt><LineChart aria-hidden/> Playground runs · 7 days</dt><dd>{asNumber(sample?.runs)}</dd></div>
            </dl>
            <p><span data-ok={!!sample && !offline}>{status}</span>{data && <> · Downloads checked {time(data.ecosystem.observed)}</>}
                {offline && data && " · Last available values"}<a href="/adoption">All statistics →</a></p>
        </section>
        <section id="groups" aria-labelledby="bdg-list">
            <div className="bdg-list-head">
                <div><h2 id="bdg-list">Find a group</h2>
                <p>These groups are forming. Request an invitation to hear about the first session.</p></div>
                <label className="bdg-search"><Search size={18} aria-hidden/>
                    <input type="search" placeholder="Search city or country" aria-label="Search city or country" value={query}
                        onChange={e => { setQuery(e.target.value); setActivity(false); }}/>
                    {query && <button aria-label="Clear search" onClick={() => setQuery("")}><X size={16}/></button>}
                </label>
            </div>
            <div className="bdg-filters" role="group" aria-label="Region">
                {regions.map(r => <button type="button" key={r} aria-pressed={r === region}
                    onClick={() => { setRegion(r); setActivity(false); }}>{r}</button>)}
                <small role="status">{matches.length} {matches.length === 1 ? "group" : "groups"}</small>
            </div>
            <div className="bdg-grid">
                {matches.map(g => <article key={g.slug} id={"bdg-" + g.slug}>
                    <ChapterView group={g} join={() => join(g)} />
                </article>)}
            </div>
            {!matches.length && <div className="bdg-none"><h3>No matching groups</h3>
                <p>You can join the online group from anywhere, or tell us where you’d like to host.</p>
                <button className="button" onClick={clear}>Clear filters</button>
                <button className="bdg-invite" onClick={() => join(findChapter("online")!)}>Join BDG Online →</button>
            </div>}
        </section>
        {joining && <Join chapter={joining} minimized={minimized} setMinimized={setMinimized} close={() => setJoining(undefined)}/>}
    </>;
}
