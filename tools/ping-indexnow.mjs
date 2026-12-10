#!/usr/bin/env node
/**
 * Notify IndexNow-participating search engines (Bing, ChatGPT Search, DuckDuckGo,
 * Yandex, Naver, Seznam) of updated Blyx URLs after deployment.
 *
 * Usage: node tools/ping-indexnow.mjs
 */
const host = "www.blyx-lang.space";
const key = "blyx-indexnow-9f4e2a7c1d8b6a3e5c0f2b4d8a1e7c3f";
const keyLocation = `https://${host}/${key}.txt`;

const urlList = [
    `https://${host}/`,
    `https://${host}/about`,
    `https://${host}/learn`,
    `https://${host}/tour`,
    `https://${host}/download`,
    `https://${host}/compiler`,
    `https://${host}/docs`,
    `https://${host}/play`,
    `https://${host}/benchmarks`,
    `https://${host}/packages`,
    `https://${host}/frameworks`,
    `https://${host}/status`,
    `https://${host}/roadmap`,
    `https://${host}/llms.txt`,
    `https://${host}/llms-full.txt`,
];

const response = await fetch("https://api.indexnow.org/indexnow", {
    method: "POST",
    headers: { "content-type": "application/json; charset=utf-8" },
    body: JSON.stringify({ host, key, keyLocation, urlList }),
});

console.log(`IndexNow status: ${response.status} ${response.statusText}`);
if (!response.ok) {
    console.error(await response.text());
    process.exit(1);
}
