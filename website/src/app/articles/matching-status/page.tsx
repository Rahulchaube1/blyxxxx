import { readFileSync } from "node:fs";
import { join } from "node:path";
import StructuredData from "@/components/StructuredData";
import { pageMetadata } from "@/lib/metadata";
import { guideLink, nestRegistry, repository, website } from "@/lib/site";
import styles from "../articles.module.css";

const path = "/articles/matching-status";
const asset = (name: string) => path + "/" + name;
const read = (name: string) => readFileSync(join(process.cwd(), "public", asset(name)), "utf8");
const workloads = [
    ["batch_counts", "Small batch"], ["compiler_source", "Previous compiler source"],
    ["scoring_rules_768", "768 scoring rules"], ["named_fields_384", "384 named fields"],
];
type Timings = { workloads: Record<string, { baseline: {median_ms: number}; candidate: {median_ms: number} }> };
export const dynamic = "force-static";
const preview = { url: website + asset("share-card.png"), alt: "Median time to compile 384 named fields on Windows and Linux with Blyx Direct 0.3.0 and 0.4.0." };
const meta = pageMetadata("When should a Blyx program retry?", "Use typed match expressions in Blyx Direct 0.4.0, reproduce four compiler benchmarks and run installed framework batch examples.", website + path, preview);
export const metadata = {
    ...meta,
    openGraph: { ...meta.openGraph, type: "article" as const, publishedTime: "2026-12-03", images: [{ ...preview, width: 1200, height: 630 }] },
    twitter: { card: "summary_large_image" as const, title: meta.title, description: meta.description, images: [preview] },
};

export default function Article() {
    const systems = ["Windows", "Linux (WSL2)"].map((name, i) => ({
        name, data: JSON.parse(read(i === 0 ? "windows.json" : "linux.json")) as Timings,
    }));
    return <main className={"wrap " + styles.body}><article>
        <StructuredData data={{
            "@context": "https://schema.org", "@type": "TechArticle", headline: meta.title, description: meta.description,
            datePublished: "2026-12-03", author: { "@type": "Organization", name: "Blyx", url: website },
            mainEntityOfPage: website + path, image: preview.url,
        }} />
        <a href="/articles">← Engineering articles</a>
        <header><p className={styles.byline}><time dateTime="2026-12-03">3 December 2026</time> · Blyx Direct 0.4.0 and the Blyx frameworks</p>
            <h1>When should a Blyx program retry?</h1>
            <p className={styles.dek}>Two requests return HTTP 429. One caller has two attempts left. The other has none. The status code alone cannot tell either caller what to do.</p>
        </header>
        <nav className={styles.contents} aria-label="Article sections"><a href="#policy">The retry rule</a><a href="#build">Native build</a><a href="#timings">Compile times</a><a href="#batches">Batch examples</a></nav>
        <h2 id="policy">A decision you can read from top to bottom</h2>
        <p>The function below takes a response status and a retry budget. A 200 succeeds. A 429 has a second decision inside it. Every other status calls for investigation. Returning a value from each arm lets a caller log the decision, test it or act on it later.</p>
        <pre><code>{read("status-policy.blyx").trimEnd()}</code></pre>
        <p>Direct evaluates the expression after <code>match</code> once. For an integer or string, the final <code>_</code> covers the values you did not list. With a boolean, writing both <code>true</code> and <code>false</code> covers every possible input. Remove the last boolean arm and the compiler reports a non-exhaustive match. Change one result to an integer and it points to the arm with the inconsistent type.</p>
        <h2 id="build">Compile four cases into one executable</h2>
        <p>Extract the Direct 0.4.0 archive and run these commands from its directory on Linux x64. On Windows x64 use <code>.\blyxc.exe</code>, name the output <code>retry-policy.exe</code>, then run <code>.\retry-policy.exe</code>.</p>
        <pre><code>{"./blyxc check examples/status-policy.blyx\n./blyxc build examples/status-policy.blyx -o retry-policy\n./retry-policy"}</code></pre>
        <pre aria-label="Program output"><code>{"accept\nretry\ninvestigate\nretry budget exhausted"}</code></pre>
        <p>For the last call, try changing zero retries to one. Only the fourth line changes. The playground also has an <code>if</code> version of the same policy for its WebAssembly interpreter. Edit it, run it and choose <strong>Share program</strong> to give someone the exact input you tested. Their browser opens edited source paused so they can read it first.</p>
        <div className="actions"><a href={asset("status-policy.blyx")} download>Download the Direct source</a><a href="/play?example=retry-budget">Edit the branch version in your browser</a><a href={repository + "/releases/tag/direct-v0.4.0"}>Compiler archives and checksums</a></div>
        <p>In a separate Linux test, the released 0.3.0 compiler built the new compiler from its Blyx source in an empty root filesystem. The second and third generations matched the distributed 0.4.0 executable byte for byte. The test ran without a compiler on the system path. <a href={asset("empty-root.json")}>Inspect the commands and hashes</a>.</p>
        <h2 id="timings">When names become expensive to look up</h2>
        <p>A program generated from a schema can put hundreds of named fields in one function. The earlier compiler searched backward through active local names on a lookup. Referencing an early field late in the function made it examine many unrelated names. Direct 0.4.0 indexes names in larger scopes and restores the previous binding when a scope closes.</p>
        <p>To measure that change, a Blyx generator declared 384 fields and emitted four passes that read all of them. The compiled program prints 295680. We also measured a small batch program, the previous compiler’s source and a table of 768 scoring rules. Both versions produced byte-identical executables for each input on its own platform.</p>
        <figure className={styles.figure}><img src={asset("build-times.png")} width="1440" height="608" alt="Four build workloads. The largest gain on both Windows and Linux was for 384 named fields. The 768-rule Windows build took longer."/>
            <figcaption>Median elapsed milliseconds from source to a new executable. The two panels share an axis. Nine timed pairs followed two warm-ups for each compiler.</figcaption></figure>
        <div className={styles.data}><table><thead><tr><th scope="col">Input</th><th scope="col">System</th><th scope="col">0.3.0 (ms)</th><th scope="col">0.4.0 (ms)</th></tr></thead>
            <tbody>{workloads.flatMap(([key, title]) => systems.map(({name, data}) => <tr key={key+name}><th scope="row">{title}</th><td>{name}</td><td>{data.workloads[key].baseline.median_ms.toFixed(3)}</td><td>{data.workloads[key].candidate.median_ms.toFixed(3)}</td></tr>))}</tbody></table></div>
        <p>For the many-field program, median build time fell 34% on Windows and 68% under WSL2. The Windows scoring-rule build took 5.1% longer. Both systems ran on the same Intel Core i5-12450H. We alternated which compiler ran first, launched a fresh process for every build and measured output identity separately. The raw samples let you see the spread around each median.</p>
        <div className="actions"><a href={asset("windows.json")}>Windows measurements</a><a href={asset("linux.json")}>Linux measurements</a><a href={repository + "/blob/direct-v0.4.0/tools/bench-direct.py"}>Benchmark harness</a></div>
        <h2 id="batches">Three ways to process a batch</h2>
        <p><strong>Recover an interrupted workflow.</strong> The Accessible Images example declares two images, then receives an unrecognized event. It reports one accepted event. Its saved state still asks for an accessibility review. A corrected chunk marks one image decorative and the other described, then reaches <code>release_document</code>. Workbench’s 100 frameworks expose this replay and resume operation for their own event types.</p>
        <p><strong>Compile more than one tensor shape.</strong> The Flightdeck AdamW example requests <code>2x3</code>, <code>1x4</code> and <code>2x3</code>. Its StableHLO module contains two named entry points, <code>@main_2x3</code> and <code>@main_1x4</code>. The second request for the first shape reuses its entry. All 50 Flightdeck framework packages can emit a module this way. Running those operations on a device requires a compatible backend.</p>
        <p>With the Flightdeck 0.2.1 exporter on your path, run this in a Linux or macOS shell, or in Windows Command Prompt. Open the resulting file to inspect the two entry points. <a href="/frameworks/flightdeck">Find the exporter and the inputs for each workflow</a>.</p>
        <pre><code>{"flightdeck bundle adamw-step 2x3 1x4 2x3 > adamw.mlir"}</code></pre>
        <p>We compiled the 50 modules with IREE and ran both shapes on a CPU and an Intel UHD Graphics Vulkan adapter, using two input seeds. Each backend returned 472 arrays with 2,360 values in total. Against a NumPy double-precision reference, the largest absolute difference was 0.000007475. We repeated the test with modules produced by the public Windows exporter and observed the same maximum error on each device. These small fixtures test numerical results and entry-point selection. <a href={asset("flightdeck-checks.json")}>Per-framework measurements</a> · <a href={asset("flightdeck-exporter-checks.json")}>Standalone exporter results</a>.</p>
        <p><strong>Keep sample weights meaningful.</strong> BlyxTorch 0.6.0 accepts logits, labels and weights for a batch of binary outcomes. For two zero logits, labels 0 and 1 and weights 1 and 3, its mean cross-entropy is about 0.693147. The derivative for a shared shift to the logits is −0.25. Weights are scaled before summation so that even two finite weights of 10<sup>308</sup> can be combined. The other original frameworks ship their own domain operations and examples.</p>
        <p>From an empty project, install one framework and run its member file with the numerical CLI. The relative imports resolve inside that installed package. Its sibling <code>batch_example.expected.txt</code> records the output. In a trusted VS Code workspace, the <strong>Blyx: Run Installed Framework Example</strong> command in Blyx Language 1.5.0 can also run the example from an installed framework editor.</p>
        <pre><code>{"nest add blyxtorch@0.6.0\nblyxc native-run vendor/blyxtorch/batch_example.blyx"}</code></pre>
        <p>We installed each of the 215 frameworks in an empty Windows project using the released Nest client and a local copy of the registry. Every example ran from its installed path and produced the expected output. Installing the same version again preserved its archive checksum in the lockfile. The seven native command-line tools also processed the tab-separated files supplied by their packages. <a href={asset("nest-install-checks.json")}>Read the commands and outputs from all 215 installs</a>.</p>
        <p>We repeated the installation against the live Nest registry for Accessible Images, Flightdeck AdamW, BlyxTorch and LinearFit. Asking for each package by name selected the version in this release and all four examples produced the same output. <a href={asset("public-installs.json")}>Read the four public installation results</a>.</p>
        <p>The public download records list the pinned source revision, archive checksum, runnable path and expected output hash for each framework. Use them to repeat the checks on your machine. <a href={asset("framework-batches.json")}>Download the public archive records</a>.</p>
        <div className="actions"><a href={nestRegistry + "/packages/accessible_images.html#batch"}>Replay a Workbench stream</a><a href={nestRegistry + "/packages/fd_adamw_step.html#batch"}>Inspect the AdamW example</a><a href={nestRegistry + "/packages/blyxtorch.html#batch"}>Run the weighted-logit example</a><a href="/frameworks/editors">Check editor versions</a><a href={guideLink("native-builds")}>Read the native build handbook</a></div>
    </article></main>;
}
