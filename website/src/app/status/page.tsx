import { pageMetadata } from "@/lib/metadata";
import { cliVersion, directVersion, directRelease, guideLink, release, repository, website } from "@/lib/site";

export const metadata = pageMetadata("Blyx language support by backend", "See what ships in the interpreter, browser and native compilers, the supported operating systems, and the current limits.", website + "/status");
const capabilities = [
    ["Run a single file", "Windows x64, Linux x64, macOS ARM64", "Browser worker", "Compile and run on Windows or Linux x64", "Compile and run on Windows or Linux x64"],
    ["Floating point and numeric vectors", "Yes", "Yes", "Yes, including dot, squared distance and cosine similarity", "Integer and string subset"],
    ["Multiple source files", "Native projects with the rustc backend", "One editor buffer", "Pass source files together", "Pass source files together"],
    ["Package imports and host file I/O", "Use the rustc backend with a host linker", "Unavailable in the sandbox", "Limited command-line and inherited streams", "Limited command-line and inherited streams"],
    ["Native CPU vector acceleration", "Linux x64 direct backend dispatches between SSE2 and AVX2/FMA", "Bytecode VM", "CPU dispatch for supported vector operations", "Scalar code generator"],
] as const;
export default function Status() {
    return <main className="wrap"><header className="page-head"><h1>Blyx language status</h1><p>Choose a backend for your program. The language CLI is the starting point for development. Its bundled compiler and the separate Direct release have different feature sets.</p></header>
        <section className="block"><h2>Available in published releases</h2><p>The table describes tested release features. A production deployment also depends on your workload, operating system and memory budget.</p>
            <div className="table-box"><table><caption>Execution paths in released Blyx</caption><thead><tr><th scope="col">Capability</th><th scope="col">Hosted CLI {cliVersion}</th><th scope="col">Browser playground</th><th scope="col">Bundled self-hosted compiler</th><th scope="col">Standalone Direct {directVersion}</th></tr></thead>
                <tbody>{capabilities.map(([name, ...values]) => <tr key={name}><th scope="row">{name}</th>{values.map((v,i) => <td key={i}>{v}</td>)}</tr>)}</tbody></table></div>
            <div className="actions"><a href={release}>Download the main release</a><a href={directRelease}>Standalone Direct release</a><a href={guideLink("native-builds")}>Worked examples by backend</a><a href={repository + "/blob/blyx-main/docs/spec/0.5.md"}>Blyx 0.5 language specification</a></div>
        </section>
        <section className="prose block"><h2>Experimental</h2><p>Flightdeck exports selected training operations for external backends. Its studies report the operations and devices actually exercised. General Blyx programs in the CLI and playground execute on the CPU.</p>
            <p>The native numerical compiler retains temporary vector allocations for the lifetime of the program. Measure memory on your workload before choosing it for long-running services.</p>
            <div className="actions"><a href="/articles/flightdeck">GPU workflow evidence</a><a href="/articles/native-vectors">CPU measurements and inputs</a></div>
        </section>
        <section className="prose block"><h2>Under development</h2><p>Upcoming source work covers a C embedding interface, a Python binding using ctypes, and explicit <code>parallel_sum</code> and <code>parallel_dot</code> operations on host CPUs. The browser implementation uses serial reductions. The published releases above predate these interfaces.</p>
            <p>Release engineering is also testing Linux ARM64 and Intel macOS archives. Check the download page for the platforms in each published version.</p></section>
        <section className="prose block"><h2>Planned</h2><p>General-purpose GPU code generation, a task scheduler and source-level native debugging remain design work. Follow the language roadmap and proposals for their progress.</p>
            <div className="actions"><a href="/roadmap">Language roadmap</a><a href={repository + "/tree/blyx-main/RFC"}>Language proposals</a></div>
        </section></main>;
}
