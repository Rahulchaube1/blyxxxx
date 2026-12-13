"use client";

import { useEffect, useRef, useState, type FormEvent } from "react";
import { CheckCircle2, X } from "lucide-react";
import { type Chapter, formats, levels, roles } from "./chapters";
import { validate } from "./application";

export function Join({ chapter, close }: { chapter: Chapter; close: () => void }) {
    const ref = useRef<HTMLDialogElement>(null);
    const [error, setError] = useState("");
    const [status, setStatus] = useState<"edit" | "sending" | "queued">("edit");
    const sending = status === "sending";
    useEffect(() => {
        const dialog = ref.current!;
        dialog.showModal();
        return () => dialog.close();
    }, []);
    useEffect(() => {
        if (status === "queued") ref.current?.querySelector<HTMLElement>("[data-success]")?.focus();
    }, [status]);

    async function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        if (sending) return;
        const data = new FormData(event.currentTarget);
        const body = { ...Object.fromEntries(data), group: chapter.slug, consent: data.get("consent") === "on" };
        const application = validate(body);
        if (typeof application === "string") return setError(application);
        setStatus("sending");
        setError("");
        try {
            const res = await fetch("/api/bdg/join", {
                method: "POST", headers: { "Content-Type": "application/json" },
                body: JSON.stringify(body), signal: AbortSignal.timeout(22000),
            });
            const result = await res.json();
            if (res.status === 202 && result.queued === true) return setStatus("queued");
            setError(result.error || "Please try again in a moment.");
        } catch {
            setError("We couldn’t confirm receipt. Check your connection and try again.");
        }
        setStatus("edit");
    }

    function dismiss() {
        ref.current?.close();
        close();
    }
    return <dialog className="bdg-dialog" ref={ref} aria-labelledby="join-title" onCancel={event => { event.preventDefault(); dismiss(); }}>
        <div className="bdg-dialog-head">
            <img width="68" height="68" src={"/bdg/" + chapter.slug + ".webp"} alt="" />
            <div><h2 id="join-title">Join BDG {chapter.name}</h2><p>{chapter.location}</p></div>
            <button type="button" onClick={dismiss} className="bdg-icon" aria-label="Close form"><X size={20}/></button>
        </div>
        {status === "queued" ? <div className="bdg-success" tabIndex={-1} data-success="">
            <CheckCircle2 aria-hidden size={36}/><h3>Request received</h3>
            <p>Your request is queued for the organizer. Look out for an email when BDG {chapter.name} has a session to join.</p>
            <button className="button" onClick={dismiss}>Done</button>
        </div> : <form onSubmit={submit}>
            <p>Request an invitation to this group. Only the note is optional.</p>
            <label>Name or nickname<input name="name" required autoComplete="name" maxLength={64}/></label>
            <label>Email address<input name="email" type="email" required autoComplete="email" maxLength={254}/></label>
            <div className="bdg-pair">
                <label>Blyx experience<select name="level" required defaultValue=""><option value="" disabled>Choose level</option>
                    {levels.map(item => <option key={item}>{item}</option>)}</select></label>
                <label>I’d like to<select name="role" required defaultValue=""><option value="" disabled>Choose role</option>
                    {roles.map(item => <option key={item}>{item}</option>)}</select></label>
            </div>
            {chapter.slug === "online" ? <input type="hidden" name="format" value="Online"/> :
                <label>Preferred meeting format<select name="format" required defaultValue="Either">
                    {formats.map(item => <option key={item}>{item}</option>)}</select></label>}
            <label>Note for the organizer (optional)<textarea name="note" rows={2} maxLength={400} placeholder="A topic, language preference or workshop idea" /></label>
            <label hidden>Website<input name="homepage" autoComplete="off" tabIndex={-1}/></label>
            <label className="bdg-consent"><input type="checkbox" name="consent" required/>
                <span>I agree to share these details privately with the BDG organizer and receive email about this group.</span></label>
            <p className="bdg-privacy">Vercel queues delivery for up to three days. <a href="https://formsubmit.co/privacy.pdf" target="_blank" rel="noreferrer">FormSubmit</a> forwards your request by email. You can opt out by replying to the organizer.</p>
            {error && <p role="alert">{error}</p>}
            <button className="button" type="submit" disabled={sending}>{sending ? "Sending…" : "Request invitation"}</button>
        </form>}
    </dialog>;
}
