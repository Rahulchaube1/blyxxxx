import { handleCallback } from "@vercel/queue";
import { authorKey } from "@/app/community/storage";
import { findChapter } from "@/app/community/bdg/chapters";
import { validate, type Application } from "@/app/community/bdg/application";
import { website } from "@/lib/site";

export const maxDuration = 150;

const deliver = handleCallback<{ application: Application; id: string }>(async (payload) => {
    const form = process.env.BDG_FORM_ID;
    if (!form || process.env.VERCEL_ENV !== "production") {
        console.error("BDG delivery configuration is unavailable.");
        throw new Error("BDG delivery is unavailable.");
    }
    const data = validate(payload?.application);
    if (typeof data === "string" || authorKey("bdg:" + JSON.stringify(data)) !== payload.id) {
        console.error("BDG delivery failed validation.");
        throw new Error("Invalid BDG delivery.");
    }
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
        method: "POST", body: body.toString(), redirect: "error", cache: "no-store",
        headers: { "Content-Type": "application/x-www-form-urlencoded", Accept: "application/json",
            Origin: website, Referer: website + "/community/bdg" },
        signal: AbortSignal.timeout(115_000),
    }).catch(() => null);
    const result = await response?.json().catch(() => null);
    const activation = /activat/i.test(result?.message || "");
    if (!response?.ok || String(result?.success) !== "true" || activation) {
        // The SDK handles retries internally, so report the failure category here.
        const reason = !response ? "network" : !result ? "invalid response" : activation ? "activation" :
            /captcha/i.test(result.message) ? "challenge" : /spam/i.test(result.message) ? "spam" :
            /refer|origin/i.test(result.message) ? "origin" : "rejected";
        console.error("BDG mail retry", response?.status ?? 0, reason);
        throw new Error("BDG email delivery was not confirmed.");
    }
}, {
    visibilityTimeoutSeconds: 180,
    retry: (_, meta) => ({ afterSeconds: Math.min(3600, 60 * 2 ** Math.min(meta.deliveryCount, 6)) }),
});

export function POST(request: Request) {
    return deliver(request);
}
