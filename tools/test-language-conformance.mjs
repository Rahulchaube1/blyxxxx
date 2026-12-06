import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmod, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";
import { evaluate } from "../website/public/runtime/engine.mjs";

const { values } = parseArgs({ options: {
  cli: { type: "string" },
  wasm: { type: "string" },
  selfhost: { type: "boolean", default: false },
} });
if (!values.cli) throw new Error("Usage: node tools/test-language-conformance.mjs --cli PATH [--wasm PATH] [--selfhost]");
const cli = resolve(values.cli);
const wasm = await WebAssembly.compile(await readFile(values.wasm ||
  new URL("../website/public/runtime/blyx.wasm", import.meta.url)));
const corpus = new URL("../tests/conformance/0.5/", import.meta.url);
const cases = JSON.parse(await readFile(new URL("cases.json", corpus), "utf8"));

// Each generated call uses bounded i64 inputs. BigInt supplies exact signed division
// and bitwise arithmetic independently of each compiler's parser and code generator.
function integerCases() {
  let state = 0x42594c58;
  function next() {
    state = (Math.imul(1664525, state) + 1013904223) >>> 0;
    return BigInt(state);
  }
  const calls = [];
  const expected = [];
  for (let i = 0; i < 128; i++) {
    const a = next() - 0x80000000n;
    const b = next() - 0x80000000n;
    const c = next() % 1024n;
    calls.push(`println!(mix(${a}, ${b}, ${c}));`);
    expected.push(String(((a * 3n + b) ^ (c & 255n)) - a / (c + 1n)));
  }
  return {
    name: "generated-i64",
    source: "fn mix(a:i64,b:i64,c:i64)->i64 { ((a * 3 + b) ^ (c & 255)) - a / (c + 1) }\n" +
      `fn main() {\n${calls.join("\n")}\n}`,
    stdout: expected.join("\n") + "\n",
  };
}

function processResult(binary, args) {
  const result = spawnSync(binary, args, { encoding: "utf8", timeout: 30_000, windowsHide: true });
  if (result.error) throw result.error;
  if (result.signal) throw new Error(`${binary} stopped with ${result.signal}`);
  return { status: result.status, output: result.stdout.replaceAll("\r\n", "\n"), error: result.stderr };
}

function checkResult(fixture, engine, result, status) {
  assert.equal(result.status, status, `${fixture.name} (${engine}): ${result.error}`);
  assert.equal(result.output, fixture.stdout ?? "", `${fixture.name} (${engine}) stdout`);
}

const temp = await mkdtemp(join(tmpdir(), "blyx-conformance-"));
const suite = [...cases, integerCases()];
try {
  for (const fixture of suite) {
    const source = fixture.file ? await readFile(new URL(fixture.file, corpus), "utf8") : fixture.source;
    const file = join(temp, fixture.name + ".blyx");
    await writeFile(file, source);
    const status = fixture.failure === "syntax" ? 1 : fixture.failure ? 4 : 0;
    checkResult(fixture, "hosted VM", processResult(cli, ["run", file]), status);
    const web = await evaluate(wasm, source, true);
    checkResult(fixture, "WASM", { ...web, error: JSON.stringify(web.diagnostics) }, status);
    if (values.selfhost) {
      const out = join(temp, fixture.name + (process.platform === "win32" ? ".exe" : ""));
      const built = processResult(cli, ["build", file, "--backend", "selfhost", "-o", out]);
      if (fixture.failure === "syntax" || fixture.failure === "type") {
        assert.equal(built.status, 1, `${fixture.name}: native compiler should reject this source`);
        assert.ok(built.error.trim(), `${fixture.name}: missing compiler diagnostic`);
      } else {
        assert.equal(built.status, 0, `${fixture.name}: ${built.error}`);
        await chmod(out, 0o755);
        checkResult(fixture, "self-hosted native executable", processResult(out, []), status);
      }
    }
  }
} finally {
  await rm(temp, { recursive: true, force: true });
}
console.log(`Passed ${cases.length} conformance cases and 128 generated i64 comparisons on the CLI VM, WASM${values.selfhost ? " and self-hosted native code" : ""}.`);
