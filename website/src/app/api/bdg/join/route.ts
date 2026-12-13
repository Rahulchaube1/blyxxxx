import { validate } from "@/app/community/bdg/application";
import { authorKey, PostingLimit, reservePost } from "@/app/community/storage";
import { bookEdition, website } from "@/lib/site";

const problem = (error: string, status: number) => Response.json({ error }, { status });

export async function POST(request: Request) {
    const origin = process.env.VERCEL ? website : new URL(request.url).origin;
    if (bookEdition || request.headers.get("origin") !== origin ||
        request.headers.get("content-type")?.split(";")[0].trim() !== "application/json")
        return problem("Please use the form on the Blyx website.", 403);
    const size = Number(request.headers.get("content-length"));
    if (!size || size > 4096) return problem("Check the length of your message.", 413);
    const body = await request.text();
    if (body.length > 4096) return problem("Request too large.", 413);
    const application = validate(parse(body));
    if (typeof application === "string") return problem(application, 400);
    const unavailable = () => problem("We couldn’t start delivery. Your answers are still here. Try again shortly.", 503);
    const form = process.env.BDG_FORM_ID?.trim();
    if (process.env.VERCEL_ENV !== "production" || !form || !/^[a-zA-Z0-9_-]{20,80}$/.test(form)) return unavailable();
    try {
        const network = request.headers.get("x-vercel-forwarded-for") ?? request.headers.get("x-forwarded-for") ?? "unknown";
        const id = authorKey("bdg:" + JSON.stringify(application));
        await reservePost("bdg:" + network.split(",")[0].trim(), id);
        // FormSubmit provides a public action alias for browser forms. Never expose the inbox address.
        // This response only prepares delivery. The UI waits for the provider's acknowledgement.
        return Response.json({ form, reference: id.slice(0, 10) }, { headers: { "Cache-Control": "no-store" } });
    } catch (error) {
        if (error instanceof PostingLimit) return problem("Please wait before sending another request from this network.", 429);
        console.error("BDG request rate limit unavailable.");
        return unavailable();
    }
}

function parse(text: string): unknown {
    try { return JSON.parse(text); } catch { return null; }
}
