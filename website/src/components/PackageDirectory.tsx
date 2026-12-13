import PackageCatalog from "./PackageCatalog";
import { directoryFor, packageDirectories, type PackageCategory } from "@/lib/package-categories";
import { packageDirectory } from "@/lib/package-directory";
import { workflowRelease } from "@/lib/site";
import { sourceCollectionArchive } from "@/lib/source-channel";

export default function PackageDirectory({ category }: { category: PackageCategory }) {
    const directory = directoryFor(category);
    return (
        <main className="wrap directory-page">
            <header className="page-head">
                <a className="crumb" href="/packages">← Blyx ecosystem</a>
                <h1>Blyx {directory.title.toLowerCase()}</h1>
                <p>{directory.description}</p>
                <div className="actions">
                    {category === "framework"
                        ? <a href={workflowRelease}>Download the 51 native workflow commands</a>
                        : <a href="/packages/framesignal#import">See how to import a library</a>}
                    {category === "framework" && <a href="/demos#train-a-sensor">Watch a BlyxTorch training example</a>}
                    {category === "framework" && <a href="/frameworks/flightdeck">50 Flightdeck GPU training workflows</a>}
                    {category === "framework" && <a href="/frameworks/editors">Framework editor downloads and store versions</a>}
                    {category === "framework" && <a href="/articles/range-windows#frameworks">Run the new replay, column and tensor-budget examples</a>}
                    {category === "framework" && <a href="https://github.com/orgs/Blyx-lang-space/repositories">Framework source repositories on GitHub</a>}
                    {category === "framework" && <a href="/articles/packed-readings#frameworks">Verify an installed framework</a>}
                    {category === "framework" && <a href="/articles/matching-status#batches">Try the new batch interfaces</a>}
                    <a href="/articles/workbench">Workbench examples and installation</a>
                    <a href="/packages#install">Package manager installation</a>
                    <a href={directory.href + "/logos"}>Browse {category} logos</a>
                    <a href={sourceCollectionArchive}>Download the versioned source collection</a>
                </div>
            </header>
            <nav className="directory-switch" aria-label="Package directories">
                {packageDirectories.map((d) => (
                    <a key={d.category} href={d.href} aria-current={category === d.category ? "page" : undefined}>{d.title}</a>
                ))}
            </nav>
            <PackageCatalog items={packageDirectory(category)} category={category} />
        </main>
    );
}
