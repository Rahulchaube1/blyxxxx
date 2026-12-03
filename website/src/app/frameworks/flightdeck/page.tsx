import { pageMetadata } from "@/lib/metadata";
import { website } from "@/lib/site";
import tools from "@/lib/flightdeck.json";
import { flightdeckRelease, frameworkSource } from "@/lib/framework-release";
import { collectionEditorVersion, flightdeckEditor } from "@/lib/framework-editors";
import Browser from "./browser";

export const metadata = pageMetadata("Flightdeck training workflows", "Find 50 Blyx workflows for training objectives, optimizers, transformer gradients, compression and inference on CPU and Vulkan GPU.", website + "/frameworks/flightdeck");
const release = "https://github.com/Rahulchaube1/blyx-flightdeck/releases/tag/v0.1.0";
export default function Flightdeck() {
    const workflows = tools.map((tool) => {
        const release = flightdeckRelease(tool.slug);
        return { ...tool, version: release.version, source: frameworkSource(release) };
    });
    return <main className="wrap"><header className="page-head">
        <a href="/frameworks">Blyx frameworks</a>
        <h1>Flightdeck training workflows</h1>
        <p>Choose a tensor operation, inspect its inputs and outputs, and export a graph for your batch shape. Each workflow below links to its pinned Blyx source and gives the command for its published Nest version. The standalone Flightdeck 0.1.0 exporter runs all 50 workflows.</p>
        <div id="editor" className="actions"><a className="button" href={release}>Download the standalone exporter</a><a href="/articles/flightdeck">Read the GPU study</a><a href="/articles/matching-status#batches">Test multiple shapes in one module</a><a href="https://marketplace.visualstudio.com/items?itemName=RahulChaube.blyx-flightdeck">Visual Studio Marketplace</a><a href="https://open-vsx.org/extension/RahulChaube/blyx-flightdeck">Open VSX</a><a href={flightdeckEditor}>Download the {collectionEditorVersion} editor (.vsix)</a></div>
    </header><Browser tools={workflows} /></main>;
}
