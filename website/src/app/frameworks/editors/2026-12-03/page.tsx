import { pageMetadata } from "@/lib/metadata";
import { website } from "@/lib/site";
import editors from "../../../../../public/downloads/framework-editors-2026.12.03.json";
import marketplace from "../../../../../public/downloads/marketplace-2026.12.03.json";
import openVsx from "../../../../../public/downloads/open-vsx-2026.12.03.json";

const path = "/frameworks/editors/2026-12-03";
export const metadata = pageMetadata("Blyx editor release of 3 December 2026", "Find the original VSIX downloads and registry verification records for the December 3 editor release.", website + path);

export default function ArchivedEditors() {
    return <main className="wrap directory-page"><header className="page-head">
        <a href="/frameworks/editors">← Current framework editors</a>
        <h1>Editor release of 3 December 2026</h1>
        <p>Of {marketplace.packagesExpected} release files, {marketplace.packagesVerified} have verified Visual Studio Marketplace downloads and {openVsx.packagesVerified} have verified Open VSX downloads. These counts track the exact files from this release, including the two platform builds of Blyx Direct.</p>
        <div className="actions"><a href="/downloads/marketplace-2026.12.03.json">Marketplace receipts</a><a href="/downloads/open-vsx-2026.12.03.json">Open VSX receipts</a><a href="/downloads/framework-editors-2026.12.03.json">Individual editor manifest</a></div>
    </header><div className="table-box"><table><caption>Individual framework editors from this release</caption>
        <thead><tr><th scope="col">Extension</th><th scope="col">GitHub download</th><th scope="col">Marketplace</th><th scope="col">Open VSX</th></tr></thead>
        <tbody>{Object.entries(editors).map(([slug, item]) => <tr key={slug}>
            <th scope="row"><a href={"https://nest.blyx-lang.space/packages/" + slug + ".html"}>{item.id}</a></th>
            <td><a href={item.vsix}>VSIX {item.version}</a></td>
            <td>{item.marketplace.verified && item.marketplace.url ? <a href={item.marketplace.url}>Verified {item.version}</a> : "Pending"}</td>
            <td>{item.openVsx.verified && item.openVsx.url ? <a href={item.openVsx.url}>Verified {item.version}</a> : "Pending"}</td>
        </tr>)}</tbody></table></div></main>;
}
