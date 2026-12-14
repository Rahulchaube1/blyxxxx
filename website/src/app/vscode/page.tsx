import { pageMetadata } from "@/lib/metadata";
import { directAssets, directVersion, editorVersion, editorVsix, guideLink, website } from "@/lib/site";
import ResourcePage from "@/components/ResourcePage";
export const metadata = pageMetadata(
    "Blyx for VS Code",
    "Run a Blyx buffer in the bundled interpreter, navigate project definitions, and debug a single file with the installed language CLI.",
    website + "/vscode",
);
const sections = [
    {
        heading: "Install the Blyx Language extension",
        body: "Choose Extensions → Install from VSIX in desktop VS Code. On Windows x64 and Linux x64, the extension also finds the compiler in Blyx Direct. Choose Blyx: Check with Native Compiler to see source-line and column diagnostics for a saved file.",
        label: "Download Blyx Language " + editorVersion,
        href: editorVsix,
    },
    {
        heading: "Read CSV, JSON and Unicode offline",
        body: "Copy the station-record example into a new .blyx file and choose Blyx: Run File. The bundled interpreter reads a quoted CSV field, selects an exact JSON identifier and counts Unicode scalars. The same source runs in the playground.",
        label: "Open the station-record example",
        href: "/play?example=station-records",
    },
    {
        heading: "Run the bytecode and timer examples",
        body: "Blyx Language " + editorVersion + " runs the portable VM in a worker. A timer can suspend execution and resume the same program with its local variables and remaining instruction budget. Try four short deadlines in the playground and compare the output in your editor.",
        label: "Open the timed samples example",
        href: "/play?example=timed-samples",
    },
    {
        heading: "Run a file",
        body: "Open a .blyx file and choose Blyx: Run File. A standalone program runs in the bundled interpreter. For a file that imports project modules, open its folder as a trusted desktop workspace and install the numerical CLI. The command saves the active file and runs the project with its local imports. Choose Blyx: Run in Bundled Interpreter to run the current buffer explicitly.",
        label: "Editor walkthrough",
        href: guideLink("editor"),
    },
    {
        heading: "Navigate a project and debug a file",
        body: "Install the official Blyx CLI 0.6.0 or later, reopen your trusted project folder and use Go to Definition or Rename Symbol across its modules. Set a line breakpoint, choose Blyx: Debug File and step through a single-file bytecode program to inspect its local variables. Native executables and imported modules are outside this debugger.",
        label: "Follow the editor handbook",
        href: guideLink("editor"),
    },
    {
        heading: "Build or run a native executable",
        body: "Save the file and choose Blyx: Build Native Executable or Blyx: Build and Run Native Executable. Set Blyx › Native Backend to selfhost to compile supported numerical programs on Windows or Linux x64, or leave auto selected for the compiler default. The extension finds blyxc on PATH. You can select an installed compiler through Blyx › General CLI Path.",
        label: "Download the language CLI",
        href: "/download",
    },
    {
        heading: "Extension registries",
        body: "Each registry displays its currently published version. The GitHub download installs version " + editorVersion + " directly.",
        label: "Visual Studio Marketplace",
        href: "https://marketplace.visualstudio.com/items?itemName=RahulChaube.blyx-language",
    },
    {
        heading: "Open VSX",
        body: "Blyx Language also has an Open VSX listing under the RahulChaube namespace.",
        label: "View Open VSX listing",
        href: "https://open-vsx.org/extension/RahulChaube/blyx-language",
    },
    {
        heading: "Blyx Direct for Windows x64",
        body: "Install this VSIX in desktop VS Code to get the self-hosted native compiler. Open a trusted project folder and follow the included walkthrough to add the check, build and run tasks.",
        label: "Download the Windows x64 native extension",
        href: directAssets + "blyx-direct-" + directVersion + "-win32-x64.vsix",
    },
    {
        heading: "Blyx Direct for Linux x64",
        body: "The Linux package bundles the native ELF compiler and a starter workspace. Each task uses the compiler included in the extension. You can inspect its complete Blyx source in the installed package.",
        label: "Download the Linux x64 native extension",
        href: directAssets + "blyx-direct-" + directVersion + "-linux-x64.vsix",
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
        heading: "Use another editor",
        body: "Helix and Neovim can start the same language server with blyx lsp. The handbook includes the settings for both editors and a TextMate bundle for syntax highlighting in IntelliJ IDEA.",
        label: "Open editor setup instructions",
        href: guideLink("editor"),
    },
    {
        heading: "Build your own editor tool",
        body: "Tree-sitter for Blyx 0.2.1 parses .blyx files and includes queries for highlighting and symbol lookup. Choose the Rust crate, Node.js archive or Python package and check the release checksums.",
        label: "Get the parser and queries",
        href: "https://github.com/Blyx-Programming-Language/tree-sitter-blyx/releases/tag/v0.2.1",
    },
    {
        heading: "Install a framework",
        body: "Install a framework’s editor and the numerical Blyx CLI. In a trusted desktop workspace, choose Blyx: Run Installed Framework Example. The command runs a fresh copy and compares its output with the reference shipped in that extension. If a line differs, the output panel shows where.",
        label: "Browse framework extensions",
        href: "/frameworks/editors",
    },
    {
        heading: "Train a model with BlyxTorch",
        body: "BlyxTorch includes offline CPU training, editable Blyx projects and an optional device host for Vulkan GPUs. Fit a classifier on your own features or train a sensor model from the starter workspace.",
        label: "BlyxTorch editor downloads and projects",
        href: "/packages/blyxtorch#editor",
    },
];
export default function Page() {
    return (
        <ResourcePage
            title={metadata.title}
            intro="Start with Blyx Language for editing, navigation and running programs. Blyx Direct adds a bundled native compiler on supported hosts. Flightdeck and BlyxTorch offer optional framework-specific examples and workflows."
            sections={sections}
        />
    );
}
