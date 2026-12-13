"use client";

import { useRef, useState, useEffect, type PointerEvent } from "react";
import { LocateFixed, Minus, Plus } from "lucide-react";
import centers from "./countries.json";
import { type Chapter } from "./chapters";
import { asNumber, type Usage } from "./activity";

// Plate carrée coordinates of the locally hosted Natural Earth land layer.
type Point = { x: number; y: number };
type Camera = Point & { zoom: number };
const world = { zoom: 1, x: .5, y: .5 };
const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
const project = ([lon, lat]: number[]) => ({ x: (lon + 180) / 360, y: (90 - lat) / 154.8 });
const viewport = ({x, y, zoom}: Camera) => {
    zoom = clamp(zoom, 1, 64);
    const edge = .5 / zoom;
    return { zoom, x: clamp(x, edge, 1 - edge), y: clamp(y, edge, 1 - edge) };
};
const screen = (p: Point, view: Camera) => ({
    left: ((p.x - view.x) * view.zoom + .5) * 100 + "%",
    top: ((p.y - view.y) * view.zoom + .5) * 100 + "%",
});

function cluster(groups: Chapter[], width: number, height: number, zoom: number) {
    const pins: (Point & { groups: Chapter[] })[] = [];
    for (const group of groups) {
        if (!group.coords) continue;
        const p = project(group.coords);
        const match = pins.find(pin => Math.hypot((pin.x - p.x) * width, (pin.y - p.y) * height) * zoom < 47);
        if (!match) pins.push({ ...p, groups: [group] });
        else {
            match.groups.push(group);
            match.x += (p.x - match.x) / match.groups.length;
            match.y += (p.y - match.y) / match.groups.length;
        }
    }
    return pins;
}

const countryNames = new Intl.DisplayNames("en", { type: "region" });
export const countryName = (code: string) => countryNames.of(code) ?? code;
const geo: Record<string, number[]> = centers;

type Props = {
    groups: Chapter[]; current: Chapter; activity: boolean; usage?: Usage; weekly: boolean; offline: boolean;
    select: (group: Chapter) => void;
};

export function World({ groups, current, activity, usage, weekly, offline, select }: Props) {
    const map = useRef<HTMLDivElement>(null);
    const [size, setSize] = useState({ width: 680, height: 300 });
    const [view, setView] = useState(world);
    const drag = useRef<{ start: Point; view: Camera; id: number } | null>(null);
    const [activeCountry, setActiveCountry] = useState("");
    useEffect(() => {
        const observer = new ResizeObserver(([entry]) => setSize({ width: entry.contentRect.width, height: entry.contentRect.height }));
        observer.observe(map.current!);
        return () => observer.disconnect();
    }, []);
    const hasMap = groups.some(g => g.coords);
    const zoom = (factor: number) => setView(v => viewport({ ...v, zoom: v.zoom * factor }));
    function pan(e: PointerEvent<HTMLDivElement>) {
        const down = drag.current;
        if (!down || down.id !== e.pointerId) return;
        const x = down.view.x - (e.clientX - down.start.x) / size.width / down.view.zoom;
        const y = down.view.y - (e.clientY - down.start.y) / size.height / down.view.zoom;
        setView(viewport({ x, y, zoom: down.view.zoom }));
    }
    const inView = (p: Point) => Math.max(Math.abs(p.x - view.x), Math.abs(p.y - view.y)) * view.zoom <= .5;
    const pins = cluster(groups, size.width, size.height, view.zoom).filter(inView);
    const reports = (weekly ? usage?.countries : usage?.activeCountries)?.filter(([code]) => geo[code]) ?? [];
    const selectedCountry = reports.find(([code]) => code === activeCountry);
    const unit = weekly ? "browser-days" : "active browsers";
    const global = weekly ? usage?.browsers : usage?.active;
    return <>
        <div className="bdg-map" ref={map} tabIndex={0} role="group" aria-label={activity ? "World map of reported playground use" : "World map of Blyx Developer Groups"}
            aria-describedby="map-help" data-zoomed={view.zoom > 1}
            onKeyDown={e => {
                if (e.target !== e.currentTarget) return;
                if (e.key === "+" || e.key === "=") zoom(2);
                else if (e.key === "-") zoom(.5);
                else if (e.key === "Home") setView(world);
                else if (["ArrowRight","ArrowLeft","ArrowDown","ArrowUp"].includes(e.key)) {
                    const dx = Number(e.key === "ArrowRight") - Number(e.key === "ArrowLeft");
                    const dy = Number(e.key === "ArrowDown") - Number(e.key === "ArrowUp");
                    setView(viewport({ ...view, x: view.x + dx / view.zoom * .2, y: view.y + dy / view.zoom * .2 }));
                } else return;
                e.preventDefault();
            }}
            onPointerDown={e => {
                if (view.zoom === 1 || e.button !== 0 || e.target !== e.currentTarget) return;
                drag.current = { start: { x: e.clientX, y: e.clientY }, view, id: e.pointerId };
                e.currentTarget.setPointerCapture(e.pointerId);
            }} onPointerMove={pan} onLostPointerCapture={() => { drag.current = null; }}>
            <div className="bdg-land" aria-hidden style={{ ...screen({x:0,y:0}, view), width: view.zoom * 100 + "%", height: view.zoom * 100 + "%" }}/>
            {activity && !reports.length && <div className="bdg-worldwide" role="status">
                {usage ? <>
                    <span>{offline ? "Last reading" : "Worldwide"} · {weekly ? "7 days" : "15 min"}</span>
                    <strong>{asNumber(global)}</strong>
                    <span>{weekly ? "Participating browsers" : "Active playground browsers"}</span>
                </> : <span>{offline ? "Activity unavailable" : "Checking activity…"}</span>}
            </div>}
            {activity ? reports.map(([code, count]) => {
                const p = project(geo[code]);
                if (!inView(p)) return null;
                const title = countryName(code) + " · " + asNumber(count) + " " + unit;
                return <button key={code} type="button" className="bdg-dot" style={screen(p, view)}
                    title={title} aria-label={title} aria-pressed={code === activeCountry}
                    onClick={() => setActiveCountry(activeCountry === code ? "" : code)}>{asNumber(count)}</button>;
            }) : pins.map(pin => {
                const several = pin.groups.length > 1, group = pin.groups[0];
                const title = several ? "Zoom to " + pin.groups.length + " groups · " + pin.groups.map(g => g.name).join(", ") : "BDG " + group.name;
                return <button key={group.slug} className={"bdg-pin" + (several ? " cluster" : "")} type="button"
                    aria-pressed={several ? undefined : current === group} title={title} aria-label={title}
                    style={screen(pin, view)} onClick={() => {
                        if (!several) return select(group);
                        const span = Math.max(...pin.groups.map(g => {
                            const q = project(g.coords!);
                            return Math.max(Math.abs(q.x - pin.x), Math.abs(q.y - pin.y));
                        }));
                        setView(viewport({ x: pin.x, y: pin.y, zoom: Math.max(view.zoom * 1.5, .35 / span) }));
                    }}>{several ? pin.groups.length : <img src={"/bdg/" + group.slug + ".webp"} alt="" width={32} height={32}/>}</button>;
            })}
            {!activity && !hasMap && <div className="bdg-online-note">{groups.length ? "Online · Open worldwide" : "No matching groups"}</div>}
        </div>
        <div className="bdg-map-foot">
            <p id="map-help">{activity ? (selectedCountry ? countryName(selectedCountry[0]) + " · " + asNumber(selectedCountry[1]) + " " + unit :
                reports.length ? asNumber(global) + " browsers worldwide" : "Opt-in playground runs only") :
                view.zoom > 1 ? "Drag or use arrow keys to move the map." : "Select a logo or zoom into a number."}</p>
            <div>
                <button type="button" aria-label="Zoom out" disabled={view.zoom === 1} onClick={() => zoom(.5)}><Minus size={18}/></button>
                <button type="button" aria-label="Zoom in" disabled={view.zoom === 64} onClick={() => zoom(2)}><Plus size={18}/></button>
                <button type="button" aria-label="Reset map" disabled={view.zoom === 1} onClick={() => setView(world)}><LocateFixed size={18}/></button>
            </div>
        </div>
    </>;
}
