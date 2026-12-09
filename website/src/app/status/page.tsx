import { pageMetadata } from "@/lib/metadata";
import { cliVersion, directVersion, directRelease, guideLink, release, repository, website } from "@/lib/site";

export const metadata = pageMetadata("Blyx language support by backend", "See what ships in the interpreter, browser and native compilers, the supported operating systems, and the current limits.", website + "/status");
const capabilities = [
    ["Run a single file", "Windows x64, Linux x64 and ARM64, macOS Intel and Apple Silicon", "Browser worker", "Compile and run on Windows or Linux x64", "Compile and run on Windows or Linux x64"],
    ["Floating point and numeric vectors", "Yes", "Yes", "Yes, including dot, squared distance and cosine similarity", "Integer and string subset"],
    ["Multiple source files", "Local numerical imports resolve in blyx run", "One editor buffer", "Pass source files together", "Pass source files together"],
    ["Host file and command-line I/O", "Use the rustc backend with a host linker", "Unavailable in the sandbox", "Limited command-line and inherited streams", "Limited command-line and inherited streams"],
    ["Explicit parallel_sum and parallel_dot", "Hosted VM uses chunked CPU reductions", "Serial reductions with the same order", "Unavailable", "Unavailable"],
    ["Host-language embedding", "Native shared library, C ABI v1 and Python ctypes binding", "Browser worker interface", "Unavailable", "Unavailable"],
    ["Native CPU vector acceleration", "Linux x64 direct backend dispatches between SSE2 and AVX2/FMA", "Bytecode VM", "CPU dispatch for supported vector operations", "Scalar code generator"],
] as const;
export default function Status() {
    return <main className="wrap"><header className="page-head"><h1>Blyx language status</h1><p>Choose a backend for your program. The language CLI is the starting point for development. Its bundled compiler and the separate Direct release have different feature sets.</p></header>
        <section className="block"><h2>Available in published releases</h2><p>The table describes tested release features. A production deployment also depends on your workload, operating system and memory budget.</p>
            <div className="table-box"><table><caption>Execution paths in released Blyx</caption><thead><tr><th scope="col">Capability</th><th scope="col">Hosted CLI {cliVersion}</th><th scope="col">Browser playground</th><th scope="col">Bundled self-hosted compiler</th><th scope="col">Standalone Direct {directVersion}</th></tr></thead>
                <tbody>{capabilities.map(([name, ...values]) => <tr key={name}><th scope="row">{name}</th>{values.map((v,i) => <td key={i}>{v}</td>)}</tr>)}</tbody></table></div>
            <div className="actions"><a href={release}>Download the main release</a><a href={directRelease}>Standalone Direct release</a><a href={guideLink("native-builds")}>Worked examples by backend</a><a href={repository + "/blob/blyx-main/docs/spec/0.5.md"}>Blyx 0.5 language specification</a></div>
        </section>
        <section className="prose block" id="standard-data"><h2>CSV, JSON and Unicode in the editor, nightly and playground</h2>
            <p>The live browser interpreter can read a quoted CSV field, address a JSON value by path and index a string by Unicode scalar. The station example preserves the digits of the JSON identifier <code>9007199254740993</code> and counts six scalars in <code>Zürich</code>.</p>
            <p>Run the same program offline with <a href="/vscode">Blyx Language 1.9.0</a> or with the current signed CLI nightly. Stable CLI 0.6.0 predates these modules. The station example reads local text. The nightly also provides an HTTP text client that requires curl at runtime.</p>
            <div className="actions"><a href="/play?example=station-records">Run the station example</a><a href="/download#nightly">Get the dated compiler</a><a href={guideLink("language-reference")}>Read the language guide</a><a href={repository + "/blob/8e44e32fd7a5ac40a250b324892b9f399c3c9b91/docs/standard-data.md"}>Read the module reference</a></div>
        </section>
        <section className="prose block"><h2>Experimental</h2><p>Flightdeck exports selected training operations for external backends. Its studies report the operations and devices actually exercised. General Blyx programs in the CLI and playground execute on the CPU.</p>
            <p>The stable 0.6.0 native numerical compiler retains dynamically allocated vectors for the lifetime of the program. The December 9 nightly reuses storage for short vector literals passed directly to five numerical reductions. <a href="/benchmarks#stream-score">See the measured memory difference and run the example.</a></p>
            <div className="actions"><a href="/articles/flightdeck">GPU workflow evidence</a><a href="/articles/native-vectors">CPU measurements and inputs</a></div>
        </section>
        <section className="prose block"><h2>Editor and embedding tools</h2><p>The project command includes an LSP server and a debugger for statements in single-file bytecode programs. Native debugging and debugging across imports remain outside this adapter. Hosts can register unary numerical callbacks through the C ABI and capture printed output with a step budget.</p><a href="/articles/blyx-060">Use the project CLI and embed Blyx</a></section>
        <section className="prose block"><h2>Native source debugging</h2><p>The dated nightly can include original Blyx function ranges and executable source lines in a Linux x64 binary. Select the direct backend and pass <code>--debuginfo</code>, then use a debugger that understands DWARF. Support for Windows PDB source lines is in a later revision of the self-hosted compiler.</p><div className="actions"><a href={repository + "/blob/blyx-main/docs/build-targets.md"}>Build and inspect native symbols</a><a href="/download#nightly">Download the nightly</a></div></section>
        <section className="prose block"><h2>Planned</h2><p>General-purpose GPU code generation and a task scheduler remain design work. Follow the language roadmap and proposals for their progress.</p>
            <div className="actions"><a href="/roadmap">Language roadmap</a><a href={repository + "/tree/blyx-main/RFC"}>Language proposals</a></div>
        </section></main>;
}
