import { docs, website, bookEdition } from "@/lib/site";
export default function robots() {
    const base = bookEdition ? docs : website;
    return {
        rules: [
            { userAgent: "*", allow: "/" },
            { userAgent: "Googlebot", allow: "/" },
            { userAgent: "Bingbot", allow: "/" },
            { userAgent: "OAI-SearchBot", allow: "/" },
            { userAgent: "GPTBot", allow: "/" },
            { userAgent: "ChatGPT-User", allow: "/" },
            { userAgent: "PerplexityBot", allow: "/" },
            { userAgent: "ClaudeBot", allow: "/" },
            { userAgent: "Applebot", allow: "/" },
            { userAgent: "DuckDuckBot", allow: "/" },
        ],
        sitemap: base + "/sitemap.xml",
    };
}
