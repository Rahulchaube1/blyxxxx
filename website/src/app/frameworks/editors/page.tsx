import FrameworkEditorTable from "@/components/FrameworkEditorTable";
import { collectionChecksums, collectionEditorVersion, editorManifest, flightdeckEditor, frameworkEditors, workbenchEditor } from "@/lib/framework-editors";
import { packageDirectory } from "@/lib/package-directory";
import { pageMetadata } from "@/lib/metadata";
import { website } from "@/lib/site";
import marketplaceData from "../../../../public/downloads/marketplace-2026.12.05.json";
import openVsxData from "../../../../public/downloads/open-vsx-2026.12.05.json";

type RegistryReceipt = {
    verifiedAt: string;
    packagesExpected: number;
    packagesVerified: number;
    packages: { name: string; version: string }[];
};
const marketplace: RegistryReceipt = marketplaceData;
const openVsx: RegistryReceipt = openVsxData;
const checkedTime = new Intl.DateTimeFormat("en-GB", { dateStyle: "medium", timeStyle: "short", timeZone: "UTC" });

export const metadata = pageMetadata("Blyx framework editors", "Download individual VSIX packages and compare the versions listed on Visual Studio Marketplace and Open VSX.", website + "/frameworks/editors");

export default function FrameworkEditors() {
    const titles = new Map(packageDirectory("framework").map((p) => [p.slug, p.title]));
    const rows = Object.entries(frameworkEditors).map(([slug, editor]) => ({ ...editor, slug, title: titles.get(slug) ?? slug }))
        .sort((a, b) => a.title.localeCompare(b.title, "en"));
    const collections = [
        { name: "blyx-flightdeck", title: "Flightdeck", download: flightdeckEditor },
        { name: "blyx-workbench", title: "Workbench", download: workbenchEditor },
    ];
    return <main className="wrap directory-page">
        <header className="page-head"><a className="crumb" href="/frameworks">← Blyx frameworks</a>
            <h1>Framework editors</h1>
            <p>Download a framework’s VSIX and choose <strong>Extensions: Install from VSIX</strong> in your editor. Select the framework name for its Blyx source and Nest installation command.</p>
            <p>The December 5 release includes {rows.length} individual framework editors and two collections. In the 214 updated individual editors, open the copied starter folder and choose <strong>Tasks: Run Test Task</strong> to run its batch and window tests.</p>
            <p>All {marketplace.packagesExpected} files are available for direct installation from GitHub. Release checks verified <strong>{marketplace.packagesVerified} of {marketplace.packagesExpected}</strong> files on Visual Studio Marketplace and <strong>{openVsx.packagesVerified} of {marketplace.packagesExpected}</strong> on Open VSX. Each verified download matched the SHA-256 checksum of its GitHub release.</p>
            <p>Marketplace checked <time dateTime={marketplace.verifiedAt}>{checkedTime.format(new Date(marketplace.verifiedAt))} UTC</time>. Open VSX checked <time dateTime={openVsx.verifiedAt}>{checkedTime.format(new Date(openVsx.verifiedAt))} UTC</time>.</p>
            <div className="actions"><a href="/downloads/github-2026.12.05.json">All GitHub downloads and checksums</a><a href="/downloads/marketplace-2026.12.05.json">Verified Marketplace downloads</a><a href="/downloads/open-vsx-2026.12.05.json">Verified Open VSX downloads</a><a href={editorManifest}>Individual framework versions</a><a href="/vscode">Language and compiler extensions</a><a href="/frameworks/editors/2026-12-03">December 3 release and remaining Marketplace listings</a></div>
            <p>The table includes {rows.filter(row => row.marketplace.verified).length} verified individual framework editors on Marketplace and {rows.filter(row => row.openVsx.verified).length} on Open VSX. Select <strong>Check stores now</strong> to check the current versions and verify their files. If a store still serves an earlier version, its version number is shown. A pending entry had no public listing at the last check.</p>
        </header><FrameworkEditorTable rows={rows} />
        <section className="prose block" id="collections"><h2>Collection editors</h2>
            <p>Flightdeck lets you browse 50 training workflows. Workbench includes the install commands for 100 frameworks and 100 libraries. Each collection is available as a single VSIX.</p>
            <ul>{collections.map(collection => <li key={collection.name}>
                <strong>{collection.title} {collectionEditorVersion}</strong>{" · "}
                <a href={collection.download}>Download VSIX</a>
                {marketplace.packages.some(p => p.name === collection.name && p.version === collectionEditorVersion) &&
                    <>{" · "}<a href={"https://marketplace.visualstudio.com/items?itemName=RahulChaube." + collection.name}>Visual Studio Marketplace</a></>}
                {openVsx.packages.some(p => p.name === collection.name && p.version === collectionEditorVersion) &&
                    <>{" · "}<a href={"https://open-vsx.org/extension/RahulChaube/" + collection.name}>Open VSX</a></>}
            </li>)}</ul>
            <a href={collectionChecksums}>Release checksums</a>
        </section></main>;
}
