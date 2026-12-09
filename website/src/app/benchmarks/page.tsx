import { pageMetadata } from "@/lib/metadata";
import data from "../../../public/data/benchmarks.json";
import modelgate from "../../../public/data/modelgate-benchmark.json";
import linearfit from "../../../public/data/linearfit-benchmark.json";
import blyxtorch from "../../../public/data/blyxtorch-benchmark.json";
import workflows from "../../../public/data/workflow-benchmarks.json";
import stream from "../../../public/benchmarks/stream-060/samples.json";
import { repository, website } from "@/lib/site";
const languageLogos: Record<string, string> = {
    Blyx: "/favicon-192.png",
    C: "/benchmarks/logos/c.svg",
    Python: "/benchmarks/logos/python.svg",
};
export const metadata = pageMetadata(
    "Blyx performance benchmarks",
    "Compare measured compiler, runtime and package workloads. See the commands, inputs and hardware behind each Blyx benchmark.",
    website + "/benchmarks",
);
export default function Benchmarks() {
    return (
        <main className="wrap">
            <header className="page-head">
                <h1>Performance measurements</h1>
                <p>
                    Each study names the release tested. Compare full-process times for command-line use and inner-loop times for work inside a running application.
                </p>
            </header>
            <section className="prose block" id="stream-score">
                <h2>Scoring a million four-channel readings</h2>
                <p>Each row supplies four changing values to a dot product. Both native Blyx programs printed the same total of 55,000,000. Reusing temporary vector storage in the function frame reduced peak memory on this Windows x64 workload.</p>
                <div className="table-box"><table>
                    <caption>Median of nine fresh processes per build on an Intel Core i5-12450H</caption>
                    <thead><tr><th scope="col">Self-hosted compiler build</th><th scope="col">Peak working set</th><th scope="col">Elapsed time</th></tr></thead>
                    <tbody>
                        <tr><th scope="row">Before the change · 6f74262</th><td>66.84 MiB</td><td>61.80 ms</td></tr>
                        <tr><th scope="row">With temporary vector reuse</th><td>5.77 MiB</td><td>39.09 ms</td></tr>
                    </tbody>
                </table></div>
                <p>The compiler can reuse storage for short vector literals consumed directly by a numerical reduction. The example includes input generation and process startup. Compilation takes place before timing.</p>
                <div className="actions"><a href={repository + "/blob/blyx-main/examples/numerics/stream_score.blyx"}>Read the Blyx program</a><a href={repository + "/tree/blyx-main/tools/benchmarks/stream-score"}>Reproduce the benchmark and inspect all samples</a></div>
            </section>
            <section className="prose" id="meter-stream">
                <h2>Process ten million meter readings</h2>
                <p>A simulated meter advances by 37 on a 1,024-position dial. Each program generates the same readings, counts jumps larger than 500 and sums the absolute changes. It keeps only the previous reading and running totals. Input generation is timed. There is no sensor I/O or input array.</p>
                <div className="table-box"><table>
                    <caption>Fresh-process wall time and peak resident memory on Linux x86-64 under WSL2</caption>
                    <thead><tr><th scope="col">Readings</th><th scope="col">Implementation</th><th scope="col">Median elapsed</th><th scope="col">Median peak RSS</th></tr></thead>
                    <tbody>{stream.runs.map(row => (
                        <tr key={row.readings + row.implementation}>
                            <td>{row.readings.toLocaleString("en-US")}</td>
                            <th scope="row">
                                <span style={{ display: "inline-flex", alignItems: "center", gap: "0.5rem" }}>
                                    {languageLogos[row.implementation] && <img src={languageLogos[row.implementation]} alt="" width={24} height={24} style={{ objectFit: "contain" }} />}
                                    {row.implementation}
                                </span>
                            </th>
                            <td>{row.median_ms.toFixed(2)} ms</td>
                            <td>{row.median_rss_kib.toLocaleString("en-US")} KiB</td>
                        </tr>
                    ))}</tbody>
                </table></div>
                <p>The C executable was fastest at both sizes. The self-hosted Blyx executable had the smallest measured resident footprint. Python used a scalar CPython loop. These results describe a single-threaded integer workload. The C executable loads glibc through the Linux dynamic loader, while the self-hosted Blyx executable is statically linked with no dynamic section, which helps explain the 1,700 KiB and 392 KiB process footprints, although peak RSS alone cannot isolate the cost of glibc.</p>
                <p>{stream.blyxc} with the selfhost backend, {stream.cc}, and CPython {stream.python} ran on one logical CPU of the {stream.cpu}. Each implementation had one warm-up, seven timed launches in shuffled order, and three separate GNU time memory runs. Compilation finished before timing. Every launch checked both integers against a closed-form result.</p>
                <p>Download the four source files together and run <code>python3 measure.py /absolute/path/to/blyxc</code> on x86-64 Linux with the stable compiler bundle, a C compiler and GNU time.</p>
                <div className="actions"><a href="/benchmarks/stream-060/samples.json">Raw observations</a><a href="/benchmarks/stream-060/meter.blyx">Blyx source</a><a href="/benchmarks/stream-060/meter.c">C source</a><a href="/benchmarks/stream-060/meter.py">Python source</a><a href="/benchmarks/stream-060/measure.py">Measurement script</a></div>
            </section>
            <section className="prose" id="iris-measurements">
                <h2>Four reductions on UCI Iris measurements</h2>
                <p>The same 150-row input runs in Blyx, Rust, Julia and NumPy. The experiment checks every result and separates build time, startup, numerical work and peak memory.</p>
                <div className="actions"><a href="/articles/iris-field-study">Read the timing table and inspect the graph →</a><a href="https://github.com/Blyx-lang-space/blyx-benchmarks">Reproduce the benchmark</a></div>
            </section>
            <section className="prose" id="native-vectors">
                <h2>Four vector operations on 4,096 doubles</h2>
                <p>The Blyx 0.5.0 release study measures seven fresh launches of each native executable, checks every result and records 64 deadline observations on Linux x86-64. The data includes compiler flags and a plain Python reference.</p>
                <div className="actions"><a href="/articles/native-vectors#measurements">Inspect the graph and methodology →</a><a href="/articles/native-vectors/linux-x64.json">Download the samples</a></div>
            </section>
            <section className="prose" id="execution-paths">
                <h2>Bytecode, native builds and clock deadlines</h2>
                <p>Compare nine process timings per compiler path, check the sizes of four executables and inspect 64 deadline observations. Every timed program was checked against its expected output on the same Linux x86-64 runner.</p>
                <a href="/articles/execution-paths">Read the 0.4.0 study and download the raw data →</a>
            </section>
            <section className="prose" id="direct-050">
                <h2>Stack space and ten million loop iterations</h2>
                <p>For a function with 512 successive blocks, Direct 0.4.0 reserved 4,104 bytes of stack space and Direct 0.5.0 reserved 16. Both executables printed 4,608. A separate range-loop benchmark took a median of 123.06 ms on Windows x64 and 14.21 ms on Linux x64 under WSL 2.</p>
                <a href="/articles/range-windows#storage">Read the two experiments, individual measurements and reproduction method →</a>
            </section>
            <section className="prose" id="direct-040">
                <h2>Compiling a function with 384 local fields</h2>
                <p>Across nine timed builds, Direct 0.4.0 took a median of 286.815 ms on Windows and 83.246 ms on Linux under WSL2. Direct 0.3.0 took 435.483 and 256.397 ms respectively. Both compilers produced identical executables on each platform. The 768-rule Windows control took 5.1% longer with 0.4.0.</p>
                <a href="/articles/matching-status#timings">Compare all four workloads, download the samples and reproduce the builds →</a>
            </section>
            <section className="prose block">
                <h2>Native compiler build times</h2>
                <p>Compare Blyx Direct 0.1.0 and 0.2.0 on the same three source files. Each sample starts a fresh compiler process and writes a new executable. <a href="/articles/direct-compiler-02">Measurements, output sizes and reproduction commands →</a></p>
            </section>
            <section id="workflows" className="prose block">
                <h2>Audio metering and calendar operations</h2>
                <p>Warbler measured peak, energy and clipping on a 64-sample frame with a varying threshold. Its CPython reference used one loop. Robin calculated the day number, weekday, day of year and month length. Its reference used Python’s datetime and calendar modules.</p>
                <div className="table-box"><table>
                    <caption>Median elapsed milliseconds for {workflows.iterations.toLocaleString("en-US")} calls per process</caption>
                    <thead><tr><th scope="col">Workflow</th><th scope="col">Native Blyx</th><th scope="col">CPython reference</th></tr></thead>
                    <tbody>{workflows.workloads.map((w) => <tr key={w.slug}>
                        <th scope="row"><a href={"/packages/" + w.slug}>{w.slug === "warbler" ? "Warbler" : "Robin"}</a></th>
                        <td>{w.medianMs.blyx} ms</td><td>{w.medianMs.python} ms</td>
                    </tr>)}</tbody>
                </table></div>
                <p>{workflows.system}, {workflows.blyxc}, CPython {workflows.python}. After {workflows.warmupPairs} warm-up pairs, the harness alternated launch order for {workflows.measuredRuns} measured pairs and checked each output checksum. Timings include process startup and the batch. Both references receive valid inputs. Installation and compilation finish before timing begins.</p>
                <div className="actions"><a href={repository + "/blob/blyx-main/tools/bench-ecosystem.py"}>Reproduce both workloads</a><a href="/data/workflow-benchmarks.json">All timings and environment</a></div>
            </section>
            <section id="blyxtorch" className="prose">
                <p><a href="/articles/blyxtorch-portable-training">BlyxTorch 0.4 training and checkpoint benchmarks, including CPU and Intel GPU measurements →</a></p>
                <h2>Score a small neural network on {blyxtorch.rows.toLocaleString("en-US")} rows</h2>
                <p>BlyxTorch and CPU PyTorch loaded the same 17 weights, read a numerical CSV and returned the mean binary cross-entropy for a two-input, four-hidden-unit classifier. The harness checked every result. All implementations used one CPU thread on the same Windows x64 machine.</p>
                <div className="card table-box"><table>
                    <caption>{blyxtorch.framework} scoring study · median milliseconds across {blyxtorch.measured_runs} measured runs after {blyxtorch.warmups} warm-ups</caption>
                    <thead><tr><th scope="col">Implementation and timing boundary</th><th scope="col">Median</th><th scope="col">Range</th></tr></thead>
                    <tbody>{blyxtorch.timings.map((r) => (
                        <tr key={r.name}><th scope="row">{r.name}</th><td>{r.median_ms}</td><td>{Math.min(...r.samples_ms)}–{Math.max(...r.samples_ms)}</td></tr>
                    ))}</tbody>
                </table></div>
                <p>Fresh runs include process startup and, for Python, library imports. The warm PyTorch run uses an existing interpreter and a vectorized batch. All three include reading the checkpoint and CSV. Training, GPU execution and larger networks need separate measurements.</p>
                <p>Every BlyxTorch observation in this study started a new process. A comparison of steady-state inference would need both models loaded, the same inputs already in memory and repeated forward passes timed inside each process.</p>
                <p>{blyxtorch.framework} · CPU PyTorch {blyxtorch.torch} · CPython {blyxtorch.python} · NumPy {blyxtorch.numpy}</p>
                <div className="actions">
                    <a href="/packages/blyxtorch">Get BlyxTorch</a>
                    <a href="https://github.com/Blyx-lang-space/blyxtorch/blob/v0.1.0/verification/bench_score.py">Benchmark source</a>
                    <a href="/data/blyxtorch-benchmark.json">Raw measurements and input hash</a>
                    <a href="https://github.com/Blyx-lang-space/blyxtorch/blob/v0.1.0/verification/parity.json">PyTorch gradient checks</a>
                </div>
            </section>
            <section id="linearfit" className="prose">
                <h2>Fit a one-feature regression on {linearfit.rows.toLocaleString("en-US")} rows</h2>
                <p>Each implementation fits the same ridge model and predicts at x = 7.5. The harness checks every reported value against an exact rational calculation. It runs on one Windows x64 host and rotates the order of the implementations.</p>
                <div className="card table-box"><table>
                    <caption>Wall time in milliseconds, median of {linearfit.samples} measured runs</caption>
                    <thead><tr><th scope="col">Implementation and timing boundary</th><th scope="col">Median</th><th scope="col">Range</th></tr></thead>
                    <tbody>{linearfit.results.map((r) => (
                        <tr key={r.name}><th scope="row">{r.name}</th><td>{r.median_ms}</td><td>{r.min_ms}–{r.max_ms}</td></tr>
                    ))}</tbody>
                </table></div>
                <p>The Blyx and standard-library Python commands include process startup, CSV parsing, fitting, prediction and JSON output. LinearFit 0.1.1 accumulates the training statistics in scalar variables for the whole file. The warm NumPy CSV run includes reading and fitting in an existing interpreter. The in-memory row times only fitting, prediction and JSON serialization after the arrays are loaded.</p>
                <p>{linearfit.linearfit} · CPython {linearfit.python} · NumPy {linearfit.numpy} · One BLAS thread. The input contains one integer feature and one target per row. File generation, imports for the warm NumPy runs and result checks happen outside the timers.</p>
                <pre>python tools/bench_linearfit.py --linearfit ./linearfit --previous-linearfit ./linearfit-v0.1.0</pre>
                <div className="actions">
                    <a href="/packages/linearfit">Get LinearFit</a>
                    <a href={repository + "/blob/blyx-main/tools/bench_linearfit.py"}>Benchmark source</a>
                    <a href="/data/linearfit-benchmark.json">Samples and file hashes</a>
                </div>
            </section>
            <section id="modelgate" className="prose">
                <h2>Evaluate 100,000 paired predictions</h2>
                <p>ModelGate 0.1.1 and a Python standard-library CSV implementation read the same labelled rows, computed classification and probability metrics, and returned the same release decision. Every timed run started a fresh process and wrote a JSON report.</p>
                <div className="card table-box">
                    <table>
                        <caption>Wall time on one Windows x64 host, in milliseconds</caption>
                        <thead><tr><th>Implementation</th><th>Median</th><th>Range</th></tr></thead>
                        <tbody>
                            {modelgate.results.map((r) => (
                                <tr key={r.name}>
                                    <th scope="row">{r.name}</th>
                                    <td>{r.median_ms}</td>
                                    <td>{r.min_ms}–{r.max_ms}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
                <p>The benchmark rotated the run order, discarded {modelgate.warmups} warm-ups per implementation and measured {modelgate.samples} runs each. Timing includes startup, file reads, calculation and JSON output. Data generation and report comparisons happen outside the timer. This measures CPU evaluation of an unquoted numeric CSV. Training, GPU execution and dataframe engines are separate workloads.</p>
                <p>To reproduce it, download the ModelGate release, extract it and run the harness from the Blyx repository. Use <code>--extra-python</code> to add another Python interpreter.</p>
                <pre>python tools/bench_modelgate.py --modelgate ./modelgate</pre>
                <div className="actions">
                    <a href={repository + "/blob/blyx-main/tools/bench_modelgate.py"}>Benchmark source</a>
                    <a href="/data/modelgate-benchmark.json">Samples and file hashes</a>
                    <a href="/packages/modelgate">Get ModelGate →</a>
                </div>
            </section>
            <h2 className="block">Compute Fibonacci(22)</h2>
            <p>Each run starts a new process and checks for the result 17711.</p>
            <div className="card table-box">
                <table>
                    <caption>
                        Elapsed time across nine runs after two warm-ups
                    </caption>
                    <thead>
                        <tr>
                            <th>Runtime</th>
                            <th>Median</th>
                            <th>Range</th>
                        </tr>
                    </thead>
                    <tbody>
                        {data.results.map((r) => (
                            <tr key={r.name}>
                                <th>{r.name}</th>
                                <td>{r.median_ms} ms</td>
                                <td>
                                    {r.min_ms}–{r.max_ms} ms
                                </td>
                            </tr>
                        ))}
                    </tbody>
                </table>
            </div>
            <div className="prose block">
                <section>
                    <h2>Environment and method</h2>
                    <p>
                        {data.os} · {data.cpu}
                        <br />
                        {data.blyxc} · {data.rustc} · Python {data.python}
                    </p>
                    <p>
                        Compilation happens before measurement. Timing includes
                        process startup. This workload measures command-line
                        latency on one host.
                    </p>
                    <div className="actions">
                        <a
                            href={
                                repository +
                                "/blob/blyx-main/tools/bench_fibonacci.py"
                            }
                        >
                            Benchmark source
                        </a>
                        <a href="/data/benchmarks.json">Raw measurements</a>
                    </div>
                </section>
            </div>
        </main>
    );
}
