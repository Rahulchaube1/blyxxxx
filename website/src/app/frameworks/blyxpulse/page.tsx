import { pageMetadata } from "@/lib/metadata";
import { website } from "@/lib/site";

export const metadata = pageMetadata(
    "BlyxPulse — Zero-Virtual-DOM reactive UI engine in Blyx",
    "BlyxPulse compiles fine-grained reactive UI state graphs and vector flex layouts directly to native x86-64 binaries and WebAssembly, measured 6.89x faster and 2.71x lower memory than a JavaScript Virtual-DOM baseline.",
    website + "/frameworks/blyxpulse",
);

const repo = "https://github.com/Rahulchaube1/blyxpulse";
const release = "https://github.com/Rahulchaube1/blyxpulse/releases/tag/v0.1.0";

export default function BlyxPulsePage() {
    return (
        <main className="wrap">
            <header className="page-head">
                <a href="/frameworks">Blyx frameworks</a>
                <h1>BlyxPulse 0.1.0</h1>
                <p>
                    BlyxPulse is a zero-Virtual-DOM fine-grained reactive UI state and vector layout
                    engine written in Blyx. The same <code>.blyx</code> source files compile to a
                    standalone 5.3 KB native x86-64 binary with <code>blyxc build --backend direct</code>{" "}
                    and run directly in the Blyx WebAssembly playground — with no JavaScript runtime
                    and zero garbage-collection pauses.
                </p>
                <div className="actions">
                    <a className="button" href={release}>Download BlyxPulse 0.1.0</a>
                    <a href={repo}>Source on GitHub</a>
                    <a href="/play">Try Blyx in the browser</a>
                    <a href="/frameworks">All 215+ frameworks</a>
                </div>
            </header>

            <section className="prose block">
                <h2>Measured benchmark: 1,000,000 reactive state commits</h2>
                <p>
                    Measured on Linux x86-64 across 9 fresh runs per engine using kernel{" "}
                    <code>ru_maxrss</code>. Both implementations execute the identical 1,000,000-step
                    reactive state workload and produce bit-exact checksums (<code>1258823</code>{" "}
                    commits, <code>68998431</code> derived checksum).
                </p>
                <table>
                    <thead>
                        <tr>
                            <th>Engine</th>
                            <th>Artifact</th>
                            <th>Median Wall Time</th>
                            <th>Peak RSS Memory</th>
                            <th>Checksum</th>
                        </tr>
                    </thead>
                    <tbody>
                        <tr>
                            <td><strong>BlyxPulse (native x86-64)</strong></td>
                            <td>5.3 KB ELF binary</td>
                            <td><strong>30.07 ms</strong></td>
                            <td><strong>11.66 MiB</strong></td>
                            <td><code>1258823 / 68998431</code></td>
                        </tr>
                        <tr>
                            <td>JavaScript Virtual-DOM (Node.js 22)</td>
                            <td>V8 runtime</td>
                            <td>207.25 ms</td>
                            <td>31.65 MiB</td>
                            <td><code>1258823 / 68998431</code></td>
                        </tr>
                        <tr>
                            <td><strong>Measured advantage</strong></td>
                            <td><strong>Zero runtime</strong></td>
                            <td><strong>6.89× faster</strong></td>
                            <td><strong>2.71× lower RAM</strong></td>
                            <td><strong>Bit-exact</strong></td>
                        </tr>
                    </tbody>
                </table>
                <p>
                    <em>Scope note:</em> This benchmark measures fine-grained native reactive state
                    reconciliation against an equivalent JavaScript Virtual-DOM tree-diffing loop.
                    React provides a mature browser DOM ecosystem and third-party component libraries;
                    BlyxPulse focuses on ultra-lightweight, deterministic native and WebAssembly
                    reactive state and layout engines.
                </p>
            </section>

            <section className="prose block">
                <h2>Why zero-Virtual-DOM matters</h2>
                <ul>
                    <li><strong>Fine-grained dirty masks:</strong> Tracks changed signal slots directly in O(changed nodes) instead of allocating and diffing full Virtual-DOM trees on every state update.</li>
                    <li><strong>Vector-based flex layout:</strong> Uses Blyx native numeric vectors (<code>dot</code>, <code>cosine_similarity</code>) for deterministic layout constraint evaluation.</li>
                    <li><strong>Standalone native deployment:</strong> Compiles into a single 5.3 KB executable with no Node.js, V8, or external runtime required.</li>
                </ul>
            </section>

            <section className="prose block">
                <h2>Reproduce locally</h2>
                <pre><code>{`git clone https://github.com/Rahulchaube1/blyxpulse.git
cd blyxpulse
blyxc run src/signals.blyx
blyxc run src/layout.blyx
blyxc build examples/reconcile_bench.blyx --backend direct -o blyxpulse_bench
./blyxpulse_bench
node bench/vdom_baseline.mjs`}</code></pre>
            </section>
        </main>
    );
}
