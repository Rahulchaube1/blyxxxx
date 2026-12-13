"use client";

import { useEffect, useRef, useState, type FormEvent } from "react";
import { CheckCircle2, X } from "lucide-react";
import { type Chapter, formats, levels, roles } from "./chapters";
import { validate } from "./application";

type Props = { chapter: Chapter; close: () => void; minimized: boolean; setMinimized: (hide: boolean) => void };

export function Join({ chapter, close, minimized, setMinimized }: Props) {
    const ref = useRef<HTMLDialogElement>(null);
    const [error, setError] = useState("");
    const [status, setStatus] = useState<"edit" | "sending" | "sent">("edit");
    const sending = status === "sending";
    useEffect(() => {
        const dialog = ref.current!;
        if (!minimized) dialog.showModal();
        return () => dialog.close();
    }, [minimized]);
    useEffect(() => {
        if (!minimized) ref.current?.querySelector<HTMLElement>("[data-result], [role=alert]")?.focus();
    }, [status, minimized, error]);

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
            if (!res.ok || !result.form || !result.reference) {
                setError(result.error || "Please try again in a moment.");
                return setStatus("edit");
            }
            // Use FormSubmit's browser endpoint. Only send the fields the applicant agreed to share.
            const mail = new URLSearchParams({
                _subject: "Blyx Developer Groups | BDG " + chapter.name + " | Join request " + result.reference,
                _template: "table", Group: "BDG " + chapter.name,
                name: application.name, email: application.email, Interest: application.role,
                Experience: application.level, Format: application.format, Note: application.note || "No additional note",
                Consent: "Contact about this group",
            });
            const receipt = await fetch("https://formsubmit.co/ajax/" + encodeURIComponent(result.form), {
                method: "POST", body: mail, headers: { Accept: "application/json" }, keepalive: true,
                credentials: "omit", signal: AbortSignal.timeout(150000),
            });
            const ack = await receipt.json();
            if (receipt.ok && String(ack?.success) === "true" && !/activat/i.test(ack?.message || ""))
                return setStatus("sent");
            setError("The mail service couldn’t accept this request. Please try again later.");
        } catch {
            setError("We couldn’t confirm receipt. Check your connection and try again.");
        }
        setStatus("edit");
    }

    function dismiss() {
        ref.current?.close();
        if (sending) setMinimized(true);
        else close();
    }
    return <>
    {minimized && <button type="button" className="button bdg-progress" onClick={() => setMinimized(false)}>
        <span role="status">BDG {chapter.name} · {sending ? "Sending…" : status === "sent" ? "Request received" : "Check your request"}</span>
        <span aria-hidden>↗</span>
    </button>}
    <dialog className="bdg-dialog" ref={ref} aria-labelledby="join-title" onCancel={event => { event.preventDefault(); dismiss(); }}>
        <div className="bdg-dialog-head">
            <img width="68" height="68" src={"/bdg/" + chapter.slug + ".webp"} alt="" />
            <div><h2 id="join-title">Join BDG {chapter.name}</h2><p>{chapter.location}</p></div>
            <button type="button" onClick={dismiss} className="bdg-icon" aria-label="Close form"><X size={20}/></button>
        </div>
        {sending && <div className="bdg-success" tabIndex={-1} data-result="">
            <h3>Sending your request…</h3>
            <p>Email delivery can take a minute or two. Keep this page open. You can browse other groups while you wait.</p>
            <button type="button" className="button" onClick={dismiss}>Keep browsing</button>
        </div>}
        {status === "sent" ? <div className="bdg-success" tabIndex={-1} data-result="">
            <CheckCircle2 aria-hidden size={36}/><h3>Request received</h3>
            <p>Your request has been sent to the organizer. Look out for an email when BDG {chapter.name} has a session to join.</p>
            <button className="button" onClick={dismiss}>Done</button>
        </div> : <form onSubmit={submit} hidden={sending}>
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
            <p className="bdg-privacy"><a href="https://formsubmit.co/documentation" target="_blank" rel="noreferrer">FormSubmit</a> forwards this request by email and keeps a copy for 30 days. Reply to the organizer to opt out.</p>
            {error && <p role="alert" tabIndex={-1}>{error}</p>}
            <button className="button" type="submit" disabled={sending}>{sending ? "Sending…" : "Request invitation"}</button>
        </form>}
    </dialog>
    </>;
}
