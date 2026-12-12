"use client";

import { useState } from "react";
import { playLink } from "@/lib/site";
import { useHydrated } from "@/lib/useHydrated";
import styles from "./IntroVideo.module.css";

const videoId = "PFGiRk6V7tw";
const videoUrl = `https://youtu.be/${videoId}`;
const title = "From three readings to a million";

export default function IntroVideo() {
    const ready = useHydrated();
    const [playing, setPlaying] = useState(false);
    const poster = (
        <>
            <img src="/blyx-intro.webp" alt="" loading="lazy" width={1280} height={720} />
            <span className={styles.play}>
                <svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16">
                    <path fill="currentColor" d="M3 1v14l12-7z" />
                </svg>
                Play video
            </span>
        </>
    );

    return (
        <section id="watch" aria-labelledby="watch-title" className={styles.intro}>
            <div className={styles.player}>
                {playing ? (
                    <iframe
                        title={`Blyx — ${title}`}
                        src={`https://www.youtube-nocookie.com/embed/${videoId}?autoplay=1&playsinline=1&rel=0`}
                        allow="autoplay; encrypted-media; picture-in-picture; fullscreen"
                        allowFullScreen
                        referrerPolicy="strict-origin-when-cross-origin"
                        ref={(frame) => frame?.focus({ preventScroll: true })}
                    />
                ) : ready ? (
                    <button type="button" aria-label={`Play video — ${title}`} onClick={() => setPlaying(true)}>
                        {poster}
                    </button>
                ) : (
                    <a href={videoUrl} aria-label={`Play video on YouTube — ${title}`}>{poster}</a>
                )}
            </div>
            <div className={styles.copy}>
                <p className={styles.meta}>Blyx in 10 minutes · English captions</p>
                <h2 id="watch-title">{title}</h2>
                <p>What’s the average of 5, 7 and 9 if the last reading lasts twice as long? Work it out in the playground, then see how a native Blyx program handles a million rows.</p>
                <div className="actions">
                    <a className="button" href={playLink("weighted-mean")}>Try the example →</a>
                    <a href={videoUrl}>Watch on YouTube ↗</a>
                </div>
            </div>
        </section>
    );
}
