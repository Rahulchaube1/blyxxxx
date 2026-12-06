import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { evaluate } from "../website/public/runtime/engine.mjs";

const repoFile = name => new URL("../" + name, import.meta.url);
const sample = await readFile(repoFile("examples/stdlib/station-records.blyx"), "utf8");
const output = (await readFile(repoFile("examples/stdlib/station-records.expected.txt"), "utf8")).replaceAll("\r\n", "\n");
for (const path of ["website/public/runtime/blyx.wasm", "editors/code/interpreter/blyx.wasm"]) {
  const wasm = await WebAssembly.compile(await readFile(repoFile(path)));
  assert.deepEqual(await evaluate(wasm, sample, true), { status: 0, output, diagnostics: [] });
  const missing = await evaluate(wasm, 'fn main() { json_valid("42"); }', true);
  assert.equal(missing.status, 4);
  assert.match(missing.diagnostics[0].message, /requires use std::json/);
  const invalid = await evaluate(wasm, 'use std::unicode; fn main() { unicode_at("猫", 1); }', true);
  assert.equal(invalid.status, 4);
  assert.match(invalid.diagnostics[0].message, /Unicode slice out of range/);
}
console.log("Playground and editor Wasm passed the same Unicode, CSV and JSON program and error cases.");
