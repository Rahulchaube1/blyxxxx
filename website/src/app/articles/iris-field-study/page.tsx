import readings from "../../../../public/articles/iris-field-study/samples.json";
import { pageMetadata } from "@/lib/metadata";
import { website } from "@/lib/site";
import article from "../articles.module.css";

const path = "/articles/iris-field-study";
const source = "https://github.com/Blyx-lang-space/blyx-benchmarks";
const dataSource = "https://archive.ics.uci.edu/dataset/53/iris";
const title = "From a CSV file to a model scorecard";
const names = [
    ["blyx", "Blyx"], ["rust", "Rust"], ["julia", "Julia"], ["numpy", "Python with NumPy"],
] as const;
export const metadata = pageMetadata(title, "Run two standalone Blyx programs on held-out Iris predictions and compare four numerical implementations on the same measurements.", website+path);

export default function IrisStudy() {
    return <main className="wrap"><article className={article.body}>
        <header className="page-head"><p className="subtle"><time dateTime="2026-12-06">6 December 2026</time> · Numerical computing</p>
            <h1>{title}</h1><p>A useful command-line tool starts with a file you already have. Use two small Blyx programs to check measurements and score a classifier, then inspect what happens when four languages run the same inner loop.</p>
        </header>
        <section className="prose block"><h2>How many measurements cross the threshold?</h2>
            <p>Fisher’s Iris dataset records four measurements for each of 150 flowers. The first tool finds the requested column by name, skips empty observations, and updates the minimum, maximum and running mean. Try a threshold of 6 centimetres for sepal length.</p>
            <pre><code>./telemetry iris-readings.csv sepal_length_cm 6</code></pre>
            <p>Of the 150 measurements, 67 meet or exceed the threshold. The minimum is 4.3 cm, the mean is 5.8433 cm, and the maximum is 7.9 cm. A missing cell contributes to the missing count. An invalid number produces an error with its input line.</p>
        </section>
        <section className="prose block"><h2>What happened on data the model never saw?</h2>
            <p>We fitted a binary logistic classifier to 120 flowers and held out every fifth row in the original file. It predicts whether the flower belongs to <i>Iris virginica</i>. The test CSV contains 30 row IDs, their observed labels and the probabilities from the trained model.</p>
            <pre><code>./model-score iris-predictions.csv actual probability 0.5</code></pre>
            <p>At a threshold of 0.5 the model identified all 10 positive cases. It also labelled one of the 20 other flowers positive. Precision was 10/11, recall was 10/10 and the Brier score was 0.02436. Change the threshold to inspect the trade-off. The Brier score stays the same because the probabilities in the file stay the same.</p>
            <p>Both tools accept your own UTF-8 CSV with a header. They handle quoted commas, escaped quotes and blank lines. One record must fit on one physical line, and the file must fit in memory.</p>
            <div className="actions"><a href="/demos#field-tools">Download the two tools</a><a href={dataSource}>Original data and license</a><a href={source + "/blob/main/dataset.py"}>Reproduce the held-out predictions</a></div>
        </section>
        <section className="block"><h2>A 150-row numerical workload</h2>
            <p>We selected sepal length and petal length and ran a dot product, squared distance, cosine similarity and sum. The program swaps the two vectors after each pass and prints a checksum after 20,000 passes. The four implementations produced the same displayed checksum.</p>
            <figure className={article.figure}><img src={path+"/timings.png"} width="1450" height="536" alt="Seven measurements per implementation, comparing time in the calculation with time from process launch through exit. See the exact medians in the table."/>
                <figcaption>Each point is one fresh process. Diamonds mark medians. Equal horizontal distances represent equal ratios.</figcaption></figure>
            <div className="table-box"><table><caption>Median measurements on one logical CPU of an Intel Core i5-12450H, Linux x86-64 under WSL2</caption>
                <thead><tr><th scope="col">Implementation</th><th scope="col">Build (ms)</th><th scope="col">Startup control (ms)</th><th scope="col">Kernel (ms)</th><th scope="col">Launch to exit (ms)</th><th scope="col">Peak RSS (KiB)</th><th scope="col">Source lines</th></tr></thead>
                <tbody>{names.map(([id,name]) => { const result=readings.results[id]; const m=result.median; return <tr key={id}><th scope="row">{name}</th><td>{"build_ms" in m ? m.build_ms.toFixed(2) : "—"}</td><td>{m.startup_ms.toFixed(2)}</td><td>{m.kernel_ms.toFixed(2)}</td><td>{m.wall_ms.toFixed(2)}</td><td>{m.peak_rss_kib.toLocaleString("en-US")}</td><td>{result.source_lines}</td></tr>; })}</tbody>
            </table></div>
        </section>
        <section className="prose block"><h2>What the timings measure</h2>
            <p>Blyx used the numerical compiler bundled with the 0.5.0 Linux release. Rust 1.92.0 fused the four calculations into one traversal. Julia 1.10.10 used LinearAlgebra. NumPy 2.5.5 used array operations called from a Python 3.14.4 loop. The small arrays make per-call overhead visible. A batch matrix operation or a GPU training job would run different code.</p>
            <p>The kernel timer starts after one untimed calculation. The process timer also includes startup, initialisation, first-use compilation and output. The separate startup control only prints zero after loading the corresponding runtime and libraries. Builds use three samples. All other medians use seven fresh processes. GNU time measured each program’s peak resident memory in a separate checked run.</p>
            <p>The Python reference used accurate summation and checked both the first score and final checksum. The downloadable record includes individual runs, the source digest, CPU, versions and tolerances. The implementations embed identical measurements before execution, so file parsing is outside this comparison.</p>
            <div className="actions"><a href={path+"/samples.json"} download>Download all measured samples (JSON)</a><a href={source}>Source and reproduction instructions</a><a href="/benchmarks">More Blyx benchmarks</a></div>
        </section>
    </article></main>;
}
