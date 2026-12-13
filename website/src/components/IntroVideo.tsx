"use client";

import { useRef, useState, type KeyboardEvent, type Touch, type TouchEvent } from "react";
import { ChevronLeft, ChevronRight, Play, Youtube } from "lucide-react";
import { playLink } from "@/lib/site";
import { useHydrated } from "@/lib/useHydrated";
import { videoLessons as videos } from "@/lib/videoLessons";
import styles from "./IntroVideo.module.css";

const watchUrl = (id: string) => `https://youtu.be/${id}`;
const lessonNumber = (index: number) => String(index).padStart(2, "0");

export default function IntroVideo() {
    const ready = useHydrated();
    const [index, setIndex] = useState(0);
    const [playing, setPlaying] = useState(false);
    const player = useRef<HTMLDivElement>(null);
    const strip = useRef<HTMLDivElement>(null);
    const start = useRef<Touch | null>(null);
    const video = videos[index];

    function select(position: number, play = false) {
        const next = (position + videos.length) % videos.length;
        setIndex(next);
        setPlaying(play);
        // Move only the horizontal list. Browsing should never shift the page.
        const rail = strip.current!;
        const item = rail.children[next] as HTMLElement;
        rail.scrollTo({ left: item.offsetLeft - (rail.clientWidth - item.offsetWidth) / 2 });
        if (play) player.current?.scrollIntoView({ block: "nearest", behavior: "instant" });
        if (!play && rail.contains(document.activeElement)) item.focus({ preventScroll: true });
    }

    function navigate(event: KeyboardEvent) {
        if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
        if (event.key === "ArrowRight") select(index + 1);
        else if (event.key === "ArrowLeft") select(index - 1);
        else if (event.key === "Home") select(0);
        else if (event.key === "End") select(videos.length - 1);
        else return;
        event.preventDefault();
    }

    function swipe(event: TouchEvent) {
        const first = start.current;
        start.current = null;
        if (!first || event.changedTouches.length !== 1) return;
        const last = event.changedTouches[0];
        const dx = last.clientX - first.clientX;
        const dy = last.clientY - first.clientY;
        if (Math.abs(dx) > Math.max(48, Math.abs(dy) * 1.5)) select(index + (dx < 0 ? 1 : -1));
    }

    const poster = (
        <>
            <img src={video.poster} alt="" loading="lazy" width={1280} height={720} />
            <span className={styles.play}>
                <Play aria-hidden="true" size={16} fill="currentColor" />
                Play video
            </span>
        </>
    );

    return (
        <section id="watch" aria-label="Blyx video lessons" aria-roledescription="carousel"
            className={styles.collection} onKeyDown={ready ? navigate : undefined}>
            <div className={styles.header}>
                <a className={styles.channel} href="https://www.youtube.com/@Blyx-Lang">
                    <Youtube aria-hidden="true" size={24} />
                    Blyx on YouTube ↗
                </a>
                {ready && (
                    <div className={styles.controls}>
                        <span>{videos.length} videos</span>
                        <button type="button" aria-label="Previous video" onClick={() => select(index - 1)}>
                            <ChevronLeft aria-hidden="true" size={21} />
                        </button>
                        <button type="button" aria-label="Next video" onClick={() => select(index + 1)}>
                            <ChevronRight aria-hidden="true" size={21} />
                        </button>
                    </div>
                )}
            </div>
            <div className={styles.intro}>
                <div className={styles.player} ref={player}>
                    {playing ? (
                        <iframe
                            key={video.id}
                            title={`Blyx — ${video.title}`}
                            src={`https://www.youtube-nocookie.com/embed/${video.id}?autoplay=1&playsinline=1&rel=0`}
                            allow="autoplay; encrypted-media; picture-in-picture; fullscreen"
                            allowFullScreen
                            referrerPolicy="strict-origin-when-cross-origin"
                            ref={(frame) => frame?.focus({ preventScroll: true })}
                        />
                    ) : ready ? (
                        <button type="button" aria-label={`Play video — ${video.title}`} onClick={() => setPlaying(true)}
                            onTouchStart={(e) => { start.current = e.touches.length === 1 ? e.touches[0] : null; }}
                            onTouchEnd={swipe} onTouchCancel={() => { start.current = null; }}>
                            {poster}
                        </button>
                    ) : (
                        <a href={watchUrl(video.id)} aria-label={`Play video on YouTube — ${video.title}`}>{poster}</a>
                    )}
                </div>
                <div className={styles.copy}>
                    <div aria-live="polite" aria-atomic="true">
                        <p className={styles.meta}>{index === 0
                            ? "Blyx in 10 minutes · English captions"
                            : `Blyx from Scratch · Lesson ${lessonNumber(index)} · ${video.duration}`}</p>
                        <h2 id="watch-title">{video.title}</h2>
                    </div>
                    <p>{video.summary}</p>
                    <div className="actions">
                        <a className="button" href={playLink(video.example)}>Try the example →</a>
                        <a href={watchUrl(video.id)}>Watch on YouTube ↗</a>
                    </div>
                </div>
            </div>
            <div className={styles.strip} ref={strip} role="group" aria-label="Choose a video">
                {videos.map((item, i) => (
                    <a key={item.id} href={watchUrl(item.id)} aria-current={index === i ? "true" : undefined}
                        aria-label={`Play ${i ? "lesson " + lessonNumber(i) : "introduction"} — ${item.title} (${item.duration})`}
                        onClick={(event) => {
                            if (!ready || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
                            event.preventDefault();
                            select(i, true);
                        }}>
                        <span>
                            {i ? `Lesson ${lessonNumber(i)}` : "Introduction"}
                            <span>{item.duration}</span>
                        </span>
                        <strong><Play aria-hidden="true" size={13} fill="currentColor" />{item.topic}</strong>
                    </a>
                ))}
            </div>
        </section>
    );
}
