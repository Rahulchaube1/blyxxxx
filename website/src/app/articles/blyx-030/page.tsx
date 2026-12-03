import { readFileSync } from "node:fs";
import { join } from "node:path";
import { pageMetadata } from "@/lib/metadata";
import { repository, website } from "@/lib/site";
import styles from "../articles.module.css";

const route = "/articles/blyx-030";
const asset = (name: string) => route + "/" + name;
const read = (name: string) => readFileSync(join(process.cwd(), "public", "articles", "blyx-030", name), "utf8");
const packageSource = repository + "/blob/ccc31650ec1c25b2eab5fc2dd3a38e05d550a8ee/compiler/blyxc";

export const dynamic = "force-static";
export const metadata = pageMetadata(
    "Comparing vector directions in Blyx 0.3.0",
    "Run the Cargo CLI’s cosine similarity example, understand its numerical limits and reproduce a 30,000-reading benchmark.",
    website + route,
);

export default function Article() {
    const results = JSON.parse(read("measurements.json")) as {
        cpu: string;
        recorded_at_utc: string;
        median_ms: { interpreter: number; native_executable: number };
    };
    const measurementDate = new Intl.DateTimeFormat("en-GB", { dateStyle: "long", timeZone: "UTC" }).format(new Date(results.recorded_at_utc));
    return <main className={"wrap " + styles.body}><article>
        <a href="/articles">← Engineering articles</a>
        <header>
            <p className={styles.byline}>Cargo CLI 0.3.0 · Released <time dateTime="2026-11-29">29 November 2026</time></p>
            <h1>Comparing vector directions in Blyx</h1>
            <p className={styles.dek}>A reference vector points east. One sensor reading points east too, another points north, and a third points west. Cosine similarity identifies all three even when their magnitudes differ by hundreds of orders of magnitude.</p>
        </header>

        <h2 id="example">Three readings, three scores</h2>
        <p>The Cargo numerical CLI added <code>cosine_similarity</code> in version 0.3.0. The function divides the dot product by the lengths of the two vectors. A score of 1 means the directions agree, 0 means they are perpendicular, and −1 means they are opposites.</p>
        <pre><code>{read("vector-directions.blyx").trimEnd()}</code></pre>
        <p>The program prints one score per line. Both the interpreter and a compiled native executable produced this output.</p>
        <pre aria-label="Output of vector-directions.blyx"><code>{"1\n0\n-1"}</code></pre>
        <div className="actions"><a href={asset("vector-directions.blyx")} download>Download vector-directions.blyx</a></div>

        <h2>Why the magnitude matters</h2>
        <p>Squaring 10<sup>200</sup> overflows a 64-bit float. Squaring 10<sup>−200</sup> rounds to zero. Blyx makes a first pass to find the largest absolute coordinate in each vector. On the second pass it divides each coordinate by its own vector’s scale, then accumulates the dot product and both squared lengths. Positive rescaling preserves direction. The dot product keeps a correction for rounding, and the result is bounded to [−1, 1]. The calculation uses two passes and constant extra storage.</p>
        <p>The inputs must have equal lengths and finite coordinates. An empty or all-zero vector has no direction. For example, passing <code>[0.0, 0.0]</code> as either vector makes <code>blyxc run</code> exit with code 4 and report <code>cosine_similarity is undefined for an empty or zero vector</code>. <a href={packageSource + "/src/vector_math.rs"}>Read the implementation shipped in 0.3.0</a>.</p>

        <h2>Run it with the published CLI</h2>
        <p>Save the example in a working directory. The following commands install the Cargo CLI into that directory and invoke its executable explicitly. On Windows use <code>.\cargo-blyx\bin\blyxc.exe</code> for the compiler path. Native compilation uses Rust and a host linker. Blyx Direct 0.4.0 is the separately distributed self-hosted compiler. <a href="https://crates.io/crates/blyxc/0.3.0">Cargo package</a> · <a href="/articles/matching-status">Blyx Direct 0.4.0</a></p>
        <pre><code>{"cargo install --locked --version 0.3.0 --root ./cargo-blyx blyxc\n./cargo-blyx/bin/blyxc --version\n./cargo-blyx/bin/blyxc check vector-directions.blyx\n./cargo-blyx/bin/blyxc run vector-directions.blyx\n./cargo-blyx/bin/blyxc native-run vector-directions.blyx"}</code></pre>

        <h2>Timing a batch of 30,000 readings</h2>
        <p>The batch program cycles through <code>[-1, 1]</code>, <code>[0, 1]</code> and <code>[1, 1]</code>. It counts readings whose cosine similarity with the east-pointing reference exceeds 0.5. Exactly one in each group of three qualifies. Every timed process printed <code>10000</code>.</p>
        <table>
            <caption>Median elapsed time for one batch on Windows x64</caption>
            <thead><tr><th scope="col">How the program ran</th><th scope="col">Elapsed time</th></tr></thead>
            <tbody>
                <tr><th scope="row"><code>blyxc run</code></th><td>{results.median_ms.interpreter.toFixed(2)} ms</td></tr>
                <tr><th scope="row">Native executable built in advance</th><td>{results.median_ms.native_executable.toFixed(2)} ms</td></tr>
            </tbody>
        </table>
        <p>We recorded these timings on <time dateTime={results.recorded_at_utc}>{measurementDate} UTC</time> using a {results.cpu.replace(/\(R\)|\(TM\)/g, "")}. Each time includes process startup and output capture. The interpreter also reads and parses the source. The native executable was compiled once before timing. We alternated which ran first, warmed up each mode twice and recorded nine runs per mode. These figures describe the whole two-coordinate workload, including its loop and threshold decision.</p>
        <p>Save the batch source and timing script together, then run the command below. The script checks every result and prints the individual timings, compiler hash and host details. <a href={asset("direction-batch.blyx")} download>Batch source</a> · <a href={asset("measure.py")} download>Timing script</a> · <a href={asset("measurements.json")}>All 18 measurements</a></p>
        <pre><code>python measure.py ./cargo-blyx/bin/blyxc</code></pre>
    </article></main>;
}
