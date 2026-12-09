export const pldbEntry = "https://pldb.io/concepts/blyx.html";
export const rankRefreshSeconds = 15 * 60;

/** Read only the labelled rank on the Blyx concept page. */
export function parseBlyxRank(html) {
    if (!/<h1\b[^>]*>\s*<a\b[^>]*href=["'](?:https:\/\/pldb\.(?:io|info))?\/concepts\/blyx\.html["'][^>]*>\s*Blyx\s*<\/a>\s*<\/h1>/i.test(html)) return null;
    const cell = /<td\b[^>]*>\s*#\s*(\d{1,3}(?:,\d{3})+|\d+)\s*<span\b[^>]*>\s*on\s+PLDB\s*<\/span>\s*<\/td>/i.exec(html);
    if (!cell) return null;
    const rank = Number(cell[1].replaceAll(",", ""));
    return Number.isSafeInteger(rank) && rank > 0 ? rank : null;
}
