import FrameworkEditorTable from "@/components/FrameworkEditorTable";
import { collectionChecksums, collectionEditorVersion, editorManifest, flightdeckEditor, frameworkEditors, workbenchEditor } from "@/lib/framework-editors";
import { packageDirectory } from "@/lib/package-directory";
import { pageMetadata } from "@/lib/metadata";
import { website } from "@/lib/site";

export const metadata = pageMetadata("Blyx framework editors", "Download individual VSIX packages and compare the versions listed on Visual Studio Marketplace and Open VSX.", website + "/frameworks/editors");

export default function FrameworkEditors() {
    const titles = new Map(packageDirectory("framework").map((p) => [p.slug, p.title]));
    const rows = Object.entries(frameworkEditors).map(([slug, editor]) => ({ ...editor, slug, title: titles.get(slug) ?? slug }))
        .sort((a, b) => a.title.localeCompare(b.title, "en"));
    return <main className="wrap directory-page">
        <header className="page-head"><a className="crumb" href="/frameworks">← Blyx frameworks</a>
            <h1>Framework editors</h1>
            <p>Download a framework’s VSIX and choose <strong>Extensions: Install from VSIX</strong> in your editor. Select the framework name for its Blyx source and Nest installation command.</p>
            <p>Store columns show the versions observed during this release. Pending means the release check found no public listing. Choose <strong>Check stores now</strong> for the versions available today. When a store serves this release, the site downloads its VSIX and compares its size and SHA-256 checksum with the GitHub release. A match appears as <strong>verified</strong>.</p>
            <p>At the release check, {rows.filter(row => row.openVsx.verified).length} of {rows.length} individual framework downloads matched on Open VSX and {rows.filter(row => row.marketplace.verified).length} matched on Visual Studio Marketplace.</p>
            <div className="actions"><a href={editorManifest}>Framework versions and SHA-256 digests (JSON)</a><a href="/downloads/open-vsx-2026.12.03.json">Verified Open VSX files for the full release</a><a href={collectionChecksums}>Download release checksums</a><a href="/vscode">Language and compiler extensions</a></div>
        </header><FrameworkEditorTable rows={rows} />
        <section className="prose block" id="collections"><h2>Collection editors</h2>
            <p>Flightdeck lets you browse 50 training workflows. Workbench includes the install commands for 100 frameworks and 100 libraries. Each collection is available as a single VSIX.</p>
            <div className="actions"><a href={flightdeckEditor}>Download Flightdeck {collectionEditorVersion}</a><a href={workbenchEditor}>Download Workbench {collectionEditorVersion}</a>
                <a href={collectionChecksums}>Release checksums</a></div>
        </section></main>;
}
