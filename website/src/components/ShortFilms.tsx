"use client";

import { useId, useRef, type MouseEvent } from "react";
import { playLink } from "@/lib/site";
import styles from "./ShortFilms.module.css";

const films = [
    {
        id: "meet-blyx", title: "Meet Blyx", duration: "0:38", example: "nearest-centroid",
        summary: "Compare two stations on a map. Move your starting point and see which station is closer.",
    },
    {
        id: "first-loop", title: "Your first Blyx loop", duration: "1:00", example: "count-seats",
        summary: "Count the seats in four rows with a for loop. Add a fifth row and predict the new total.",
    },
    {
        id: "train-a-sensor", title: "Train with BlyxTorch", duration: "1:18", example: "blyxtorch-sensor",
        summary: "Fit a line to five simulated sensor readings and predict a sixth.",
    },
] as const;

type Film = (typeof films)[number];

function Watch({ film, compact = false }: { film: Film; compact?: boolean }) {
    const dialog = useRef<HTMLDialogElement>(null);
    const player = useRef<HTMLVideoElement>(null);
    const titleId = useId();
    const path = "/films/" + film.id;

    function watch(event: MouseEvent<HTMLAnchorElement>) {
        const modal = dialog.current;
        const video = player.current;
        if (!modal?.showModal || !video || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
        event.preventDefault();
        modal.showModal();
        video.src = path + ".mp4";
        // Native controls stay available if the browser requires a second tap.
        void video.play().catch(() => {});
    }

    function stop() {
        const video = player.current;
        if (!video) return;
        video.pause();
        video.removeAttribute("src");
        video.load();
    }

    return (
        <>
            <a href={path + ".mp4"} className={compact ? styles.inline : styles.cover}
                onClick={watch} aria-label={`Watch ${film.title} (${film.duration})`}>
                {!compact && <img alt="" src={path + ".webp"} width={1280} height={720} loading="lazy" />}
                <span>
                    <svg aria-hidden="true" viewBox="0 0 16 16" width="14" height="14" fill="currentColor">
                        <path d="M3 1v14l12-7z" />
                    </svg>
                    {compact ? `Watch ${film.title} · ${film.duration}` : film.duration}
                </span>
            </a>
            <dialog ref={dialog} aria-labelledby={titleId} className={styles.dialog} onClose={stop}
                onClick={(event) => { if (event.target === event.currentTarget) dialog.current?.close(); }}>
                <div className={styles.bar}>
                    <strong id={titleId}>{film.title}</strong>
                    <button type="button" aria-label="Close video" onClick={() => dialog.current?.close()}>×</button>
                </div>
                <video ref={player} aria-label={film.title} playsInline controls preload="none">
                    <track kind="captions" src={path + ".en.vtt"} srcLang="en" label="English" />
                </video>
                <div className={styles.bar}>
                    {compact
                        ? <button className={styles.back} type="button" onClick={() => dialog.current?.close()}>Back to code</button>
                        : <a href={playLink(film.example)}>Run this example →</a>}
                    <a href={path + ".mp4"} download>Download MP4</a>
                </div>
            </dialog>
        </>
    );
}

export function ExampleFilm({ example }: { example: string }) {
    const film = films.find((item) => item.example === example);
    return film ? <Watch film={film} compact /> : null;
}

function Lesson({ film, featured = false }: { film: Film; featured?: boolean }) {
    const Heading = featured ? "h2" : "h3";
    return (
        <article className={featured ? styles.feature : styles.card} id={film.id}>
            <Watch film={film} />
            <div className={styles.copy}>
                {featured && <span className={styles.meta}>Video lesson · {film.duration} · English captions</span>}
                <Heading>{film.title}</Heading>
                <p>{film.summary}</p>
                <a href={playLink(film.example)}>Try the example →</a>
            </div>
        </article>
    );
}

export function FeaturedFilm({ id }: { id: Film["id"] }) {
    const film = films.find((item) => item.id === id);
    return film && <Lesson film={film} featured />;
}

export default function ShortFilms() {
    return (
        <section id="films" aria-labelledby="films-title" className={styles.series}>
            <div className={styles.heading}>
                <h2 id="films-title">Blyx in three short videos</h2>
                <a href="#watch">Watch the 10-minute lesson →</a>
            </div>
            <div className={styles.grid}>
                {films.map((film) => <Lesson key={film.id} film={film} />)}
            </div>
        </section>
    );
}
