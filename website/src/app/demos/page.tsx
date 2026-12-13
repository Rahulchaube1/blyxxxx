import { FeaturedFilm } from "@/components/ShortFilms";
import { pageMetadata } from "@/lib/metadata";
import { guideLink, website } from "@/lib/site";

export const metadata = pageMetadata("Blyx project demos", "Try interactive Blyx projects and download their source to run them locally.", website + "/demos");

export default function Demos() {
    return <main className="wrap">
        <header className="page-head"><h1>Blyx project demos</h1><p>Try a project, inspect its measurements and run the source yourself.</p></header>
        <FeaturedFilm id="train-a-sensor" />
        <section className="block" id="field-tools"><h2>CSV tools for your own data</h2>
            <p>Both native programs read a UTF-8 CSV and print their results as CSV. Each download includes both tools, their Blyx source, sample data and a README. Extract the archive and run the commands from its directory. Windows users can run <code>.\telemetry.exe</code> and <code>.\model-score.exe</code>.</p>
            <div className="grid">
                <article className="card"><h3>Telemetry summary</h3><p>Select a numeric column by name. Count missing readings and values at or above a threshold, and find the minimum, mean and maximum.</p><pre><code>./telemetry iris-readings.csv sepal_length_cm 6</code></pre><p>67 of the 150 example readings are at least 6 cm.</p></article>
                <article className="card"><h3>Local model scorecard</h3><p>Evaluate an exported binary classifier at a chosen threshold. Inspect the confusion counts, precision, recall, accuracy and Brier score.</p><pre><code>./model-score iris-predictions.csv actual probability 0.5</code></pre><p>The example correctly classifies 29 of 30 held-out observations.</p></article>
            </div>
            <div className="actions"><a className="button" href="/examples/field-tools/blyx-field-tools-windows-x64.zip" download>Windows x64 ZIP</a><a className="button secondary" href="/examples/field-tools/blyx-field-tools-linux-x64.tar.gz" download>Linux x64 archive</a><a href="/examples/field-tools/blyx-field-tools-source.zip" download>Portable source and data</a><a href="/examples/field-tools/SHA256SUMS">Checksums</a></div>
            <p><a href="/articles/iris-field-study">Follow the measured example with UCI Iris data →</a></p>
        </section><h2>More projects to explore</h2>
        <div className="grid">
            <article className="card"><div className="file-label">Interactive · rhythm</div>
                <h2><a href="/demos/tap-tempo">Tap tempo</a></h2><p>Tap along to a song. See the last five beat intervals and find out why one missed beat can leave the tempo estimate steady.</p>
                <div className="actions"><a className="button" href="/demos/tap-tempo">Open instrument</a><a href="/articles/tap-tempo">Read the walkthrough</a></div>
            </article>
            <article className="card"><div className="file-label">Local project · forecasting</div>
                <h2>Forecast monitor</h2><p>Fit a regression, calibrate its prediction interval and check for a sustained change in errors. The download includes the Blyx source and its libraries.</p>
                <div className="actions"><a href="/examples/forecast-monitor.zip" download>Download project (.zip)</a><a href={guideLink("training-and-monitoring")}>Follow the handbook</a></div>
            </article>
            <article className="card"><div className="file-label">Local project · training</div>
                <h2>Portable BlyxTorch classifier</h2><p>Fit a classifier on digit measurements, save its state, and examine the predictions on 360 held-out observations.</p>
                <div className="actions"><a href="/articles/blyxtorch-portable-training#reproduce">Run the published study</a><a href="/packages/blyxtorch">Install BlyxTorch</a></div>
            </article>
        </div>
    </main>;
}
