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
        body: "On Linux x86-64, build --backend direct emits a compact ELF executable for supported scalar programs. Choose --backend rustc for vectors, floating-point arithmetic, imported modules and other supported host platforms. The default auto mode selects an available backend for your program.",
        label: "Native build guide",
        href: guideLink("native-builds"),
    },
    {
        heading: "Build with the self-hosted compiler",
        body: "Blyx Direct " + directVersion + " checks explicitly listed .blyx files together and emits a Windows x64 or Linux x64 executable. Its scanner, type checker and machine-code generator are written in Blyx. Use it for integers, booleans, strings, control flow and packed data. The release compiler can rebuild itself from the included source.",
        label: "Build and verify a program",
        href: guideLink("native-builds"),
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
