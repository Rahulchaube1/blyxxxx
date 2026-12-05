import { pageMetadata } from "@/lib/metadata";
import { website } from "@/lib/site";
import tools from "@/lib/flightdeck.json";
import { flightdeckRelease, frameworkSource } from "@/lib/framework-release";
import { collectionEditorVersion, flightdeckEditor } from "@/lib/framework-editors";
import Browser from "./browser";

export const metadata = pageMetadata("Flightdeck training workflows", "Find 50 Blyx workflows for training objectives, optimizers, transformer gradients, compression and inference on CPU and Vulkan GPU.", website + "/frameworks/flightdeck");
const exporterVersion = "0.4.0";
const release = "https://github.com/Blyx-lang-space/blyx-flightdeck/releases/tag/v" + exporterVersion;
export default function Flightdeck() {
    const workflows = tools.map((tool) => {
        const release = flightdeckRelease(tool.slug);
        return { ...tool, version: release.version, source: frameworkSource(release) };
    });
    return <main className="wrap"><header className="page-head">
        <a href="/frameworks">Blyx frameworks</a>
        <h1>Flightdeck training workflows</h1>
        <p>Use the Flightdeck {exporterVersion} command-line tool to export any of the 50 tensor workflows. Each workflow below lists its inputs, outputs, Blyx source and Nest installation command. <a href="https://nest.blyx-lang.space/tools/flightdeck.html">Exporter record on Nest</a>.</p>
        <p>For example, <code>flightdeck bundle adamw-step 2x3 1x4 2x3</code> writes one StableHLO module. It contains an entry point for each of the two distinct shapes. Use <code>flightdeck list</code> to find the other workflows.</p>
        <p>Run <code>flightdeck plan adamw-step 2 3</code> to inspect the declared input and output sizes before exporting. The eight inputs require 192 bytes and the three outputs require 72 bytes. Temporary buffers and device allocations depend on the backend. <a href="/articles/range-windows#frameworks">Read the worked example</a>.</p>
        <p>Run <code>flightdeck peak-io adamw-step 2x3 3x4 2x3</code> to find the largest declared input and output total across those shapes. The command reports 528 bytes for the 3 × 4 case. The estimate covers the graph’s inputs and outputs.</p>
        <p>On Apple Silicon macOS or Linux x64, run <code>brew install rahulchaube1/blyx/flightdeck</code>. On Windows x64, add the <a href="https://github.com/Rahulchaube1/scoop-blyx">Blyx Scoop bucket</a> and run <code>scoop install blyx/flightdeck</code>.</p>
        <div id="editor" className="actions"><a className="button" href={release}>Download Flightdeck {exporterVersion}</a><a href="/articles/flightdeck">Read the GPU study</a><a href="/articles/matching-status#batches">Test multiple shapes in one module</a><a href="https://marketplace.visualstudio.com/items?itemName=RahulChaube.blyx-flightdeck">Visual Studio Marketplace</a><a href="https://open-vsx.org/extension/RahulChaube/blyx-flightdeck">Open VSX</a><a href={flightdeckEditor}>Download the {collectionEditorVersion} editor (.vsix)</a></div>
    </header><Browser tools={workflows} /></main>;
}
