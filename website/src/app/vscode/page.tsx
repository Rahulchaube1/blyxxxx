import { pageMetadata } from "@/lib/metadata";
import { directAssets, guideLink, repository, website } from "@/lib/site";
import ResourcePage from "@/components/ResourcePage";
export const metadata = pageMetadata(
    "Blyx for VS Code",
    "Run the current Blyx buffer, see parser diagnostics while editing, and use syntax highlighting and snippets.",
    website + "/vscode",
);
const sections = [
    {
        heading: "Blyx Direct for Windows x64",
        body: "Install this VSIX in desktop VS Code to get the self-hosted native compiler. Open a trusted project folder and follow the included walkthrough to add the check, build and run tasks.",
        label: "Download the Windows x64 native extension",
        href: directAssets + "blyx-direct-0.2.0-win32-x64.vsix",
    },
    {
        heading: "Blyx Direct for Linux x64",
        body: "The Linux package bundles the native ELF compiler and a starter workspace. Each task uses the compiler included in the extension. You can inspect its complete Blyx source in the installed package.",
        label: "Download the Linux x64 native extension",
        href: directAssets + "blyx-direct-0.2.0-linux-x64.vsix",
    },
    {
        heading: "Install Blyx Direct from your editor",
        body: "Search for RahulChaube.blyx-direct in desktop VS Code. Open the Blyx Direct walkthrough to add workspace tasks for the native compiler.",
        label: "Blyx Direct on Visual Studio Marketplace",
        href: "https://marketplace.visualstudio.com/items?itemName=RahulChaube.blyx-direct",
    },
    {
        heading: "Blyx Direct on Open VSX",
        body: "The Open VSX listing provides a native package for Windows x64 and another for Linux x64. Each includes the same compiler as its corresponding GitHub archive.",
        label: "Open the Blyx Direct listing",
        href: "https://open-vsx.org/extension/RahulChaube/blyx-direct",
    },
    {
        heading: "Install a framework",
        body: "Choose a Blyx framework to get its editor extension, example and installation instructions. Each framework also has a direct VSIX download.",
        label: "Browse framework extensions",
        href: "/frameworks/logos",
    },
    {
        heading: "Train a model with BlyxTorch",
        body: "BlyxTorch 0.4.0 includes offline CPU training, two editable Blyx projects and an optional device host for Vulkan GPUs. Fit a classifier on your own features or train a sensor model from the starter workspace.",
        label: "BlyxTorch editor downloads and projects",
        href: "/packages/blyxtorch#editor",
    },
    {
        heading: "Install the Blyx Language extension",
        body: "Choose Extensions → Install from VSIX in desktop VS Code. Version 1.4.0 bundles the smaller vector runtime and a squared_distance snippet. Use Blyx: Run File to try it. Install Blyx Direct on Windows x64 or Linux x64, then choose a fresh output filename.",
        label: "Download Blyx Language 1.4.0",
        href: repository + "/releases/download/editor-v1.4.0/blyx-language-1.4.0.vsix",
    },
    {
        heading: "Run a file",
        body: "Open a .blyx file and choose Blyx: Run File. The bundled interpreter runs locally and writes to the Blyx output channel.",
        label: "Editor walkthrough",
        href: guideLink("editor"),
    },
    {
        heading: "Extension registries",
        body: "Each registry displays its currently published version. The release download above installs version 1.4.0 directly.",
        label: "Visual Studio Marketplace",
        href: "https://marketplace.visualstudio.com/items?itemName=RahulChaube.blyx-language",
    },
    {
        heading: "Open VSX",
        body: "Blyx Language also has an Open VSX listing under the RahulChaube namespace.",
        label: "View Open VSX listing",
        href: "https://open-vsx.org/extension/RahulChaube/blyx-language",
    },
];
export default function Page() {
    return (
        <ResourcePage
            title={metadata.title}
            intro={metadata.description}
            sections={sections}
        />
    );
}
