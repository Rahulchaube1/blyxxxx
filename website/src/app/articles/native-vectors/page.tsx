import { readFileSync } from "node:fs";
import { join } from "node:path";
import StructuredData from "@/components/StructuredData";
import { pageMetadata } from "@/lib/metadata";
import { guideLink, repository, website } from "@/lib/site";
import article from "../articles.module.css";
import styles from "./native-vectors.module.css";

const path = "/articles/native-vectors";
const file = (name: string) => path + "/" + name;
const title = "Compiling a vector program with Blyx 0.5.0";
const description = "Build a native numerical program with the compiler written in Blyx. Inspect the Linux and Windows bootstraps, six original posters and a reproducible vector benchmark.";
const release = repository + "/releases/tag/v0.5.0";
const submitted = "44b55d9690f1ebb3e371dccc79c5e40c5ed237af";
const source = repository + "/blob/v0.5.0/compiler/blyxc/bootstrap/compiler.blyx";
const experiment = repository + "/tree/5d02ba7cdcba017fc7a2a7745b13b072195dd364/tools/benchmarks/native-vectors-050";
const base = pageMetadata(title, description, website + path, {
    url: website + file("release-measurements.png"), alt: "Measured native vector process times and 64 Blyx deadline observations",
});
export const metadata = { ...base, openGraph: { ...base.openGraph, type: "article" as const, publishedTime: "2026-12-05" } };

const posters = [
    { name: "blyx_post_01_split", title: "Building and running", alt: "Split poster reporting 17.3 ms to compile and 45.8 ms to run the Blyx workload on the original machine.",
        caption: "Compile latency ends when the compiler writes the executable. Execution time starts when that executable launches. The two ratios in the poster compare different operations." },
    { name: "blyx_post_02_simd_chart", title: "Four vector operations", alt: "The original SIMD chart compares Blyx, C++, Go and Rust on 4,096 values across 10,000 passes.",
        caption: "Instruction selection, compiler flags and the number of passes over memory all affect the ordering. The experiment above includes a C++ run with relaxed floating-point rules and gives the flags for every compiled reference." },
    { name: "blyx_post_03_paper_scale", title: "What occupies the bytes?", alt: "Size illustration comparing a 5.2 KB sample application, a 96.7 KB compiler and selected Go, Rust and Python artifacts.",
        caption: "The 96.7 KB label measures the submitted Linux compiler. The other shapes represent particular application binaries and a Python installation. Compiler size, application size and installed runtime size answer different questions." },
    { name: "blyx_post_04_realtime_code", title: "When a deadline arrives", alt: "A Blyx loop schedules four deadlines and an illustrated trace compares timing jitter across runtimes.",
        caption: "The code spaces its targets two milliseconds apart. The drawn GC and GIL spikes are illustrative. The release experiment records every observed wake-up delay on Linux and makes the samples available below." },
    { name: "blyx_post_05_pure_blyx_hero", title: "A compiler that rebuilds itself", alt: "Self-hosting poster showing two identical 96,682-byte compiler generations with a SHA-256 prefix of 8da7779786327126.",
        caption: "This fingerprint identifies the submitted Linux revision. The same source produces a Windows PE with its own digest. The release compiler’s digest is recorded in the measurement file." },
    { name: "blyx_post_06_bento_matrix", title: "Reading the scorecard", alt: "Overview poster collecting vector time, compile time, ticker jitter, executable size and self-hosted compiler size.",
        caption: "The figures come from several programs. For example, 5.2 KB refers to a small application and the split poster gives 73 KB for its vector executable. Use the source, platform and build flags when comparing them." },
];

const implementations = [
    ["blyx", "Blyx", "Four built-in vector operations"],
    ["cpp", "C++", "GCC -O3 -march=native"],
    ["cpp_fast_math", "C++", "Same GCC flags plus -ffast-math"],
    ["rust", "Rust", "opt-level=3, target-cpu=native"],
    ["go", "Go", "go build"],
    ["python", "Python", "CPython loop over the two lists"],
];
type Run = {
    cpu: string; compiler_bytes: number; compiler_sha256: string; expected_checksum: number;
    median_ms: Record<string, number>; wall_ms: Record<string, number[]>;
    versions: Record<string, string>; ticker: { interval_ns: number; lateness_ns: number[] };
    fractional_blyx: { wall_ms: number[]; median_ms: number; observed_checksum: number; relative_tolerance: number };
};
const format = new Intl.NumberFormat("en-US");
const sample = `fn main() {
    let observation = [2.0, 3.0];
    let to_first = squared_distance(observation, [1.0, 1.0]);
    let to_second = squared_distance(observation, [5.0, 7.0]);
    println!(to_first);
    println!(to_second);
    println!(to_first < to_second);
}`;

export default function NativeVectors() {
    const data: Run = JSON.parse(readFileSync(join(process.cwd(), "public", "articles", "native-vectors", "linux-x64.json"), "utf8"));
    const waits = [...data.ticker.lateness_ns].sort((a, b) => a - b);
    const us = (value: number) => (value / 1000).toFixed(2) + " µs";
    return <main className="wrap"><article className={article.body}>
        <StructuredData data={{ "@context": "https://schema.org", "@type": "TechArticle", headline: title, description,
            author: { "@type": "Organization", name: "Blyx", url: website }, datePublished: "2026-12-05",
            mainEntityOfPage: website + path, image: [website + file("release-measurements.png"), ...posters.map(p => website + file(p.name + ".png"))] }} />
        <a href="/articles">← Engineering articles</a>
        <header><p className={article.byline}><time dateTime="2026-12-05">5 December 2026</time> · Blyx language release</p>
            <h1 className={styles.title}>{title}</h1>
            <p className={article.dek}>A program can choose the nearest of two points with three lines of arithmetic. On Windows and Linux x64, the compiler that turns those lines into machine code is itself a Blyx program.</p>
        </header>
        <nav className={article.contents} aria-label="In this article"><a href="#build">Build the example</a><a href="#bootstrap">Rebuild the compiler</a><a href="#measurements">Measurements</a><a href="#posters">Six posters</a></nav>

        <h2 id="build">Give the executable an answer to check</h2>
        <p>The observation is (2, 3). Its squared distance from (1, 1) is 1² + 2² = 5. The other candidate, (5, 7), gives 3² + 4² = 25. Squared distances preserve this ordering, so the program can choose a point without taking a square root.</p>
        <pre><code>{sample}</code></pre>
        <p>Save the program as <code>centroid.blyx</code>. In the extracted Linux x64 archive, run the commands below. The executable prints <samp>5</samp>, <samp>25</samp> and <samp>true</samp> on separate lines. On Windows x64, use <code>.\blyxc.exe</code>, name the output <code>centroid.exe</code> and run <code>.\centroid.exe</code>.</p>
        <pre><code>{"./blyxc build centroid.blyx --backend selfhost -o centroid\n./centroid"}</code></pre>
        <div className="actions"><a href="/download#language">Download Blyx 0.5.0</a><a href="/play?example=nearest-centroid">Run the example in the browser</a><a href={repository + "/blob/v0.5.0/examples/ml/nearest_centroid.blyx"}>Get the example source</a></div>

        <h2 id="bootstrap">What the compiler needs</h2>
        <p>The self-hosted backend reads Blyx source and writes the executable headers, machine instructions and program data. A prebuilt x64 compiler can compile this example with an empty <code>PATH</code>. Linux loads the ELF executable directly. Windows loads a PE executable and supplies operating-system functions through its system DLLs.</p>
        <p>The main <code>blyxc</code> driver also provides the bytecode VM and a Rust-backed build path for project imports and other supported targets. Apple silicon macOS can run the VM and use the Rust-backed native path. On Windows, select <code>--backend selfhost</code> explicitly for this build. The x64 archives include <code>blyxc-selfhost</code> and its Blyx source for developers who want to run or rebuild the compiler directly.</p>
        <p>For example, the vector emitter checks the CPU and operating system before selecting instructions. On a suitable x64 machine, built-ins can process several doubles per instruction with AVX2 and fused multiply-add. An SSE2 path serves machines without those features. The hosted Linux emitter also optimizes eligible tail calls and common integer divisions. <a href={repository + "/commit/b312f14ec835ce420a2e1d89c4aca19ddaf86683"}>Read the optimizer and kernel changes</a>.</p>
        <p>To check self-hosting, use one compiler generation to build the next, then compare the executable bytes. For the source revision pictured in the posters, two successive Linux generations matched at <strong>96,682 bytes</strong>, with SHA-256 beginning <code>8da7779786327126</code>. The corresponding Windows generations matched at <strong>94,720 bytes</strong>. The Linux compiler used for the release measurements is {format.format(data.compiler_bytes)} bytes and its SHA-256 begins <code>{data.compiler_sha256.slice(0, 16)}</code>. A fixed point demonstrates a reproducible rebuild for the given source, seed and target.</p>
        <div className="actions"><a href={repository + "/commit/" + submitted}>Original compiler revision</a><a href={source}>Released compiler source</a><a href={repository + "/tree/v0.5.0/tools/benchmarks/native-language-050"}>Windows and Linux verification records</a><a href={guideLink("native-builds")}>Native build guide</a></div>
        <p>Run <code>blyxc --version</code> to identify the main 0.5.0 release. The bundled helper keeps the existing <code>blyxc direct 0.6.0</code> banner for compatibility. The release checksum identifies its exact build.</p>
        <h3>Two numbers that changed the release</h3>
        <p>A check with <code>println!(1e-20)</code> exposed a formatting bug in the submitted compiler. It printed zero for a nonzero float. A second check asked for the cosine of two one-dimensional vectors pointing in opposite directions. The answer is −1 regardless of their lengths, yet intermediate products could overflow or underflow. The release corrects decimal output and scales extreme inputs during normalization. On each native platform, 538 decimal round trips and 22 additional cosine cases passed.</p>

        <h2 id="measurements">Time the same answers on the same machine</h2>
        <p>The submitted posters report 45.8 ms of vector work and a 17.3 ms build on their original system. The source commits explain the implementations. The timing information supplied with the posters consists of headline figures. For a comparison readers can reproduce, we ran the four named operations on a published input and recorded every sample.</p>
        <p>The two vectors contain 4,096 doubles. Each pass computes a dot product, squared distance, cosine similarity and sum, then swaps the vectors. The input pattern gives an exact checksum of <strong>{format.format(data.expected_checksum)}</strong> after 10,000 passes. The runner rejects any process that prints a different answer.</p>
        <figure className={article.figure}><a href={file("release-measurements.png")}><img src={file("release-measurements.png")} width="1428" height="1054" loading="lazy" alt="Individual fresh-process measurements for five native builds, followed by 64 observed Blyx deadline delays. The table gives the medians." /></a>
            <figcaption>Each circle is one native process. Diamonds mark the medians. The lower panel plots the delays observed by the Blyx program on the same host.</figcaption></figure>
        <div className={article.data}><table><caption>Elapsed time on {data.cpu}, x86-64 Linux under WSL 2</caption>
            <thead><tr><th scope="col">Implementation</th><th scope="col">Build or loop</th><th scope="col">Runs</th><th scope="col">Median</th></tr></thead>
            <tbody>{implementations.map(([id, name, method]) => <tr key={id}><th scope="row">{name}</th><td>{method}</td><td>{data.wall_ms[id].length}</td><td>{format.format(Number(data.median_ms[id].toFixed(2)))} ms</td></tr>)}</tbody>
        </table></div>
        <p>One compiler flag materially changed this comparison. On the same C++ source, GCC took {data.median_ms.cpp.toFixed(2)} ms with its ordinary floating-point rules and {data.median_ms.cpp_fast_math.toFixed(2)} ms with <code>-ffast-math</code>. Blyx took {data.median_ms.blyx.toFixed(2)} ms. Compiler settings belong next to any speed claim about this workload.</p>
        <p>The runner pinned each process to one logical CPU, warmed each program once and varied the order of timed runs. Elapsed time includes startup, input setup, calculation and printing. Blyx embeds vector literals and calls four built-ins. The references build their inputs at startup and combine the arithmetic in one traversal. The second GCC build permits floating-point reassociation. The Python entry runs a plain CPython loop. All command lines and tool versions are in the raw data.</p>
        <h3>Change the data and measure again</h3>
        <p>The first pair of vectors contains integer-valued doubles, chosen so that the checksum can be calculated exactly on paper. We kept the same loop and replaced the inputs with signed fractional values formed by dividing by 79 and 83. These reductions round as they accumulate. Blyx took a median of {data.fractional_blyx.median_ms.toFixed(2)} ms over seven launches on this second input, compared with {data.median_ms.blyx.toFixed(2)} ms on the first. All seven fractional checksums agreed with a reference using <code>math.fsum</code> and <code>math.hypot</code> to a relative tolerance of 2 × 10<sup>−11</sup>.</p>
        <h3 id="deadlines">How late was each wake-up?</h3>
        <p>A second Blyx program scheduled 64 absolute deadlines, two milliseconds apart, then read its monotonic clock immediately after each wait. Median lateness was {us((waits[31] + waits[32]) / 2)} and the largest observation was {us(waits[63])}. The kernel, scheduler and machine load influence these observations. Applications with a hard deadline need a worst-case bound on their target system.</p>
        <div className="actions"><a href={file("linux-x64.json")}>Download all timing samples (JSON)</a><a href={experiment}>Reproduce both experiments</a></div>

        <h2 id="posters">The six original posters</h2>
        <p>Open any poster for the original 2,160-pixel PNG. The captions identify which build, measurement or illustration each panel describes.</p>
        <div className={styles.gallery}>{posters.map(poster =>
            <figure key={poster.name} className={styles.poster}>
                <a href={file(poster.name + ".png")} aria-label={"Open original PNG: " + poster.title}>
                    <img src={file(poster.name + "-480.webp")} srcSet={file(poster.name + "-480.webp") + " 480w, " + file(poster.name + "-960.webp") + " 960w"}
                        sizes="(max-width: 680px) 88vw, 390px" width="2160" height="2160" loading="lazy" decoding="async" alt={poster.alt} />
                </a>
                <figcaption><strong>{poster.title}</strong>{poster.caption}</figcaption>
            </figure>)}</div>
        <p><a href={release}>Blyx 0.5.0 release and checksums</a> · <a href="/articles/execution-paths">Earlier study of the 0.4.0 bytecode VM and native backends</a></p>
    </article></main>;
}
