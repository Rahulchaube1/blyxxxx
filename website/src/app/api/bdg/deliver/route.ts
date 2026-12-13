import { handleCallback } from "@vercel/queue";
import { authorKey } from "@/app/community/storage";
import { findChapter } from "@/app/community/bdg/chapters";
import { validate, type Application } from "@/app/community/bdg/application";
import { website } from "@/lib/site";

export const maxDuration = 150;

const deliver = handleCallback<{ application: Application; id: string }>(async (payload) => {
    const form = process.env.BDG_FORM_ID;
    if (!form || process.env.VERCEL_ENV !== "production") throw new Error("BDG delivery is unavailable.");
    const data = validate(payload?.application);
    if (typeof data === "string" || authorKey("bdg:" + JSON.stringify(data)) !== payload.id)
        throw new Error("Invalid BDG delivery.");
    const chapter = findChapter(data.group)!;
    // Never use applicant data as the recipient, subject, redirect or form configuration.
    const body = new URLSearchParams({
        _subject: "Blyx Developer Groups | BDG " + chapter.name + " | Join request " + payload.id.slice(0, 8),
        _template: "table",
        Group: "BDG " + chapter.name,
        name: data.name, email: data.email, Interest: data.role, Experience: data.level,
        Format: data.format, Note: data.note || "No additional note", Consent: "Contact about this group",
    });
    // Do not log the delivery URL, response or request. A failed delivery stays in the private queue.
    const response = await fetch("https://formsubmit.co/ajax/" + encodeURIComponent(form), {
        method: "POST", body, redirect: "error", cache: "no-store",
        headers: { Accept: "application/json", Origin: website, Referer: website + "/community/bdg" },
        signal: AbortSignal.timeout(115_000),
    }).catch(() => null);
    const result = response?.ok ? await response.json().catch(() => null) : null;
    if (String(result?.success) !== "true" || /activat/i.test(result?.message || ""))
        throw new Error("BDG email delivery was not confirmed (HTTP " + (response?.status ?? "unavailable") + ").");
}, {
    visibilityTimeoutSeconds: 180,
    retry: (_, meta) => ({ afterSeconds: Math.min(3600, 60 * 2 ** Math.min(meta.deliveryCount, 6)) }),
});

export function POST(request: Request) {
    return deliver(request);
}
