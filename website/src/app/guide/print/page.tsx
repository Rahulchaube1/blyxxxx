import { pageMetadata } from "@/lib/metadata";
import { cliVersion, directVersion, docs } from "@/lib/site";
import GuideContent from "@/components/GuideContent";
import { guides } from "@/lib/handbook";
export const metadata = pageMetadata(
    "Printable Blyx handbook",
    "Read or print the complete Blyx handbook in one document, from your first program through framework projects and the language reference.",
    docs + "/guide/print",
);
export default function Print() {
    return (
        <main className="wrap prose">
            <header className="page-head">
                <h1>The Blyx handbook</h1>
                <p>Blyx language {cliVersion} · Direct compiler {directVersion} · Print edition</p>
            </header>
            <nav aria-label="Contents">
                <ol>
                    {guides.map((g) => (
                        <li key={g.slug}>
                            <a href={"#" + g.slug}>{g.title}</a>
                        </li>
                    ))}
                </ol>
            </nav>
            {guides.map((g) => (
                <article id={g.slug} className="block" key={g.slug}>
                    <p className="crumb">{g.group}</p>
                    <h2>{g.title}</h2>
                    <p>{g.summary}</p>
                    <GuideContent guide={g} print />
                </article>
            ))}
        </main>
    );
}
