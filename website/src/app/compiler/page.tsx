import { pageMetadata } from "@/lib/metadata";
import { cliVersion, directVersion, guideLink, mainLink, repository, website } from "@/lib/site";
import Runner from "@/components/Runner";
import samples from "@/lib/samples.json";
import ResourcePage from "@/components/ResourcePage";
export const metadata = pageMetadata(
    "Blyx compiler and runtime",
    "See how blyxc parses, interprets and compiles Blyx programs. Try the interpreter and follow the native build guide.",
    website + "/compiler",
);
const sections = [
    {
        heading: "Parse a source file",
        body: "blyxc check tokenizes the source and parses the Blyx syntax tree. Parser diagnostics point to a line and column. Checking syntax does not evaluate the file.",
        label: "CLI commands",
        href: guideLink("projects"),
    },
    {
        heading: "Run a program on the bytecode VM",
        body: "blyxc run compiles the parsed program to bytecode and starts a parameterless main. The browser and editor run the WebAssembly build inside a worker. Local variables use numbered slots, and the execution budget bounds the number of operations.",
        label: "Run a program",
        href: mainLink("/play"),
    },
    {
        heading: "Select a backend in blyxc " + cliVersion,
        body: "On Windows and Linux x64, build --backend selfhost invokes the bundled compiler written in Blyx. On Linux x86-64, --backend direct also writes native scalar and vector code from the hosted CLI. Choose --backend rustc for package imports or native Apple silicon macOS builds.",
        label: "Native build guide",
        href: guideLink("native-builds"),
    },
    {
        heading: "Build with the self-hosted compiler",
        body: "The x64 language archives include blyxc-selfhost and its source. It handles supported floating-point calculations, vector reductions and monotonic deadlines. The earlier standalone Direct " + directVersion + " release remains available for projects pinned to that tool.",
        label: "Compile the nearest-point example and inspect the measurements",
        href: mainLink("/articles/native-vectors"),
    },
    {
        heading: "Explore compiler research",
        body: "Read the self-hosted compiler, including its lexer, type checks, x86-64 emitter and executable headers. The repository also contains the earlier Rust-based frontend and experimental BIR/SSA work.",
        label: "Browse compiler source",
        href: repository + "/tree/blyx-main/compiler",
    },
];
export default function Page() {
    return (
        <ResourcePage
            title="Compiler and runtime"
            intro="Try a program in the interpreter, build an executable, or rebuild the compiler itself. Choose the toolchain that supports your source and platform."
            sections={sections}
        >
            <p>Run the same recursive program in a VM or as a native executable. <a href="/articles/execution-paths">Read the compiler study and inspect the raw timings →</a></p>
            <section>
                <h2>Check a program’s syntax</h2>
                <p className="subtle">
                    Edit the source to see live parser diagnostics.
                </p>
                <Runner
                    code={samples.find((s) => s.id === "hello")!.code}
                    filename="main.blyx"
                    checkOnly
                />
            </section>
        </ResourcePage>
    );
}
