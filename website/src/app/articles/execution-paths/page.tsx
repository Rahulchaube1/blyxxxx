import { readFileSync } from "node:fs";
import { join } from "node:path";
import StructuredData from "@/components/StructuredData";
import { programLink } from "@/lib/shared-program";
import { pageMetadata } from "@/lib/metadata";
import { guideLink, repository, website } from "@/lib/site";
import styles from "../articles.module.css";

const path = "/articles/execution-paths";
const asset = (file: string) => path + "/" + file;
const title = "How Blyx 0.4.0 runs your code";
const description = "Follow one program through the Blyx 0.4 bytecode VM, its two native backends and the self-hosted Direct 0.6 compiler. Compare measured build times, execution times and output sizes.";
const base = pageMetadata(title, description, website + path, {
    url: website + asset("execution-times.png"), alt: "Process timings for two recursive programs on Linux x86-64",
});
export const metadata = { ...base, openGraph: { ...base.openGraph, type: "article" as const, publishedTime: "2026-12-05" } };
export const dynamic = "force-static";

type Timing = { samples_ms: number[]; median_ms: number };
type Report = {
    cli_commit: string; direct_commit: string; workflow_run: string; harness_commit: string; cpu: string; system: string;
    cpu_features: string[]; python: string; rustc: string;
    sha256: { three_bootstrap_stages: string[] }; deadline_lateness_ns: number[];
    process_fib22: Record<string, Timing>; process_fib35: Record<string, Timing>;
    build_fib22: Record<string, Timing>; rebuild_previous_compiler: Record<string, Timing>;
    binary_bytes_fib22: Record<string, number>;
    vector: { width: number; passes: number; exact_checksum: number; process: Record<string, Timing> };
};
const number = new Intl.NumberFormat("en-US");
const ms = (v: number) => v.toFixed(2) + " ms";
const names = [
    ["hosted_direct", "Hosted CLI, direct backend"],
    ["hosted_rustc", "Hosted CLI, rustc backend"],
    ["self_previous", "Blyx Direct 0.5.0"],
    ["self_current", "Blyx Direct 0.6.0"],
];

function Figure({ file, alt, children }: { file: string; alt: string; children: React.ReactNode }) {
    return <figure className={styles.figure}><a href={asset(file)}><img src={asset(file)} alt={alt} /></a><figcaption>{children}</figcaption></figure>;
}

export default function Article() {
    const data: Report = JSON.parse(readFileSync(join(process.cwd(), "public", path, "linux-x64.json"), "utf8"));
    const run = repository + "/actions/runs/" + data.workflow_run;
    const src = repository + "/tree/" + data.cli_commit;
    const selfSrc = repository + "/blob/" + data.direct_commit + "/compiler/blyxc/bootstrap/compiler.blyx";
    const studySource = repository + "/tree/" + data.harness_commit + "/tools/benchmarks/execution-paths";
    const vm = data.process_fib22;
    const bootstrap = data.rebuild_previous_compiler;
    const waits = [...data.deadline_lateness_ns].sort((a, b) => a - b);
    const statusSource = readFileSync(join(process.cwd(), "public", path, "read-status.blyx"), "utf8");
    const us = (n: number) => (n / 1000).toFixed(2) + " µs";
    return <main className={"wrap " + styles.body}><article>
        <StructuredData data={{ "@context": "https://schema.org", "@type": "TechArticle", headline: title, description,
            datePublished: "2026-12-05", author: { "@type": "Organization", name: "Blyx", url: website },
            mainEntityOfPage: website + path, image: website + asset("execution-times.png") }} />
        <a href="/articles">← Engineering articles</a>
        <header><p className={styles.byline}><time dateTime="2026-12-05">5 December 2026</time> · Blyx language release</p>
            <h1>{title}</h1>
            <p className={styles.dek}>One short Blyx program prints 17,711. How long does it take to edit and run? How small can its executable be? And which build would you keep if the program had to do more work?</p>
        </header>
        <p>Working with the newer compiler? <a href="/articles/native-vectors">Read the Blyx 0.5.0 native vector study and see its release posters</a>.</p>
        <nav className={styles.contents} aria-label="Article sections"><a href="#syntax">Language changes</a><a href="#run">Run from source</a><a href="#build">Build an executable</a><a href="#time">Measure a deadline</a><a href="#reproduce">Reproduce the study</a></nav>

        <h2 id="syntax">Track the status codes you actually saw</h2>
        <p>Suppose a device uses −1 for a missing reading and sends nonnegative codes for valid states. This small program visits the inclusive range from −1 to 2, prints a label for each code and remembers the valid codes in the bits of one integer. A signed range, a negative match arm and compound bitwise assignment express the whole rule.</p>
        <pre><code>{statusSource.trimEnd()}</code></pre>
        <p>The labels are <samp>missing</samp>, <samp>ready</samp>, <samp>queued</samp> and <samp>queued</samp>. The final line is <samp>7</samp>. Codes 0, 1 and 2 set bits worth 1, 2 and 4. The condition keeps the missing-value sentinel out of the shift. Run it in your browser or download the file and run <code>blyxc run read-status.blyx</code>. <a href={programLink(website, "branch-count", statusSource, "")}>Open this exact program in the playground</a> · <a href={asset("read-status.blyx")} download>Download the source</a>.</p>

        <h2 id="run">Start with an answer you can check</h2>
        <p>Each Fibonacci number is the sum of the preceding two, beginning with 0 and 1. The recursive definition below makes many small calls. Each call does little arithmetic, so looking up a local variable or returning to the caller can account for a large share of execution time.</p>
        <pre><code>{readFileSync(join(process.cwd(), "public", path, "fibonacci.blyx"), "utf8").trimEnd()}</code></pre>
        <p>Save it as <code>fib.blyx</code> and run <code>blyxc run fib.blyx</code>. The 0.3.0 interpreter visited the syntax tree while the program ran. Version 0.4.0 translates the parsed file into bytecode, assigns local variables numbered slots and dispatches instructions in a virtual machine. A variable used in a loop can reuse the same slot on each iteration.</p>
        <p>On our Linux runner, the median time from launching the previous CLI to collecting its output was <strong>{ms(vm.ast_previous.median_ms)}</strong>. The bytecode CLI took <strong>{ms(vm.bytecode_current.median_ms)}</strong>. Running the same recursive algorithm with CPython {data.python} took {ms(vm.cpython.median_ms)}. All three timings include process startup. A service that stays running would need a different measurement.</p>
        <Figure file="execution-times.png" alt="Nine observations and a median for each path, with separate panels for fib(22) and fib(35).">Each open dot is one process and each diamond is the median. The lower panel uses a logarithmic time scale. It uses a larger input so recursive execution accounts for more of the elapsed time.</Figure>

        <h2 id="build">Choose what happens at build time</h2>
        <p>The hosted CLI has two backends. On Linux x86-64, <code>--backend direct</code> can emit an ELF executable for supported scalar programs. The wider <code>--backend rustc</code> translates Blyx to Rust and uses the installed compiler and linker. The default <code>auto</code> tries the available direct route and can fall back for features such as numerical vectors and project imports.</p>
        <pre><code>{"blyxc build fib.blyx --backend direct -o fib-direct\n./fib-direct\nblyxc build fib.blyx --backend rustc -o fib-rustc\n./fib-rustc"}</code></pre>
        <p>There is also a separate, self-hosted compiler, <strong>Blyx Direct</strong>. Its scanner, checks, executable writer and x86-64 instruction emitter are written in Blyx. It produces a Windows x64 executable on Windows or a Linux x64 executable on Linux. The hosted CLI and this compiler have different implementations and supported inputs. Both direct paths built the test program with an empty <code>PATH</code>.</p>
        <div className={styles.data}><table><caption>Same source, same machine. Build and run columns show medians of nine processes.</caption><thead><tr><th scope="col">Compiler</th><th scope="col">Build fib(22)</th><th scope="col">Executable bytes</th><th scope="col">Run fib(35)</th></tr></thead><tbody>
            {names.map(([key, label]) => <tr key={key}><th scope="row">{label}</th><td>{ms(data.build_fib22[key].median_ms)}</td><td>{number.format(data.binary_bytes_fib22[key])}</td><td>{ms(data.process_fib35[key].median_ms)}</td></tr>)}
        </tbody></table></div>
        <p>For the larger input, the hosted direct executable took {ms(data.process_fib35.hosted_direct.median_ms)} and the rustc-backed executable took {ms(data.process_fib35.hosted_rustc.median_ms)} to print 9,227,465. Building an executable and executing it exercise different parts of the toolchain. The table lets you weigh both costs when deciding how to run your own program.</p>

        <h2 id="bootstrap">Ask the compiler to build a compiler</h2>
        <p>A compiler writes an executable one instruction at a time. Writing every generated byte through an operating-system call makes the cost of those calls part of nearly every instruction. Direct 0.6.0 collects output for a named file in a 4 KiB buffer. Its emitter can also encode small integer operands in instructions and combine comparisons with their conditional jumps.</p>
        <p>To keep the input identical, we gave Direct 0.5.0 and 0.6.0 the complete <em>0.5.0</em> compiler source. The median build took {ms(bootstrap.self_previous.median_ms)} with the old compiler and {ms(bootstrap.self_current.median_ms)} with the new one. We checked the version printed by every output. We then used each rebuilt compiler to produce and run the Fibonacci executable.</p>
        <Figure file="build-times.png" alt="Two panels compare compile latency for a short program and for the previous compiler’s complete source.">The upper panel uses a logarithmic scale to include the external rustc invocation. The lower panel uses a linear scale. In both panels we stopped timing at compiler exit, before executing the newly written file.</Figure>
        <p>Buffering also changes what a user can observe. A program that writes <samp>A</samp> to standard output, <samp>B</samp> to standard error and <samp>C</samp> to standard output should print <samp>ABC</samp> when the streams share a destination. An early build printed <samp>BAC</samp>, and a bounds error could hide a byte written just before the error. The release buffers named output files and preserves immediate byte writes on inherited streams. Regression tests exercise both cases. <a href={selfSrc}>Read the released compiler source</a>.</p>
        <p>We also used the previous published compiler to build the new source three times in succession. The second and third executable had the same SHA-256 digest. On this runner it begins <code>{data.sha256.three_bootstrap_stages[2].slice(0, 16)}</code>. The raw record contains all three digests and the checksum of the seed archive. An independent Linux run rebuilt the compiler in an isolated filesystem. <a href={repository + "/tree/cc11481/tools/benchmarks/direct-060"}>Inspect the Linux and Windows verification records</a>.</p>

        <h2>What changes for numerical code?</h2>
        <p>The runtime adds vector arithmetic and CPU-specific reductions. We alternated two buffers of {data.vector.width} floating-point coordinates for {number.format(data.vector.passes)} passes, adding a dot product and a squared distance on every pass. The inputs were small integers represented as binary64 numbers, so a separate Python calculation using exact integer arithmetic could check the final sum of <strong>{number.format(data.vector.exact_checksum)}</strong>.</p>
        <p>The 0.3.0 executable took {ms(data.vector.process.previous.median_ms)} and the 0.4.0 executable took {ms(data.vector.process.current.median_ms)}. Both came from the rustc-backed native route. These are whole-process measurements, including buffer handling and startup. The benchmark recorded {data.cpu_features.length ? data.cpu_features.join(" and ").toUpperCase() + " support on the runner" : "a CPU with scalar fallback"}.</p>
        <p>The repository also contains work on actor scheduling, timers, matrix operations, a ring buffer and the BIR optimizer. These are host-runtime and compiler components. The commands above exercise the public Blyx language drivers. Standalone timing results for actors, tensor multiplication and the optimizer would require their own workloads. <a href={src + "/library"}>Inspect the runtime and standard library</a> · <a href={src + "/compiler/blyx_bir"}>Read the BIR passes</a>.</p>

        <h2 id="time">What does a one-millisecond deadline mean?</h2>
        <p><code>clock_ns()</code> reads a monotonic clock. Add 1,000,000 nanoseconds to obtain a target one millisecond in the future, pass it to <code>deadline_wait</code>, then read the clock again. The difference between the second reading and the target measures how late the program regained control. It includes operating-system scheduling, the return from the wait and execution of the clock call.</p>
        <pre><code>{readFileSync(join(process.cwd(), "public", path, "deadlines.blyx"), "utf8").trimEnd()}</code></pre>
        <p>Across {waits.length} consecutive waits in the native bytecode VM, median lateness was {us((waits[31] + waits[32]) / 2)}. The 95th percentile was {us(waits[60])} using nearest rank. The largest observation was {us(waits[63])}. This sample describes the scheduler on one hosted machine. A timing requirement for a device needs measurements on that device under its intended load.</p>
        <Figure file="deadline-error.png" alt="Wake-up lateness in microseconds for 64 individual one-millisecond deadlines.">Points appear in execution order. The dashed line is the median. The interval is relative to each new request, so a late wake-up does not move the target for an earlier observation.</Figure>
        <p>Try two smaller examples. <a href="/play?example=timed-samples">Timed samples</a> waits for four deadlines and records completion in a bit mask. <a href="/play?example=branch-count">Branch count</a> classifies eight simulated delays into groups of three, three and two. Browser timer resolution and scheduling depend on the browser and whether the tab is active.</p>

        <h2 id="reproduce">Repeat the measurements</h2>
        <p>The runner used {data.cpu}, {data.system}, {data.rustc} and CPython {data.python}. Every timing series starts two warm-up processes, rotates the order of the competing paths and retains all nine subsequent observations. Every execution checks its output. The clock experiment records individual waits from a single process. All Python timings shown here were executed for the stated inputs.</p>
        <div className="actions"><a href={asset("linux-x64.json")} download>Download every sample (JSON)</a><a href={run}>Read the benchmark job</a><a href={studySource}>Run the measurement script</a><a href={asset("fibonacci.blyx")} download>Download fib.blyx</a></div>
        <p><a href="/download">Get the compilers</a> · <a href={guideLink("native-builds")}>Follow the native build guide</a> · <a href={repository + "/commit/cdf9582ad82f1f2650e34162a4b5ca588ae2d298"}>Read the original language update</a>.</p>
    </article></main>;
}
