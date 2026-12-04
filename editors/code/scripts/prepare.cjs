const { copyFileSync, mkdirSync, readFileSync } = require("node:fs");
const path = require("node:path");
const dest = path.join(__dirname, "../runtime");
const runtime = path.join(__dirname, "../../../website/public/runtime");
mkdirSync(dest, { recursive: true });
const icon = readFileSync(path.join(__dirname, "..", require("../package.json").icon));
if (icon.length > 1024 * 1024 || icon.readUInt32BE(16) > 1024 || icon.readUInt32BE(20) > 1024) {
  throw new Error("Marketplace PNG icons must fit within 1024 x 1024 pixels and 1024 KB.");
}
copyFileSync(path.join(runtime, "engine.mjs"), path.join(dest, "engine.mjs"));
copyFileSync(path.join(runtime, "blyx.wasm"), path.join(dest, "blyx.wasm"));
copyFileSync(path.join(runtime, "blyx.wasm"), path.join(__dirname, "../interpreter/blyx.wasm"));
