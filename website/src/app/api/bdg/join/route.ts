import { send } from "@vercel/queue";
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
    const unavailable = () => problem("We couldn’t queue your request. Your answers are still here. Try again shortly.", 503);
    if (process.env.VERCEL_ENV !== "production" || !process.env.BDG_FORM_ID) return unavailable();
    let stage = "rate limit";
    try {
        const network = request.headers.get("x-vercel-forwarded-for") ?? request.headers.get("x-forwarded-for") ?? "unknown";
        const id = authorKey("bdg:" + JSON.stringify(application));
        await reservePost("bdg:" + network.split(",")[0].trim(), id);
        stage = "queue";
        await send("bdg-join", { application, id }, { idempotencyKey: id, retentionSeconds: 3 * 86400 });
        return Response.json({ queued: true }, { status: 202 });
    } catch (error) {
        if (error instanceof PostingLimit) return problem("Please wait before sending another request from this network.", 429);
        console.error("BDG request failed at " + stage);
        return unavailable();
    }
}

function parse(text: string): unknown {
    try { return JSON.parse(text); } catch { return null; }
}
