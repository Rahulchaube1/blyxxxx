import { pageMetadata } from "@/lib/metadata";
import { guideLink, repository, website } from "@/lib/site";
import styles from "../articles.module.css";

const path = "/articles/blyx-060";
const tag = repository + "/tree/v0.6.0";
export const metadata = pageMetadata("From a Blyx project to an embedded VM", "Use the Blyx 0.6.0 project CLI, numerical imports, debugger and C/Python embedding interface. See the supported platforms and verification steps.", website+path);

export default function ReleaseArticle() {
    return <main className="wrap"><article className={styles.body}>
        <header><p className={styles.byline}><time dateTime="2026-12-06">6 December 2026</time> · Language release 0.6.0</p>
            <h1>From a Blyx project to an embedded VM</h1>
            <p className={styles.dek}>The 0.6.0 distribution puts a project driver, a toolchain manager and an embeddable runtime in the same archive. Here is how to use each one and choose an execution path for your code.</p>
        </header>
        <section><h2>Start with a test you can break</h2>
            <pre><code>{"blyx new readings\ncd readings\nblyx run\nblyx test"}</code></pre>
            <p>The first command creates <code>Blyx.toml</code>, <code>main.blyx</code> and a <code>tests</code> directory. The program prints <code>Hello, Blyx!</code>. The smoke test multiplies 6 by 7 and compares its output to the line <code>42</code> in <code>tests/smoke.expected.txt</code>. Change the multiplication, run the test again and inspect the mismatch. Restore it before continuing.</p>
            <p><code>blyx fmt --check</code> checks the project’s formatting. <code>blyx doc</code> writes Markdown for public functions to <code>target/doc/index.md</code>. The existing <code>blyxc</code> driver remains available for scripts that call its original commands.</p>
        </section>
        <section><h2>Run a numerical project with imports</h2>
            <p>The project command follows local imports, including modules inside the vendor directory. A numerical project can run in the hosted bytecode VM without a separate compiler. Install Nest and add a pinned package to a project with <code>blyx add</code>. Commit the generated <code>Blyx.lock</code>. Restoring the project uses the exact versions and archive digests in that file.</p>
            <pre><code>{"blyx add moments@0.1.0\nblyx install"}</code></pre>
            <p>Host I/O changes the execution path. If your code reads a UTF-8 file or receives process arguments, the project driver uses the native Rust backend and requires Rust and a system linker at build time. A compiled executable can then run independently. The two downloadable CSV field tools exercise this path on Windows and Linux.</p>
            <div className="actions"><a href={guideLink("projects")}>Work through the project handbook</a><a href="/demos#field-tools">Download the field tools</a></div>
        </section>
        <section><h2>Pass a numerical function from a host</h2>
            <p>The archive includes the C header <code>include/blyx.h</code>, a platform-specific shared library, and a Python binding that uses <code>ctypes</code>. The example below runs from the extracted directory on Linux. For macOS use <code>libblyxc.dylib</code>. For Windows use <code>blyxc.dll</code>.</p>
            <pre><code>{'import math\nfrom blyx import Runtime\n\nruntime = Runtime("./libblyxc.so")\nprogram = \'fn main() { println!(host_call("sqrt", 81)); }\'\noutput = runtime.run(program, functions={"sqrt": math.sqrt})\nprint(output, end="")  # 9'}</code></pre>
            <p>The host supplies the name and callback. The VM passes one double and receives one double. A missing callback or failed execution is reported to the host. Embedding uses the supplied instruction budget and callbacks run synchronously. General pointer imports, arbitrary shared-library loading in Blyx source and exports from a Direct executable are beyond the v1 interface.</p>
            <a href={tag+"/library/bindings"}>Read the C header, binding and executable checks</a>
        </section>
        <section><h2>Choose how a reduction executes</h2>
            <pre><code>{"fn main() {\n    println!(parallel_sum([2.0, 3.0, 4.0]));\n    println!(parallel_dot([2.0, 3.0], [4.0, 5.0]));\n}"}</code></pre>
            <p>The output is 9 and 23. The hosted VM can distribute fixed blocks of work across CPU threads and combines the partial results in a defined order. The browser uses that same block order serially. Small arrays have little work to divide. Use the ordinary <code>sum</code> and <code>dot</code> as baselines when measuring your program.</p>
            <p>The separate Iris experiment records build time, startup, the timed calculation and peak memory for four implementations. It used the numerical compiler in the 0.5.0 archive. Its results describe that version and that workload.</p>
            <a href="/articles/iris-field-study">Inspect the Iris data, chart and source</a>
        </section>
        <section><h2>Inspect a running program</h2>
            <p><code>blyx lsp</code> starts a language server. <code>blyx dap</code> starts the source debugger. Compatible editor clients communicate with these programs over standard input and output. The bytecode debugger supports line breakpoints, stepping and inspecting locals in a single-file program. Native symbols and debugging imported programs remain open work.</p>
        </section>
        <section><h2>Choose an archive and verify it</h2>
            <p>The release supports Windows x64, Linux x64 and ARM64, and macOS on Intel and Apple Silicon. Each archive includes <code>blyx</code>, <code>blyxc</code>, <code>blyxup</code> and the embedding files. Windows and Linux x64 also include <code>blyxc-selfhost</code> and its Blyx compiler source. That native compiler handles its documented numerical subset.</p>
            <p>Match the SHA-256 of your archive against the entry for its exact filename in the release manifest. The separate standalone Direct 0.6.0 release has its own target list and scalar subset. The status page lists the two compilers side by side.</p>
            <p>GitHub also publishes a signed build attestation. To verify a downloaded archive with GitHub CLI, substitute its local filename below.</p>
            <pre><code>gh attestation verify ARCHIVE --repo Rahulchaube1/blyxxxx</code></pre>
            <div className="actions"><a className="button" href="/download">Download the language CLI</a><a href={repository+"/releases/tag/v0.6.0"}>Release files and checksums</a><a href={repository+"/releases/download/v0.6.0/provenance.sigstore.json"}>Signed provenance bundle</a><a href="/status">Feature and platform matrix</a><a href={tag+"/tests/conformance"}>Conformance cases</a></div>
        </section>
    </article></main>;
}
