import ShortFilms from "@/components/ShortFilms";
import { connection } from "next/server";
import { handbookSiteName, languageSiteName, pageMetadata } from "@/lib/metadata";
import StructuredData from "@/components/StructuredData";
import IntroVideo from "@/components/IntroVideo";
import LanguageActivity from "@/components/LanguageActivity";
import NewsPreview from "@/components/NewsPreview";
import { readPldbRanking } from "@/lib/pldb-ranking";
import { languageReadings } from "@/lib/language-counters";
import GuideIndex from "@/components/GuideIndex";
import { bookEdition, buyMeACoffee, cliArticle, cliVersion, docs, githubSponsors, guideLink, playLink, website, workflowRelease } from "@/lib/site";
import { blyxEntityGraph } from "@/lib/schema";
import samples from "@/lib/samples.json";
const home = (bookEdition ? docs : website) + "/";
const name = bookEdition ? handbookSiteName : languageSiteName;
export const metadata = pageMetadata(
    bookEdition ? handbookSiteName : "The Blyx Programming Language",
    bookEdition
        ? "The official Blyx handbook. Follow worked lessons or look up syntax, built-in functions, compiler commands and framework recipes."
        : "Blyx is an open-source programming language created by Rahul Chaube (Nepal) for numerical work and native programs. Download the compiler, learn Blyx, and explore its frameworks and libraries.",
    home,
);

const destinations = [
    ["Downloads", "/download", "Install the compiler for Windows, macOS or Linux and verify your download."],
    ["Project demos", "/demos", "Tap along to music in a live tempo instrument or run a forecasting project locally."],
    ["Blyx for beginners", "/learn", "Run your first program, change what it prints, and work through the first lessons."],
    ["Documentation", "/docs", "Look up language syntax, built-in functions and compiler commands."],
    ["Frameworks", "/frameworks", "Choose a workflow for a project, from training a network to processing audio."],
    ["Libraries", "/libraries", "Find functions to import into your own code, with examples and API references."],
    ["Package catalog", "/packages", "Search all Blyx packages by name or task and find their source and releases."],
    ["Blyx Developer Groups", "/community/bdg", "Find a local group or join online to learn Blyx with other developers."],
];

export default async function Home() {
    const identity = (
        <StructuredData data={blyxEntityGraph(home, name, bookEdition)} />
    );
    if (bookEdition) return <>{identity}<GuideIndex /></>;
    await connection();
    const [counts, ranking] = await Promise.all([languageReadings(), readPldbRanking()]);
    return (
        <main>
            {identity}
            <section className="hero">
                <div className="hero-inner">
                    <div>
                        <h1>The Blyx programming language</h1>
                        <p>
                            Blyx is an open-source programming language for numerical work
                            and native programs. Try a running example in your browser,
                            then download the compiler to build it locally.
                        </p>
                        <div className="actions">
                            <a className="button" href={playLink("linear-fit")}>
                                Open playground →
                            </a>
                            <a
                                className="button secondary"
                                href="/tour"
                            >
                                Take the 15-minute tour
                            </a>
                            <a className="release-link" href={cliArticle}>What’s new in Blyx {cliVersion}</a>
                        </div>
                    </div>
                    <picture className="hero-art">
                        <source type="image/webp" srcSet="/blyx-mascot.webp" />
                        <img
                            src="/blyx.png"
                            alt="The Blyx penguin wearing blue mirrored sunglasses"
                            width="1536"
                            height="1024"
                            fetchPriority="high"
                        />
                    </picture>
                </div>
            </section>
            <div className="wrap">
                <ShortFilms />
                <NewsPreview ranking={ranking} />
                <section className="prose block"><h2>Choose a compiler</h2>
                    <p>Start with <code>blyx run</code> to run a program or a project with local numerical imports. On Windows and Linux x64, <code>blyx build --backend selfhost</code> uses a compiler written in Blyx to produce supported native executables. Programs that read files or use command-line arguments use the native Rust backend and a system linker.</p>
                    <div className="actions"><a href="/download">Install the CLI</a><a href="/status">Compare supported features by backend</a></div>
                </section>
                <nav className="site-directory" aria-labelledby="explore-blyx">
                    <h2 id="explore-blyx">Explore Blyx</h2>
                    <ul>
                        {destinations.map(([label, href, description]) => (
                            <li key={href}>
                                <a href={href}>{label}</a>
                                <p>{description}</p>
                            </li>
                        ))}
                    </ul>
                </nav>
                <section className="block">
                    <div className="section-head">
                        <h2>Programs to try</h2>
                        <a href="/examples">All examples →</a>
                    </div>
                    <div className="grid">
                        {["weighted-mean", "package-warbler", "package-fulmar"].map((id) => {
                            const s = samples.find((x) => x.id === id)!;
                            return (
                                <a
                                    className="card card-link"
                                    href={playLink(id)}
                                    key={id}
                                >
                                    <div className="file-label">
                                        {s.category}
                                    </div>
                                    <h3>{s.title}</h3>
                                    <p>{s.description}</p>
                                    <span>Run example →</span>
                                </a>
                            );
                        })}
                    </div>
                    <div className="actions">
                        <a href={workflowRelease}>Download the 51 native workflow commands</a>
                    </div>
                </section>
                <div className="block"><IntroVideo /></div>
                <section className="prose block">
                    <h2>Try five Blyx packages on real development tasks</h2>
                    <dl className="flagships">{[
                        ["blyxtorch", "BlyxTorch", "Take a gradient step in the playground, then train and reload a classifier in the full project.", "/articles/blyxtorch-portable-training"],
                        ["linearfit", "LinearFit", "Fit a line from CSV and make a prediction.", guideLink("training-and-monitoring")],
                        ["conformal", "Conformal", "Calibrate an interval on held-out errors, then measure coverage on new observations.", playLink("package-conformal")],
                        ["residualwatch", "ResidualWatch", "Flag persistent increases in prediction error after deployment.", playLink("package-residualwatch")],
                        ["backtest", "Backtest", "Evaluate a forecast using disjoint, time-ordered windows.", playLink("package-backtest")],
                    ].map(([slug, name, task, demo]) => {
                        const run = playLink("package-" + slug);
                        return <div key={slug}><dt><a href={"/packages/" + slug}>{name}</a></dt><dd>{task} <a href={run}>Run in the playground</a>{demo !== run && <> · <a href={demo}>Worked project</a></>}</dd></div>;
                    })}</dl>
                    <div className="actions">
                        <a className="button secondary" href="/packages">Explore the Blyx ecosystem →</a>
                        <a href="/packages/blyxtorch">Train a neural network with BlyxTorch</a>
                        <a href="/frameworks/blyxpulse">Build reactive UI state with BlyxPulse</a>
                        <a href={guideLink("training-and-monitoring")}>Work through the tutorial</a>
                    </div>
                </section>
                <LanguageActivity initial={counts} />
                <section className="prose block">
                    <h2>Build a native program</h2>
                    <p>Edit a Blyx file with the <a href="/vscode">Blyx extension for VS Code</a>.
                        When it is ready, follow the <a href={guideLink("native-builds")}>native build guide</a> to
                        compile an executable for your machine.</p>
                </section>
                <section className="prose block">
                    <h2>Engineering articles</h2>
                    <p><a href="/articles/iris-field-study">Evaluate a local model and compare Blyx, Rust, Julia and NumPy on Iris measurements</a></p>
                    <p><a href="/articles/native-vectors">Compile a native vector program with Blyx 0.5.0 and explore the six release posters</a></p>
                    <p><a href="/articles/execution-paths">How Blyx 0.4.0 runs your code, with worked examples and measured results</a></p>
                    <p><a href="/articles/range-windows">Find the last training window and measure stack space with Blyx Direct 0.5.0</a></p>
                    <p><a href="/articles/matching-status">Write a retry policy with Blyx Direct 0.4.0 and compare build times</a></p>
                    <p><a href="/articles/packed-readings">Read a packed sensor word with Blyx Direct 0.3.0</a></p>
                    <p><a href="/articles/direct-compiler-02">Blyx Direct 0.2.0 compiles its next generation</a></p>
                    <p><a href="/articles/vector-distance">Finding the nearest center in one pass</a></p>
                    <p>Follow a GPU training step from logits to updated weights. The Flightdeck study includes source code, a CPU comparison and results from 50 workflows.</p>
                    <a href="/articles/flightdeck">Read the Flightdeck study →</a>
                    <div className="actions"><a href="/articles/training-in-factors">Read the matrix and circuit study →</a><a href="/articles/blyxtorch-portable-training">One checkpoint, two processors</a><a href="/articles">All articles</a></div>
                </section>
                <section className="block" id="sponsors" aria-labelledby="sponsors-heading">
                    <h2 id="sponsors-heading">Sponsors</h2>
                    <div className="sponsor-logos">
                        <a href="https://sentry.io/for/good/">
                            <img src="/sponsors/sentry.svg" alt="Sentry" width="210" height="63" />
                        </a>
                        <a href="https://www.browserstack.com/open-source">
                            <img src="/sponsors/browserstack.svg" alt="BrowserStack" width="244" height="42" />
                        </a>
                        <a href="https://www.backblaze.com/contact-sales/startup">
                            <img src="/sponsors/backblaze.svg" alt="Backblaze" width="198" height="43" />
                        </a>
                        <a className="everestqai" href="https://www.everestqai.com/">
                            <img src="/sponsors/everestqai.webp" alt="" width="68" height="68" />
                            EverestQai
                        </a>
                    </div>
                </section>
                <section className="sponsor-section block" id="sponsor" aria-labelledby="sponsor-heading">
                    <div>
                        <h2 id="sponsor-heading">Support Blyx development</h2>
                        <p>Blyx is open source. Sponsoring Rahul Chaube helps fund compiler development, package testing on Windows, Linux and macOS, and the free Blyx handbook.</p>
                    </div>
                    <div className="actions">
                        <a className="button" href={buyMeACoffee}>Buy Me a Coffee</a>
                        <a className="button secondary" href={githubSponsors}>GitHub Sponsors</a>
                    </div>
                </section>
            </div>
        </main>
    );
}
