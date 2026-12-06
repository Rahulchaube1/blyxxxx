import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { evaluate } from "../website/public/runtime/engine.mjs";

const binary = process.argv[2] || new URL("../website/public/runtime/blyx.wasm", import.meta.url);
const wasm = await WebAssembly.compile(await readFile(binary));
const reductions = await evaluate(wasm, `fn main() {
    println!(parallel_sum([1.5, -2.0, 4.5]));
    println!(parallel_dot([2.0, 3.0], [4.0, 5.0]));
}`, true);
assert.deepEqual(reductions, { status: 0, output: "4\n23\n", diagnostics: [] });
const mismatch = await evaluate(wasm, "fn main() { println!(parallel_dot([1.0], [2.0, 3.0])); }", true);
assert.notEqual(mismatch.status, 0);
assert.match(JSON.stringify(mismatch.diagnostics), /equally sized vectors/);
console.log("Verified WebAssembly sum, dot product and shape mismatch.");
