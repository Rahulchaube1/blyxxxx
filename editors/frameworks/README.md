# Blyx framework editors

Each framework has its own VS Code extension ID, bird artwork, runnable starter and versioned installation check. The December 2026 collection contains 65 original framework editions, 100 Workbench framework editions and 50 Flightdeck editions. The release also contains the Workbench and Flightdeck catalog browsers. [Individual downloads and SHA-256 checksums](https://github.com/Rahulchaube1/blyxxxx/releases/tag/framework-editors-2026.12)

## Try a framework

1. Download its VSIX, then choose **Extensions: Install from VSIX** in VS Code.
2. Open a trusted desktop workspace and install the general Blyx CLI and its native toolchain. Open an empty `.vscode/tasks.json`, then select **Snippets: Fill File with Snippet → Verify [framework] (workspace tasks)**. The editor also supplies a single-task snippet for existing configurations.
3. Select **Tasks: Run Task → Blyx: Verify bundled [framework]**. The task runs the installed extension's actual Blyx source. The terminal reports the first failed check or confirms the package passed. Linux and Windows use the same process task.

Copy the extension’s `starter` directory to a writable location, open it as a workspace and choose **Blyx: Run supplied example**. Compare its output with `expected.txt`. The installed-package tasks also work with a Nest dependency in `vendor` or `src/vendor`. These framework checks use the general CLI's `native-run` command. [Blyx CLI installation](https://www.blyx-lang.space/download) · [Blyx Nest](https://nest.blyx-lang.space/)

## Build an edition

`catalog.json` records each Nest slug, import module, release version, prior extension identity and the checksum of the starter in the published VSIX. The builder checks every file in the source project before calling Microsoft's VSIX packager. For packages whose Nest archive contains additional historical editor files or updated artwork, notices, licenses or documentation, the catalog also pins the complete Nest tree. A rebuild records the tree it used in `checks/package.json`. BlyxTorch's universal editor comes from its upstream release so users also receive its native trainers for Windows, Linux and macOS.

With Python 3.10 or newer and `@vscode/vsce@4.1.1` installed, run these commands in the compiler repository. The first example produces a single Wren VSIX. Omitting the slug builds all 215 editions. An official archive-backed install can supply existing source projects via `--packages DIR`, arranged as `DIR/slug/main.blyx` and `DIR/slug/vendor/slug/`.

```sh
python editors/frameworks/build.py --output dist/frameworks --cache .cache/framework-editors wren
python editors/frameworks/collections/build.py --output dist/collections --vsce vsce
```

In the catalog browsers, **Copy versioned Nest install command** pins the selected package. **Copy framework verification command** copies the command for its actual Nest ID. Workbench includes 100 frameworks and 100 libraries. Flightdeck provides source and install commands for 50 training and inference packages.
