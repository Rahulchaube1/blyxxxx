import { readFileSync } from "node:fs";
import { join } from "node:path";
import StructuredData from "@/components/StructuredData";
import { pageMetadata } from "@/lib/metadata";
import { guideLink, repository, website, workflowRelease } from "@/lib/site";
import styles from "../articles.module.css";

const path = "/articles/range-windows";
const asset = (file: string) => path + "/" + file;
const read = (file: string) => readFileSync(join(process.cwd(), "public", path, file), "utf8");
const source = repository + "/tree/49e99d874a58b368567741144879d33e0773433c/tools/benchmarks/direct-050";
const study = pageMetadata("Where does the last window end?", "Build integer range loops with Blyx Direct 0.5.0, measure the stack a function reserves, and try resumable framework examples.", website + path, { url: website + asset("stack-frame.png"), alt: "Stack reservation for 512 successive blocks in two Blyx Direct compilers" });
export const dynamic = "force-static";
export const metadata = { ...study, openGraph: { ...study.openGraph, type: "article" as const, publishedTime: "2026-12-04" } };

type Loop = { median_ms: number };
type Measurement = { loops: { previous_while: Loop; current_while: Loop; current_for: Loop } };

export default function Article() {
    const timings = [
        { system: "Windows x64", file: "windows-x86_64.json" },
        { system: "Linux x64 under WSL 2", file: "linux-x86_64.json" },
    ].map(item => ({ ...item, ...JSON.parse(read(item.file)) as Measurement }));
    return <main className={"wrap " + styles.body}><article>
        <StructuredData data={{ "@context": "https://schema.org", "@type": "TechArticle", headline: study.title, description: study.description, datePublished: "2026-12-04", author: { "@type": "Organization", name: "Blyx", url: website }, mainEntityOfPage: website + path, image: website + asset("stack-frame.png") }} />
        <a href="/articles">← Engineering articles</a>
        <header><p className={styles.byline}><time dateTime="2026-12-04">4 December 2026</time> · Compiler and framework engineering</p>
            <h1>Where does the last window end?</h1>
            <p className={styles.dek}>You have 16 readings. A training window consumes four. Starting a window at row 12 uses the final reading exactly once. Starting at row 13 reads past the end. How do you write that boundary into a loop?</p>
        </header>
        <nav className={styles.contents} aria-label="Article sections"><a href="#ranges">Count the windows</a><a href="#storage">Reuse stack space</a><a href="#timings">Inspect the timings</a><a href="#frameworks">Run the frameworks</a></nav>
        <h2 id="ranges">Include the final valid start</h2>
        <p>Blyx Direct 0.5.0 accepts two spellings for a range of signed integers. <code>lo..hi</code> stops before <code>hi</code>. <code>lo..=hi</code> includes it. In the first function below, the last valid start is <code>rows - width</code>. A stride of four selects starts 0, 4, 8 and 12. A width greater than the available rows yields no windows.</p>
        <pre><code>{read("range-windows.blyx").trimEnd()}</code></pre>
        <p>Direct evaluates the two bounds once and gives the loop a read-only index. You can use <code>continue</code> to skip one iteration and <code>break</code> to leave a nested loop. The second loop in the example has one value, the largest possible signed 64-bit integer. A naïve increment after that value would overflow. Direct checks whether it reached the inclusive endpoint before attempting another increment.</p>
        <p>Extract the native compiler archive for your system, open its directory and run these commands on Linux x64. On Windows x64, use <code>.\blyxc.exe</code>, give the output an <code>.exe</code> suffix and run <code>.\windows.exe</code>.</p>
        <pre><code>{"./blyxc check examples/range-windows.blyx\n./blyxc build examples/range-windows.blyx -o windows\n./windows"}</code></pre>
        <p>The output has five lines. The first four are the window starts. The fifth is <code>9223372036854775807</code>. The example runs with the self-hosted Direct compiler. For the floating-point framework projects below, install the numerical CLI.</p>
        <div className="actions"><a href={asset("range-windows.blyx")} download>Download the example</a><a href={repository + "/releases/tag/direct-v0.5.0"}>Get Direct 0.5.0</a><a href={guideLink("native-builds")}>Native build handbook</a><a href={asset("empty-root.json")}>Offline compiler rebuild record</a></div>
        <h2 id="storage">What a local variable costs after its block ends</h2>
        <p>Consider one accumulator and 512 successive blocks. Every block declares one temporary, adds a value to the accumulator and ends. At any one point the function needs slots for the accumulator and the current temporary. Giving every declaration a distinct slot for the duration of the function makes the stack grow with the length of the source.</p>
        <figure className={styles.figure}><img src={asset("stack-frame.png")} width="1260" height="585" alt="For 512 successive blocks, Direct 0.4.0 reserves 4,104 stack bytes and Direct 0.5.0 reserves 16." /><figcaption>Bytes reserved when the generated function starts. Both programs print 4,608. Total application memory also includes the executable, runtime state and operating-system allocations.</figcaption></figure>
        <p>The earlier compiler reserved 16 bytes for one block, 264 for 32 blocks and 4,104 for 512. Direct 0.5.0 reserved 16 bytes in each case on Windows and Linux. A slot becomes available when its scope ends. A variable in an outer scope keeps its slot while an inner block is active. The regression suite checks both lifetimes.</p>
        <h2 id="timings">Time the same ten million additions</h2>
        <p>A second program sums <code>i &amp; 7</code> over ten million integers. All three versions print 35,000,000. After a warm-up, the harness rotated the launch order and started nine fresh processes for each version on each system. The timings include process startup and reading the output.</p>
        <figure className={styles.figure}><img src={asset("loop-times.png")} width="1305" height="652" alt="Nine elapsed-time observations per loop variant on Windows and WSL 2. The following table gives the medians." /><figcaption>The dots show run-to-run variation. The two panels use different time scales. Both environments ran on the same workstation.</figcaption></figure>
        <div className={styles.data}><table><caption>Median elapsed time in milliseconds</caption><thead><tr><th scope="col">System</th><th scope="col">0.4.0 while</th><th scope="col">0.5.0 while</th><th scope="col">0.5.0 for</th></tr></thead><tbody>{timings.map(t =>
            <tr key={t.file}><th scope="row">{t.system}</th><td>{t.loops.previous_while.median_ms.toFixed(2)}</td><td>{t.loops.current_while.median_ms.toFixed(2)}</td><td>{t.loops.current_for.median_ms.toFixed(2)}</td></tr>)}</tbody></table></div>
        <p>The Windows measurements cluster closely. The range loop has a lower median on the WSL 2 run. These observations cover this executable and workload. The raw records include all 54 samples, both compiler checksums and the sizes of the generated programs.</p>
        <div className="actions"><a href={asset(timings[0].file)}>Windows data</a><a href={asset(timings[1].file)}>Linux data</a><a href={source}>Benchmark method and reproduction command</a></div>
        <h2 id="frameworks">Three places where the boundary matters</h2>
        <p><strong>Replay after a restart.</strong> A Workbench application can checkpoint its next event offset along with its state. The Caption Review example accepts a report and records offset 1. The producer then sends a six-event window starting at zero. The framework skips the accepted report, processes five new events and records offset 6. Sending the whole window again leaves the offset at 6 and the action at <code>deliver_track</code>. This assumes the stream’s contents are immutable. A gap produces an explicit status so the caller can fetch the missing events. Keep separate cursors for independent streams.</p>
        <p><strong>Read a file after its columns move.</strong> A standalone framework can bind a tab-separated header once and project later records into the required field order. A producer can add a trace column or reorder its fields while the application reads them by name. The binding checks required columns and row width before passing a record to the existing calculation.</p>
        <p>Try it with Avocet, which calculates how much stock to reorder. The first sample row has ten units on hand and reservations for three and four. That leaves three units. To reach a target of eight when the supplier sells lots of four, order eight units. The projected stock after delivery is eleven. The second row changes both the reservations and the lot size. Run the sample from the extracted workflow collection.</p>
        <pre><code>{"./bin/avocet --batch-file examples/avocet/window_sample.tsv\n\n" + read("avocet-output.tsv").trimEnd()}</code></pre>
        <p>Read the output as the input line number, row status, available stock, unfilled reservations, order quantity and projected stock. Zero in the second column means the row passed. The 51 collection commands and eight standalone demos use this same named-column input convention. A malformed row gets a receipt and the command continues with the next row.</p>
        <div className="actions"><a href={asset("avocet-input.tsv")} download>Avocet input TSV</a><a href={asset("avocet-output.tsv")} download>Expected output TSV</a><a href={workflowRelease}>Native workflow downloads</a><a href={guideLink("avocet")}>Avocet installation and commands</a><a href={repository + "/actions/runs/47371881132"}>Windows, Linux and macOS test run</a></div>
        <p><strong>Check a tensor shape before export.</strong> Each Flightdeck framework calculates its graph’s declared input and output bytes. For a 2 × 3 AdamW step, the eight float32 inputs occupy 192 bytes and three float32 outputs occupy 72 bytes. A caller can budget those 264 bytes before exporting a bundle of shapes. Device allocator overhead, intermediate activations and compiler workspace still need their own measurements.</p>
        <p>The device test exported budget-checked bundles from all 50 Flightdeck packages. It ran each graph for shapes 2 × 3 and 1 × 4 with two input seeds. The LLVM CPU backend and a Vulkan device each made 200 invocations. On each backend, 2,360 scalar results agreed with an independent NumPy reference to a maximum absolute error of 0.000007475. <a href={asset("flightdeck-devices.json")}>Device test counts and tolerances</a>.</p>
        <p>BlyxTorch 0.7.0 also exposes a derivative for each logit in weighted binary cross-entropy. Try logits <code>[0, 0]</code>, labels <code>[0, 1]</code> and weights <code>[1, 3]</code>. Both predicted probabilities are one half. The derivatives are <code>[0.125, -0.375]</code> after weighting each residual and dividing by four, the total example weight. The package test compares the result with finite differences.</p>
        <p>From an empty project, run one of the following examples with Nest and the numerical Blyx CLI. Each installed <code>window_example.blyx</code> has a sibling <code>window_example.expected.txt</code> for checking the result. Package versions and source revisions are listed in the registry.</p>
        <pre><code>{"nest add caption_review@0.3.0\nblyxc native-run vendor/caption_review/window_example.blyx\n\nnest add blyxtorch@0.7.0\nblyxc native-run vendor/blyxtorch/window_example.blyx\n\nnest add fd_adamw_step@0.3.0\nblyxc native-run vendor/fd_adamw_step/window_example.blyx"}</code></pre>
        <div className={styles.data}><table><caption>Files from the published source packages</caption><thead><tr><th scope="col">Example</th><th scope="col">Blyx source</th><th scope="col">Expected output</th></tr></thead><tbody>
            {[["Caption Review", "caption_review"], ["BlyxTorch", "blyxtorch"], ["AdamW Step", "fd_adamw_step"]].map(([title, slug]) =>
                <tr key={slug}><th scope="row">{title}</th><td><a href={asset(slug + ".blyx")}>Download source</a></td><td><a href={asset(slug + ".expected.txt")}>Read output</a></td></tr>)}
        </tbody></table></div>
        <p>We installed each of the 215 framework updates on Windows and Linux and ran its example from a consumer project. To reproduce a result, download the versioned Nest archive, verify its SHA-256, and compare your program’s output with the expected file in the package. The verification index records the archive checksum, source revision and expected-output checksum for every framework.</p>
        <a href={asset("framework-checks.json")} download>Download the 215-framework verification index (JSON)</a>
        <div className="actions"><a href="https://nest.blyx-lang.space/packages/caption_review.html">Caption Review</a><a href="https://nest.blyx-lang.space/packages/blyxtorch.html">BlyxTorch</a><a href="https://nest.blyx-lang.space/packages/fd_adamw_step.html">AdamW Step</a><a href="/frameworks">All frameworks</a></div>
    </article></main>;
}
