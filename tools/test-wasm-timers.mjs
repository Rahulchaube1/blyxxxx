import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { evaluate } from "../website/public/runtime/engine.mjs";

const binary = process.argv[2] || new URL("../website/public/runtime/blyx.wasm", import.meta.url);
const wasm = await WebAssembly.compile(await readFile(binary));
const run = source => evaluate(wasm, source, true);

const samples = await run(`
fn sample(n: i64) -> i64 {
    sleep_us(2000);
    return n + 1;
}
fn main() {
    let start = clock_ns();
    let mut count = 0;
    for i in 0..4 { count += sample(i); }
    println!(count);
    println!(clock_ns() - start >= 8000000);
    let deadline = clock_ns() + 2000000;
    deadline_wait(deadline);
    println!(clock_ns() >= deadline);
    println!(deadline_wait(-9223372036854775807 - 1) < 0);
    sleep_us(0);
}`);
assert.deepEqual(samples, { status: 0, output: "10\ntrue\ntrue\ntrue\n", diagnostics: [] });

const delayed = run("fn main() { print!(1); sleep_us(25000); println!(2); }");
const immediate = await run("fn main() { println!(7); }");
assert.equal(immediate.output, "7\n");
assert.equal((await delayed).output, "12\n");
assert.equal((await run("fn main() { sleep_us(-1); }")).status, 4);
const failed = await run('fn main() { println!("before"); sleep_us(1); println!(1 / 0); }');
assert.equal(failed.status, 4);
assert.equal(failed.output, "before\n");
assert.match(failed.diagnostics[0].message, /division by zero/);

// Each loop fits the VM budget on its own. Together they exhaust it across a wait.
const bounded = await run(`fn main() {
    for i in 0..600000 { }
    sleep_us(1);
    for j in 0..600000 { }
}`);
assert.equal(bounded.status, 4);
assert.match(bounded.diagnostics[0].message, /step limit/);
console.log("Passed real timers, nested calls, independent evaluations, diagnostics and the resumed step limit.");
