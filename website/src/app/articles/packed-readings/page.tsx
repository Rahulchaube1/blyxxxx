import { readFileSync } from "node:fs";
import { join } from "node:path";
import { pageMetadata } from "@/lib/metadata";
import { directRelease, guideLink, nestRegistry, website } from "@/lib/site";
import { frameworkReleases } from "@/lib/framework-release";
import styles from "../articles.module.css";

const path = "/articles/packed-readings";
const files = join(process.cwd(), "public", path.slice(1));
export const dynamic = "force-static";
export const metadata = pageMetadata("Reading a sensor word with Blyx", "Decode a packed reading with Blyx Direct 0.3.0, reproduce two native builds and verify installed Blyx frameworks.", website + path);
type Timing = { workloads: Record<string, { baseline: { median_ms: number }; candidate: { median_ms: number } }> };

export default function Article() {
    const source = readFileSync(join(files, "packed-reading.blyx"), "utf8").trim();
    const platforms = ["Windows", "Linux (WSL)"].map((name, i) => ({
        name, data: JSON.parse(readFileSync(join(files, i === 0 ? "windows.json" : "linux.json"), "utf8")) as Timing,
    }));
    const linearfit = frameworkReleases.linearfit;
    return <main className={"wrap " + styles.body}><article>
        <a href="/articles">← Engineering articles</a>
        <header><p className={styles.byline}><time dateTime="2026-12-02">2 December 2026</time> · Compiler and framework engineering</p>
            <h1>Reading a sensor word with Blyx</h1>
            <p>A data logger can fit a readiness flag, a channel number and a reading into two bytes. Give a decoder the word <code>0xA92C</code> and it should recover channel 10, a reading of 300 and a flag set to true. Here is the complete program, the compiler that builds it and the measurements from testing the release.</p>
        </header>
        <nav className={styles.contents} aria-label="Article sections"><a href="#word">Field layout</a><a href="#build">Native build</a><a href="#timing">Compile times</a><a href="#frameworks">Framework checks</a></nav>
        <h2 id="word">Three fields in sixteen bits</h2>
        <table><thead><tr><th scope="col">Bits</th><th scope="col">Field</th><th scope="col">How to read it</th></tr></thead>
            <tbody><tr><th scope="row">15</th><td>Ready</td><td>Test the bit selected by <code>0x8000</code>.</td></tr>
                <tr><th scope="row">14</th><td>Reserved</td><td>The example leaves this bit clear.</td></tr>
                <tr><th scope="row">13–10</th><td>Channel</td><td>Shift right by ten, then keep four bits.</td></tr>
                <tr><th scope="row">9–0</th><td>Reading</td><td>Keep the low ten bits with a mask.</td></tr></tbody></table>
        <p>In hexadecimal the fields are easy to check by hand. Channel 10 shifted ten places contributes <code>0x2800</code>. The reading 300 contributes <code>0x012C</code>. Combining those with the readiness bit gives <code>0xA92C</code>. XOR with <code>0x8000</code> then clears the set flag while preserving the channel and reading.</p>
        <pre><code>{source}</code></pre>
        <p>Direct 0.3.0 accepts binary, octal and hexadecimal integer literals. Underscores let you group their digits around a field boundary. Right shift on an <code>i64</code> preserves its sign, and a count outside 0 through 63 exits with status 4. The explicit mask after the shift selects exactly four channel bits.</p>
        <h2 id="build">Compile it on Windows or Linux</h2>
        <p>Extract the x86-64 archive for your platform. In the archive directory, run the included compiler against its example. Direct writes the executable itself. Here are the PowerShell and Linux commands.</p>
        <pre><code>{"# Windows PowerShell\n.\\blyxc.exe build examples/packed-reading.blyx -o reading.exe\n.\\reading.exe\n\n# Linux\n./blyxc build examples/packed-reading.blyx -o reading\n./reading"}</code></pre>
        <pre><code>{"ready: true\nchannel: 10\nreading: 300\nready after toggle: false"}</code></pre>
        <p>Each native archive includes <code>compiler.blyx</code>. Building that file with the previous compiler, then building it again with the new executable, tests whether the new compiler can reproduce itself. For this release the Windows and Linux builds each produced matching successive compiler binaries on their platform.</p>
        <p>We downloaded both Blyx Direct extensions from Open VSX, checked their SHA-256 digests against the compiler release and used each bundled compiler to build this example. The Windows x64 and Linux x64 executables both printed channel 10 and reading 300. <a href={path + "/editor-example.json"}>View the four output lines and the two package digests.</a></p>
        <div className="actions"><a href={directRelease}>Compiler downloads and SHA-256 checksums</a><a href={path + "/packed-reading.blyx"} download>Download the example</a><a href={path + "/empty-root.json"}>Linux bootstrap record</a><a href={guideLink("native-builds")}>Native build handbook</a></div>
        <h2 id="timing">What changed in compile time</h2>
        <p>We timed fresh compiler processes on three fixed inputs. Each binary had two warm-up runs followed by nine timed runs per input. We alternated which version ran first in each pair. The timed interval covers compilation from source to an executable. The Linux measurements used WSL on the Windows test machine.</p>
        <figure className={styles.figure}><img src={path + "/compile-times.png"} width="1100" height="610" alt="Compilation of the 768-rule input improved on both systems. The small Linux input and the Windows compiler-source input took longer." />
            <figcaption>Median elapsed time. Both panels use the same millisecond scale. The raw logs include all nine samples and the source and binary hashes.</figcaption></figure>
        <div className={styles.data}><table><thead><tr><th scope="col">Input</th><th scope="col">Platform</th><th scope="col">0.2.0 (ms)</th><th scope="col">0.3.0 (ms)</th></tr></thead><tbody>
            {[["batch_counts", "Small batch"], ["compiler_source", "Compiler source"], ["scoring_rules_768", "768 scoring rules"]].flatMap(([key, label]) => platforms.map(({name, data}) =>
                <tr key={key + name}><th scope="row">{label}</th><td>{name}</td><td>{data.workloads[key].baseline.median_ms.toFixed(3)}</td><td>{data.workloads[key].candidate.median_ms.toFixed(3)}</td></tr>))}
        </tbody></table></div>
        <p>The 768-rule build used 13.0% less elapsed time on Windows and 23.2% less on Linux. Windows took 1.2% longer to compile the previous compiler source, and the small Linux build took 7.8% longer. These measurements apply to this machine and these inputs. Application runtime is a separate measurement.</p>
        <div className="actions"><a href={path + "/windows.json"}>Windows samples (JSON)</a><a href={path + "/linux.json"}>Linux samples (JSON)</a></div>
        <h2 id="frameworks">Test the framework you installed</h2>
        <p>A successful download says that an archive arrived. A framework check runs the documented operations against the code in your project directory. Nest records the exact release, upstream commit and SHA-256 digest. Framework releases with an installation check also expose its file path in their package record.</p>
        {linearfit.installCheck && <>
            <p>For example, install LinearFit in a project directory and run the following commands with the numerical Blyx CLI. Its verification program calls the vendored package. A failing check returns a nonzero status, so the same command can run in CI.</p>
            <pre><code>{`nest add linearfit@${linearfit.version}\nblyxc native-run ${linearfit.installCheck}`}</code></pre>
            <p>One check fits the line through the points (1, 3), (2, 5), (3, 7) and (4, 9). The fitted slope must be 2, and the prediction at 5 must be 11. Another fits two batches separately, merges their statistics and checks the resulting prediction. The final line of a successful run reads <code>linearfit: installation checks passed</code>.</p>
            <p>Across the release, the 65 original frameworks contribute 521 assertions, the 100 Workbench frameworks contribute 1,447, and the 50 Flightdeck packages contribute 350. The installation tests also exercise failure reporting. A caller can use the package’s verification function to retrieve the first failed check and continue running its own test suite.</p>
            <p>Every installed checker ran on Windows. The Linux suite also ran the original examples, called the verifier from another program and tested how both interfaces report a deliberate fault. The release report links each package to its tagged verifier and records its archive digest. <a href={path + "/framework-checks.json"}>Download the results for all 215 frameworks (JSON).</a></p>
            <p>We tested the instructions on the 65 original package pages from an empty Windows project for each framework. We installed the version named on the page with Nest, copied the displayed program and ran it with the numerical CLI. All 65 programs returned the output shown on their pages. <a href={path + "/package-page-examples.json"}>Read the expected and actual output for each example.</a></p>
        </>}
        {frameworkReleases.fd_adamw_step.installCheck && <>
            <h2>Use a Flightdeck graph in a program</h2>
            <p>A graph exporter that writes directly to the terminal is awkward to use inside another program. The Flightdeck packages now also return the generated StableHLO module as a string. An application can inspect the operations, save the module or pass it to its own compilation pipeline.</p>
            <pre><code>{"use vendor::fd_adamw_step::adamw_step;\n\nfn main() {\n    let graph = fd_adamw_step_graph(2, 7);\n    print!(graph);\n}"}</code></pre>
            <p>For this input the AdamW workflow declares two rows of seven 32-bit floats per tensor. Its package checks the argument and result shapes, the operations in the generated module and the trailing newline. Passing an invalid dimension returns an empty string. Generating this text runs on the CPU. Executing the tensor graph requires a compatible backend. <a href={nestRegistry + "/packages/fd_adamw_step.html"}>Inspect the AdamW package.</a></p>
        </>}
        <p>Use Direct for the packed-integer example. Use the numerical CLI for frameworks that import modules or work with floating-point tensors. The download page lists the supported platforms for each executable.</p>
        <div className="actions"><a href="/frameworks">Browse Blyx frameworks</a><a href="/frameworks/editors">Framework editors and registry versions</a><a href={nestRegistry + "/packages/linearfit.html"}>Inspect the LinearFit release</a><a href="/download">Choose a compiler</a></div>
    </article></main>;
}
