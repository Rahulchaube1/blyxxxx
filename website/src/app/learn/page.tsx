import { FeaturedFilm } from "@/components/ShortFilms";
import { pageMetadata } from "@/lib/metadata";
import { cliVersion, guideLink, playLink, website } from "@/lib/site";
import GuideIndex from "@/components/GuideIndex";
import IntroVideo from "@/components/IntroVideo";
export const metadata = pageMetadata(
    "Blyx for beginners",
    "Write your first Blyx program in the browser. Learn how to print a value, use variables and loops, and test a small project.",
    website + "/learn",
);
export default function Learn() {
    return (
        <GuideIndex course>
            <FeaturedFilm id="first-loop" />
            <section className="prose first-lesson">
                <h2>Choose the nearest point</h2>
                <p>Compare the observation (2, 3) with two candidate points. <a href={playLink("nearest-centroid")}>Try the calculation in your browser</a>, then <a href="/articles/native-vectors#build">build the same program with Blyx {cliVersion}</a> on Windows or Linux x64.</p>
            </section>
            <section className="prose first-lesson">
                <h2>Compile two files with Blyx</h2>
                <p>Write a function in one file and call it from another. Check the pair and build a native executable with Blyx Direct on Windows x64 or Linux x64.</p>
                <a href={guideLink("native-builds")}>Follow the native build lesson →</a>
                <p>Classify eight simulated delays with <a href={playLink("branch-count")}>the range-loop example</a>. Then <a href="/articles/execution-paths">follow a program through the bytecode VM and native compilers</a>.</p>
                <p>Decide whether to include an integer endpoint. <a href="/articles/range-windows#ranges">Compile the training-window example</a>.</p>
                <p>Decide whether to retry a request. <a href={playLink("retry-budget")}>Edit the branch version</a> or <a href="/articles/matching-status">compile it with a match expression</a>.</p>
                <p>Practice bit masks and shifts by decoding a sensor reading. <a href="/articles/packed-readings">Read the worked example</a>.</p>
            </section>
            <section className="prose first-lesson" aria-labelledby="first-output">
                <h2 id="first-output">Print a greeting</h2>
                <pre><code>{'fn main() {\n    println!("Hello, World from Blyx!");\n}'}</code></pre>
                <p>Blyx starts at <code>main</code>. The line inside the braces prints <samp>Hello, World from Blyx!</samp>.</p>
                <p><a href={playLink("hello")}>Open this program in the playground</a>, replace <code>World</code> with your name, and run it again.</p>
            </section>
            <section className="prose first-lesson">
                <h2>Try your first published library</h2>
                <p>A network read can end halfway through a character. Use the UTF-8 Stream demo to see what happens when the remaining bytes arrive, then try an incomplete message.</p>
                <a href={guideLink("nest-release-files")}>Install the example and check its output</a>
            </section>
            <div className="block"><IntroVideo /></div>
        </GuideIndex>
    );
}
