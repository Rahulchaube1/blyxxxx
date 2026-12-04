const encoder = new TextEncoder();
const decoder = new TextDecoder();

export async function evaluate(module, source, run) {
  const bytes = encoder.encode(source);
  if (bytes.length > 256 * 1024) throw new Error("Source exceeds the 256 KiB editor limit.");
  const diagnostics = [];
  const chunks = [];
  let written = 0;
  const origin = performance.now();
  const nowNs = () => BigInt(Math.floor((performance.now() - origin) * 1e6));
  let wakeAt;
  const read = (ptr, len) => decoder.decode(new Uint8Array(instance.exports.memory.buffer, ptr, len));
  const instance = await WebAssembly.instantiate(module, { blyx: {
    output(ptr, len) {
      written += len;
      if (written > 64 * 1024) throw new Error("Program output exceeds 64 KiB.");
      chunks.push(read(ptr, len));
    },
    diagnostic(line, column, ptr, len) { diagnostics.push({ line, column, message: read(ptr, len) }); },
    clock_ns: nowNs,
    wake_at(deadline) { wakeAt = deadline; },
  }});
  const ptr = instance.exports.prepare(bytes.length);
  new Uint8Array(instance.exports.memory.buffer, ptr, bytes.length).set(bytes);
  let status;
  try {
    status = instance.exports.evaluate(run ? 1 : 0);
    while (status === 5) {
      let remaining = wakeAt - nowNs();
      while (remaining > 0n) {
        // Browser and Node timers accept at most a signed 32-bit delay in milliseconds.
        const delay = Math.min(Number((remaining + 999999n) / 1000000n), 2147483647);
        await new Promise(resolve => setTimeout(resolve, delay));
        remaining = wakeAt - nowNs();
      }
      status = instance.exports.resume();
    }
  } catch (error) {
    status = 4;
    diagnostics.push({ line: 0, column: 0, message: error.message });
  }
  return { status, output: chunks.join(""), diagnostics };
}
