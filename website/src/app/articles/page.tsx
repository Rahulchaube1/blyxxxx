import { pageMetadata } from "@/lib/metadata";
import { website } from "@/lib/site";
import styles from "./articles.module.css";

export const metadata = pageMetadata("Blyx engineering articles", "Experiments with Blyx software, including source code, measurements and reproducible examples.", website + "/articles");

export default function Articles() {
    return <main className="wrap">
        <header className="page-head">
            <h1>Engineering articles</h1>
            <p>Experiments from the people building Blyx, with the code and data behind each result.</p>
        </header>
        <article className={styles.feature}>
            <div><p className={styles.byline}><time dateTime="2026-12-06">6 December 2026</time> · Blyx 0.6.0</p>
                <h2><a href="/articles/blyx-060">From a Blyx project to an embedded VM</a></h2>
                <p>Create and test a project, run numerical imports and call a Python function from a Blyx program through the new embedding interface.</p><a href="/articles/blyx-060">Read the release walkthrough →</a>
            </div><pre aria-label="Create and run a Blyx project"><code>{"blyx new readings\ncd readings\nblyx run\nblyx test"}</code></pre>
        </article>
        <article className={styles.feature}>
            <div><p className={styles.byline}><time dateTime="2026-12-06">6 December 2026</time> · Numerical computing</p>
                <h2><a href="/articles/iris-field-study">From a CSV file to a model scorecard</a></h2>
                <p>Run two standalone Blyx tools on measured sepal lengths and held-out predictions. Compare the same numerical work in Blyx, Rust, Julia and NumPy.</p>
                <a href="/articles/iris-field-study">Read the experiment →</a>
            </div><img src="/articles/iris-field-study/timings.png" width="1450" height="536" alt="Timing distributions for four implementations on the Iris measurements."/>
        </article>
        <article className={styles.feature}>
            <div><p className={styles.byline}><time dateTime="2026-12-05">5 December 2026</time> · Blyx 0.5.0</p>
                <h2><a href="/articles/native-vectors">Compiling a vector program with Blyx</a></h2>
                <p>Choose the nearest point, rebuild the x64 compiler and compare four vector operations across five languages. Explore the six original posters alongside the release measurements.</p>
                <a href="/articles/native-vectors">Read the experiment and see the posters →</a>
            </div><img src="/articles/native-vectors/blyx_post_05_pure_blyx_hero-480.webp" width="480" height="480" alt="The Blyx self-hosting poster showing the compiler’s original fixed-point fingerprint" />
        </article>
        <article className={styles.feature}>
            <div><p className={styles.byline}><time dateTime="2026-12-05">5 December 2026</time> · Blyx language release</p>
                <h2><a href="/articles/execution-paths">How Blyx 0.4.0 runs your code</a></h2>
                <p>Follow one source file through a bytecode VM and two native backends. Inspect the executable sizes, measure a one-millisecond deadline and reproduce the compiler from its own source.</p>
                <a href="/articles/execution-paths">Read the measurements →</a>
            </div><img src="/articles/execution-paths/execution-times.png" alt="Individual process timings for the 22nd and 35th Fibonacci numbers on Linux x86-64" />
        </article>
        <article className={styles.feature}>
            <div><p className={styles.byline}><time dateTime="2026-12-04">4 December 2026</time> · Blyx Direct 0.5.0</p>
                <h2><a href="/articles/range-windows">Where does the last window end?</a></h2>
                <p>Find the last valid training window, measure how a compiler allocates a local variable, and check a framework’s tensor budget before export.</p>
                <a href="/articles/range-windows">Read the experiments →</a>
            </div><img src="/articles/range-windows/stack-frame.png" alt="Stack reservation for a function with 512 successive blocks drops from 4,104 bytes to 16." />
        </article>
        <article className={styles.feature}>
            <div><p className={styles.byline}><time dateTime="2026-12-03">3 December 2026</time> · Blyx Direct 0.4.0</p>
                <h2><a href="/articles/matching-status">When should a Blyx program retry?</a></h2>
                <p>Compile a retry policy, compare the cost of looking up 384 fields, and run new batch examples in Workbench, Flightdeck and BlyxTorch.</p>
                <a href="/articles/matching-status">Read the release study →</a>
            </div><img src="/articles/matching-status/build-times.png" alt="Compiler timings on Windows and Linux for four programs" />
        </article>
        <article className={styles.feature}>
            <div><p className={styles.byline}><time dateTime="2026-12-02">2 December 2026</time> · Blyx Direct 0.3.0</p>
                <h2><a href="/articles/packed-readings">Reading a sensor word with Blyx</a></h2>
                <p>Decode three fields from two bytes. Follow the same program through a native build, inspect six compiler timings and check a framework after installing it from Nest.</p>
            </div><a href="/articles/packed-readings">Read the release walkthrough →</a>
        </article>
        <article className={styles.feature}>
            <div><p className={styles.byline}><time dateTime="2026-11-29">29 November 2026</time> · Blyx Direct 0.2.0</p>
                <h2><a href="/articles/direct-compiler-02">How a Blyx compiler builds its successor</a></h2>
                <p>Compile a two-file program, inspect its diagnostics and compare the time and executable size for three workloads. The article itself is generated by a Blyx program.</p>
            </div><a href="/articles/direct-compiler-02">Read the measurements →</a>
        </article>
        <article className={styles.feature}>
            <div><p className={styles.byline}>Cargo numerical CLI 0.3.0</p>
                <h2><a href="/articles/blyx-030">Comparing vector directions in Blyx</a></h2>
                <p>Find the direction of a sensor reading when squaring its coordinates would overflow, then repeat a measured batch of 30,000 comparisons.</p>
            </div><a href="/articles/blyx-030#example">Try the three readings →</a>
        </article>
        <article className={styles.feature}>
            <div><p className={styles.byline}>28 November 2026 · Blyx 0.2.3</p>
                <h2><a href="/articles/vector-distance">Finding the nearest center in one pass</a></h2>
                <p>Follow a vector comparison from a Blyx loop to a built-in, then reproduce the timings in the editor runtime.</p>
            </div><a href="/play?example=nearest-centroid">Run the example →</a>
        </article>
        <article className={styles.feature}>
            <div><p className={styles.byline}>Blyx Workbench 0.1.0</p>
                <h2><a href="/articles/workbench">What happens when an approval arrives late?</a></h2>
                <p>Replay an editorial workflow, divide a payment exactly and explore 200 installable Blyx packages.</p>
                <a href="/articles/workbench">Read the walkthrough →</a></div>
            <div className="actions"><a href="/frameworks">Browse frameworks</a><a href="/libraries">Browse libraries</a></div>
        </article>
        <article className={styles.feature}>
            <div><p className={styles.byline}>27 November 2026 · Blyx Flightdeck 0.1.0</p>
                <h2><a href="/articles/flightdeck">From a loss function to a GPU training step</a></h2>
                <p>Follow a three-weight classifier and check 50 workflows on CPU and Vulkan.</p>
                <a href="/articles/flightdeck">Read the study →</a></div>
            <img src="/flightdeck/training.png" alt="CPU and GPU training loss across 80 updates" />
        </article>
        <article className={styles.feature}>
            <div><p className={styles.byline}><time dateTime="2026-11-26">26 November 2026</time> · Interactive audio timing</p>
                <h2><a href="/articles/tap-tempo">What happens when you miss a beat?</a></h2>
                <p>Build a tap-tempo instrument in Blyx and follow six taps from timestamps to a 120 BPM reading.</p>
            </div>
            <div className="actions"><a className="button" href="/demos/tap-tempo">Try the instrument</a><a href="/articles/tap-tempo">Read the walkthrough</a></div>
        </article>
        <article className={styles.feature}>
            <div>
                <p className={styles.byline}><time dateTime="2026-11-26">26 November 2026</time> · Blyx Direct 0.1.0</p>
                <h2><a href="/articles/blyx-direct">How Blyx learned to compile itself</a></h2>
                <p>Build a batch counter, follow a comparison into machine code, and reproduce the compiler from its own Blyx source on Windows or Linux.</p>
                <a href="/articles/blyx-direct">Read the compiler walkthrough →</a>
            </div>
            <img src="/articles/blyx-direct/bootstrap.png" alt="Stages in the Blyx compiler bootstrap" />
        </article>
        <article className={styles.feature}>
            <div>
                <p className={styles.byline}><time dateTime="2026-11-24">24 November 2026</time> · LinearFit and BlyxTorch</p>
                <h2><a href="/articles/training-in-factors">A matrix with 2.2 trillion coefficients</a></h2>
                <p>Fit a matrix from four feature pairs, restart a million-weight training run in two CPU processes, and compare two ways to differentiate the same quantum circuit.</p>
                <a href="/articles/training-in-factors">Read the experiment →</a>
            </div>
            <img src="/articles/training-in-factors/factor-storage.png" alt="Storage used by four pairs of input vectors compared with a full matrix" />
        </article>
        <article className={styles.feature}>
            <div>
                <p className={styles.byline}><time dateTime="2026-11-23">23 November 2026</time> · BlyxTorch</p>
                <h2><a href="/articles/blyxtorch-portable-training">One checkpoint, two processors</a></h2>
                <p>Train the same model on a laptop CPU and GPU. Compare 360 handwritten digits, 192 building simulations and the cost of 100 training updates.</p>
                <a href="/articles/blyxtorch-portable-training">Read the experiment →</a>
            </div>
            <img src="/articles/blyxtorch-040/digits.png" alt="Twelve handwritten test digits paired with their predicted classes" />
        </article>
    </main>;
}
