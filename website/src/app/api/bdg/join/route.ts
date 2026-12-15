import { neon } from "@neondatabase/serverless";
import { validate } from "@/app/community/bdg/application";
import { authorKey, PostingLimit, reservePost } from "@/app/community/storage";
import { bookEdition, website } from "@/lib/site";

const noStore = { "Cache-Control": "no-store" };
const problem = (error: string, status: number) => Response.json({ error }, { status, headers: noStore });

async function reserveJoin(network: string, id: string) {
    const database = process.env.BLYX_ACTIVITY_DATABASE_URL;
    if (!database) return reservePost("bdg:" + network, id);

    // Use one shared, atomic limit across Vercel instances. An unavailable
    // limiter must never be mistaken for a first request or a successful send.
    const key = authorKey("network:bdg:" + network);
    const sql = neon(database, { fetchOptions: { cache: "no-store", signal: AbortSignal.timeout(10000) } });
    const [row] = await sql`SELECT blyx_bdg.reserve_join(${key}, ${id}) AS decision`;
    if (row?.decision === "wait") throw new PostingLimit("Wait 15 seconds before sending a different request.");
    if (row?.decision === "daily") throw new PostingLimit("This network has reached its daily limit. Please try again tomorrow.");
    if (row?.decision !== "ok") throw new Error("Unexpected invitation limit response");
}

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
        await reserveJoin(network.split(",")[0].trim(), id);
        // FormSubmit provides a public action alias for browser forms. Never expose the inbox address.
        // This response only prepares delivery. The UI waits for the provider's acknowledgement.
        return Response.json({ form, reference: id.slice(0, 10) }, { headers: noStore });
    } catch (error) {
        if (error instanceof PostingLimit) return problem(error.message, 429);
        console.error("BDG request rate limit unavailable.");
        return unavailable();
    }
}

function parse(text: string): unknown {
    try { return JSON.parse(text); } catch { return null; }
}
