import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { Worker } from "node:worker_threads";
import { evaluate } from "../website/public/runtime/engine.mjs";

const runtime = await readFile(new URL("../website/public/runtime/blyx.wasm", import.meta.url));
const editorRuntime = await readFile(new URL("../editors/code/interpreter/blyx.wasm", import.meta.url));
assert.ok(editorRuntime.equals(runtime), "the shipped editor and playground must run the same VM");
// Prepare the same runtime directory the VSIX build gives its worker.
await import("../editors/code/scripts/prepare.cjs");
const wasm = await WebAssembly.compile(runtime);
const examples = JSON.parse(await readFile(new URL("../website/src/lib/samples.json", import.meta.url), "utf8"));
for (const sample of examples) {
  const source = await readFile(new URL("../" + sample.file, import.meta.url), "utf8");
  assert.equal(sample.code, source.replaceAll("\r\n", "\n"), sample.id + " source");
  const result = await evaluate(wasm, sample.code, true);
  assert.deepEqual(result, { status: 0, output: sample.expected, diagnostics: [] }, sample.id);
}
const {default: guides} = await import("../website/src/lib/guide-data.mjs");
const {default: releases} = await import("../website/src/lib/releases.json", {with: {type: "json"}});
assert.doesNotMatch(JSON.stringify(guides), /\{\{[a-zA-Z][a-zA-Z0-9]*\}\}/, "handbook release placeholders are resolved");
assert.ok(guides.some(guide => JSON.stringify(guide).includes(`Blyx ${releases.cli}`)), "handbook mirrors the public language release");
await readFile(new URL(`../website/src/app${releases.cliArticle}/page.tsx`, import.meta.url));
const tour = JSON.parse(await readFile(new URL("../website/src/lib/tour.json", import.meta.url), "utf8"));
assert.equal(tour.reduce((total, step) => total + step.minutes, 0), 15);
for (const step of tour) {
  assert.equal(step.code.split(step.find).length, 2, step.slug + " identifies a unique edit");
  for (const [code, output] of [[step.code, step.expected], [step.code.replace(step.find, step.replace), step.target]]) {
    assert.deepEqual(await evaluate(wasm, code, true), {status: 0, output, diagnostics: []}, step.slug);
  }
}
const catalog = JSON.parse(await readFile(new URL("../website/src/lib/packages.json", import.meta.url), "utf8"));
assert.equal(new Set(catalog.packages.map((p) => p.slug)).size, catalog.packages.length, "unique package slugs");
const packageArtwork = new Set();
const editorIds = new Set();
for (const p of catalog.packages) {
  assert.ok(["framework", "library"].includes(p.category), p.slug + " directory category");
  if (p.collection) {
    assert.equal(p.category, p.collection.family === p.slug ? "framework" : "library", p.slug + " collection role");
  }
  const demo = examples.find((e) => e.id === p.example);
  assert.equal(demo?.expected, p.output, p.slug + " documented output");
  assert.match(p.commit, /^[a-f0-9]{40}$/);
  assert.equal(p.release, p.repository + "/releases/tag/v" + p.version);
  assert.ok(p.program.startsWith("use vendor::" + p.slug + "::" + p.module + ";"), p.slug + " import");
  assert.ok(guides.some((g) => g.slug === p.guide), p.slug + " guide");
  const png = await readFile(new URL("../website/public" + p.logo, import.meta.url));
  assert.equal(png.subarray(0, 8).toString("hex"), "89504e470d0a1a0a", p.slug + " logo");
  const hash = createHash("sha256").update(png).digest("hex");
  assert.equal(p.logo, "/packages/" + p.slug + ".png?v=" + hash.slice(0, 12), p.slug + " current artwork URL");
  assert.ok(p.logoAlt?.trim(), p.slug + " artwork description");
  assert.ok(!packageArtwork.has(hash), p.slug + " must have its own artwork");
  packageArtwork.add(hash);
  if (p.category === "framework") {
    assert.match(p.editor.id, /^RahulChaube\.[a-z0-9-]+$/);
    assert.ok(!editorIds.has(p.editor.id), p.slug + " distinct editor extension");
    editorIds.add(p.editor.id);
    assert.ok(p.editor.vsix.endsWith("-" + p.editor.version + ".vsix"), p.slug + " editor download");
    assert.ok(p.editor.examplePrefix && p.editor.starter, p.slug + " editor starter");
  }
}
assert.equal(new Set(guides.map((guide) => guide.slug)).size, guides.length, "unique chapter URLs");
for (const guide of guides) {
  if (!guide.example) continue;
  const sample = examples.find((item) => item.id === guide.example);
  assert.ok(sample, guide.slug + " example");
  let solution = sample.code;
  for (const [from, to] of guide.exercise.edits) {
    assert.equal(solution.split(from).length, 2, guide.slug + " exercise must identify a unique edit");
    solution = solution.replace(from, () => to);
  }
  const result = await evaluate(wasm, solution, true);
  assert.deepEqual(result, { status: 0, output: guide.exercise.expected, diagnostics: [] }, guide.slug + " solution");
}
for (const [expr, status] of [["1e-2", 0], ["0b2", 1], ["1 / 0", 4], ["loop {}", 4]]) {
  assert.equal((await evaluate(wasm, "fn main() { println!(" + expr + "); }", true)).status, status);
}
assert.equal((await evaluate(wasm, "fn main() { loop {} }", false)).status, 0);
for (const [source, code, detail] of [
  ["use std::json; fn main() { json_pionter(\"{}\", \"\"); }", "E0101", "did you mean `json_pointer`?"],
  ['fn main() { println!(1 + "text"); }', "E0102", "expected a number, got str"],
]) {
  const failure = await evaluate(wasm, source, true);
  assert.equal(failure.status, 4);
  assert.ok(failure.diagnostics.some(({ message }) => message.includes(code) && message.includes(detail)));
}
const worker = new Worker(new URL("../editors/code/src/worker.mjs", import.meta.url), { workerData: { source: examples[0].code, run: true } });
const result = await new Promise((resolve, reject) => { worker.once("message", resolve); worker.once("error", reject); });
assert.deepEqual(result, { status: 0, output: "2\n10\n", diagnostics: [] });
const timerSample = examples.find(sample => sample.id === "timed-samples");
const timerWorker = new Worker(new URL("../editors/code/src/worker.mjs", import.meta.url), { workerData: { source: timerSample.code, run: true } });
const timed = await new Promise((resolve, reject) => { timerWorker.once("message", resolve); timerWorker.once("error", reject); });
assert.deepEqual(timed, { status: 0, output: timerSample.expected, diagnostics: [] });
console.log(`Passed ${examples.length} example fixtures, ${guides.filter((g) => g.example).length} handbook solutions, ${tour.length} interactive tour exercises, WebAssembly checks, and editor worker execution.`);
