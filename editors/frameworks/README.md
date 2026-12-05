# Blyx framework editors

Each framework has its own VS Code extension ID, bird artwork and installation check. Its starter, batch and window examples include expected output for comparison. This release contains 65 original framework editions, 100 Workbench framework editions, 50 Flightdeck editions and two catalog browsers. [Individual downloads and SHA-256 checksums](https://github.com/Rahulchaube1/blyxxxx/releases/tag/framework-editors-2026.12.05)

## Try a framework

1. Install Blyx Language 1.6.0 and your chosen framework editor. For a downloaded VSIX, choose **Extensions: Install from VSIX**. [Blyx Language editor](https://github.com/Rahulchaube1/blyxxxx/releases/tag/editor-v1.6.0)
2. Install the general Blyx CLI and its native toolchain. Open a trusted workspace, then choose **Blyx: Run Installed Framework Example**. Select the framework and choose **Starter example**, **Batch example** or **Window example**. Older installed editions show the examples they supply.
3. See the program's stdout in the Blyx output channel. The editor compares it with the expected result from that same package. If they differ, it shows the first differing line and column. You can set the general CLI executable in your user settings if it is installed outside PATH.

The workspace tasks also work independently. In an empty `.vscode/tasks.json`, choose **Snippets: Fill File with Snippet â†’ Verify [framework] (workspace tasks)**. Choose **Tasks: Run Task â†’ Blyx: Verify bundled [framework]** to run its installation checks. The snippets also support projects with a Nest dependency in `vendor` or `src/vendor`. To edit examples, copy the extensionâ€™s `starter` directory to a writable location. [Blyx CLI installation](https://www.blyx-lang.space/download) Â· [Blyx Nest](https://nest.blyx-lang.space/)

## Test the copied project

Open the copied starter folder in VS Code. Choose **Tasks: Run Test Task** and select the task for your framework. The 214 updated individual editors run the batch tests first and then the window tests with the installed Blyx CLI. A failed process exits with an error so the task reports the failing suite. Each updated editor declares the Blyx Language extension as a dependency. BlyxTorch 0.7.0 uses its upstream trainer and examples. [BlyxTorch release](https://github.com/Blyx-lang-space/blyxtorch/releases/tag/v0.7.0)

## Build an edition

`catalog.json` records each Nest slug, import module, release version, prior extension identity and the checksum of the starter in the published VSIX. The builder checks every file in the source project before calling Microsoft's VSIX packager. For packages whose Nest archive contains additional historical editor files or updated artwork, notices, licenses or documentation, the catalog also pins the complete Nest tree. A rebuild records the tree it used in `checks/package.json`. BlyxTorch's universal editor comes from its upstream release so users also receive its native trainers for Windows, Linux and macOS.

With Python 3.10 or newer and `@vscode/vsce@4.1.1` installed, run these commands in the compiler repository. The first example produces a single Wren VSIX. Omitting the slug builds all 215 editions. An official archive-backed install can supply existing source projects via `--packages DIR`, arranged as `DIR/slug/main.blyx` and `DIR/slug/vendor/slug/`.

```sh
python editors/frameworks/build.py --output dist/frameworks --cache .cache/framework-editors wren
python editors/frameworks/collections/build.py --output dist/collections --vsce vsce
```

In either catalog browser, **Explore framework examples** opens the batch and window programs and their expected outputs offline. It can also run the individual editor's installed example. **Copy versioned Nest install command** pins the selected package, and **Copy framework verification command** copies the check for that package. Workbench includes 100 frameworks and 100 libraries. Flightdeck provides source and install commands for 50 training and inference frameworks.
