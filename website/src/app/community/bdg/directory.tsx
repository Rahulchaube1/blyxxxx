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

export default function Directory({ initial, live }: { initial: string; live: boolean }) {
    const [slug, setSlug] = useState(initial);
    const [joining, setJoining] = useState<Chapter>();
    const [minimized, setMinimized] = useState(false);
    function join(group: Chapter) {
        setJoining(open => open ?? group);
        setMinimized(false);
    }
    const [region, setRegion] = useState<Region>("All groups");
    const [query, setQuery] = useState("");
    const [activity, showActivity] = useState(live);
    const [weekly, setWeekly] = useState(false);
    const { summary, map, sample } = useActivity(activity);
    const data = summary.value;
    const offline = activity ? map.offline : summary.offline;
    const countries = weekly ? map.value?.countries : map.value?.activeCountries;
    function setActivity(enabled: boolean) {
        if (activity === enabled) return;
        showActivity(enabled);
        setWeekly(false);
        const url = new URL(location.href);
        if (enabled) url.searchParams.set("view", "live");
        else url.searchParams.delete("view");
        window.history.replaceState(null, "", url);
    }
    const matches = chapters.filter(g => {
        const location = ["BDG " + g.name, g.location, g.aliases, g.area, g.icon].join(" ");
        return normalize(location).includes(normalize(query)) && (region === "All groups" || g.area === region);
    });
    const current = matches.find(g => g.slug === slug) ?? matches[0];
    const index = matches.indexOf(current);
    const step = (n: number) => setSlug(matches[(index + n + matches.length) % matches.length].slug);
    function clear() { setQuery(""); setRegion("All groups"); setActivity(false); }
    const status = offline ? "Refresh failed" : sample ? "Playground measured " + time(sample.observed) :
        sample === null ? "Playground unavailable" : "Checking activity…";
    return <>
        <div className="bdg-stage">
            <section className="bdg-atlas" aria-label="Explore the world map">
                <div className="bdg-layer-bar">
                    <div role="group" aria-label="Map layer" className="bdg-switch">
                        <button type="button" aria-pressed={!activity} onClick={() => setActivity(false)}><Globe2 size={16}/> Groups</button>
                        <button type="button" aria-pressed={activity} onClick={() => setActivity(true)}><LineChart size={16}/> Live usage</button>
                    </div>
                    <span>{activity ? (weekly ? "Last 7 days" : "Last 15 minutes") : matches.length + " GROUP" + (matches.length === 1 ? "" : "S")}</span>
                </div>
                <World key={activity ? (weekly ? "weekly" : "live") : region + query} activity={activity} groups={matches} current={current}
                    usage={map.value} weekly={weekly} offline={map.offline} select={g => setSlug(g.slug)} />
            </section>
            {activity ? <aside className="bdg-spot bdg-reading">
                <h2>Playground activity</h2>
                <div className="bdg-period" role="group" aria-label="Usage period">
                    <button type="button" aria-pressed={!weekly} onClick={() => setWeekly(false)}>Last 15 minutes</button>
                    <button type="button" aria-pressed={weekly} onClick={() => setWeekly(true)}>Last 7 days</button>
                </div>
                {!!countries?.length && <>
                    <span className="bdg-kicker">{weekly ? "Browser-days" : "Active browsers"} by country</span>
                    <ul>{countries.map(([code, count]) =>
                        <li key={code}><span>{countryName(code)}</span><strong>{asNumber(count)}</strong></li>)}</ul>
                </>}
                <p>{!sample ? (offline ? "Playground reports are temporarily unavailable." : "Checking for reports…") :
                    weekly ? "A browser counts once per UTC day it runs Blyx. Countries appear at five browser-days." :
                    "Each browser counts once after a successful, opted-in run. Countries appear at five active browsers."}</p>
                {countries === null && <p>Live country data is unavailable. Try the seven-day view.</p>}
                <small role="status">{offline ? (sample ? "Refresh failed · Last reading " + time(sample.observed) : "Retrying in 15 seconds") :
                    sample && <>Updated {time(sample.observed)}<br/>Checks every 15 seconds</>}</small>
                <div className="bdg-map-links">
                    <a className="button" href="/play#playground-activity">Run Blyx and opt in →</a>
                    <a href="/adoption#method">How activity is counted</a>
                </div>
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
            <p><span data-ok={!!sample && !offline}>{status}</span>{offline && sample && " · Last available values"}
                {summary.offline ? " · Download refresh failed" : data && <> · Downloads checked {time(data.ecosystem.observed)}</>}
                <a href="/adoption">All statistics →</a></p>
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
