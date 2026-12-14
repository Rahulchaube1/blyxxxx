import { pageMetadata } from "@/lib/metadata";
import releases from "@/lib/releases.json";
import { condaChannel, distributionRepository, sourceCollectionArchive, sourceCollectionCount, sourceCollectionVersion } from "@/lib/source-channel";
import { assets, cliArticle, cliVersion, directAssets, directRelease, directVersion, guideLink, nestRegistry, nestVersion, nightlyAssets, nightlyRelease, release, website } from "@/lib/site";
export const metadata = pageMetadata(
    "Download Blyx",
    "Install the Blyx compiler on Windows, macOS or Linux. Get the release checksums, package manager commands and installation guide.",
    website + "/download",
);
const targets = [
    ["Windows", "x86-64", "x86_64-pc-windows-msvc.zip"],
    ["macOS", "Apple Silicon", "aarch64-apple-darwin.tar.gz"],
    ["macOS", "Intel x86-64", "x86_64-apple-darwin.tar.gz"],
    ["Linux", "x86-64", "x86_64-unknown-linux-gnu.tar.gz"],
    ["Linux", "ARM64", "aarch64-unknown-linux-gnu.tar.gz"],
];
export default function Download() {
    return (
        <main className="wrap">
            <header className="page-head">
                <img src="/favicon-192.png" width="56" height="56" alt="Blyx" />
                <p className="file-label">Blyx 2026 edition</p>
                <h1>Download Blyx</h1>
                <p>
                    Install the Blyx language CLI to run .blyx files, work with numerical vectors and compile programs. Choose the archive for your operating system.
                </p>
            </header>
            <h2 id="language">Blyx {cliVersion} language downloads</h2>
            <p>All five archives include <code>blyx</code>, <code>blyxc</code>, the toolchain manager and the C/Python embedding library. Use <code>blyx new readings</code> to create a project. Windows and Linux x64 also include a compiler written in Blyx. Select <code>--backend selfhost</code> to build supported numerical programs without a separate compiler.</p>
            <div className="grid">
                {targets.map(([os, arch, suffix]) => (
                    <article className="card" key={suffix}>
                        <h2>{os}</h2>
                        <p>{arch}</p>
                        <a
                            className="button"
                            href={assets + "blyx-v" + cliVersion + "-" + suffix}
                        >
                            Download for {os} {arch}
                        </a>
                    </article>
                ))}
            </div>
            <div className="actions"><a href={assets + "SHA256SUMS"}>Verify your download</a><a href={cliArticle}>What changed in Blyx {cliVersion}</a><a href="/vscode">Blyx Language for VS Code</a><a href={nestRegistry + "/tools/blyxc.html"}>Blyx compiler on Nest</a><a href={nestRegistry + "/install.html"}>Install the Nest {nestVersion} package client</a></div>
            <section className="prose block" id="installer"><h2>Install from your terminal</h2>
                <p>The installer detects your platform, verifies the release download and installs into your user account. Follow the PATH instruction it prints, then run <code>blyx --version</code>.</p>
                <h3>Linux and macOS</h3>
                <pre><code>{"curl --proto '=https' -fsSL https://www.blyx-lang.space/install.sh | sh"}</code></pre>
                <a href="/install.sh">Read the shell installer</a>
                <h3>Windows x64 PowerShell</h3>
                <pre><code>{"& ([scriptblock]::Create((Invoke-RestMethod 'https://www.blyx-lang.space/install.ps1')))"}</code></pre>
                <a href="/install.ps1">Read the PowerShell installer</a>
            </section>
            <p>A Windows runner installed CLI {releases.languageWinGetCheck.version} from the local WinGet manifest and compiled a program through its installed command. <a href={"https://github.com/Rahulchaube1/blyxxxx/actions/runs/" + releases.languageWinGetCheck.run}>Read the installation test</a>. The <a href="https://github.com/microsoft/winget-pkgs/pull/501767">WinGet submission for <code>Blyx.Blyx</code> {releases.languageWinGetCheck.version}</a> is under review. Use the Windows download above until Microsoft lists the package.</p>
            <section className="prose block" id="nightly">
                <h2>Try a signed nightly</h2>
                <p>Use the dated compiler to read quoted CSV, query JSON and index Unicode text on your own computer. On Windows and Linux x64, its self-hosted compiler also reuses short-lived vectors in numerical reductions. <a href="/benchmarks#stream-score">See the million-row example and memory measurements.</a> The release includes archives for the same five platforms as stable. Run the extracted <code>blyx</code> executable with <code>--version</code> and check for <code>{releases.nightlyVersion}</code>.</p>
                <p>If you use the toolchain manager, install the dated tag to repeat the same run. Installation selects the nightly. The last command switches back to your installed stable toolchain.</p>
                <pre>{`blyxup install ${releases.nightlyTag}\nblyxup run ${releases.nightlyTag} --version\nblyxup default stable`}</pre>
                <div className="actions"><a href={nightlyRelease}>Dated archives and platform toolchain managers</a><a href={nightlyAssets + "RELEASE.json"}>Compiler version and source commit</a><a href={nightlyAssets + "SHA256SUMS"}>Archive checksums</a><a href={nightlyAssets + "provenance.sigstore.json"}>Signed build provenance</a><a href="/play?example=station-records">Run the station example</a></div>
            </section>
            <section className="prose block" id="direct">
                <h2>Blyx Direct {directVersion}</h2>
                <p>Build native programs with a compiler written in Blyx. Direct {directVersion} buffers generated files in 4 KiB blocks and emits shorter instructions for common integer operations and branches. Each archive includes the compiler, its source and runnable examples. Run <code>blyxc --version</code> to check your copy.</p>
                <div className="actions">
                    <a className="button" href={directAssets + "blyxc-direct-windows-x86_64.zip"}>Windows x64 ZIP</a>
                    <a className="button" href={directAssets + "blyxc-direct-linux-x86_64.tar.gz"}>Linux x64 tar.gz</a>
                    <a href={directAssets + "SHA256SUMS"}>SHA-256 checksums</a>
                    <a href={guideLink("native-builds")}>Build your first executable</a>
                    <a href="/articles/execution-paths#bootstrap">Measure a compiler rebuilding itself</a>
                    <a href="/articles/packed-readings">Decode a packed sensor reading</a>
                    <a href={directRelease}>Release on GitHub</a>
                </div>
                <h3>Install as blyxc-direct</h3>
                <p>On Linux x64, install from the Blyx Homebrew tap. On Windows x64, add the Blyx Scoop bucket and install the Direct package. Both managers expose the command <code>blyxc-direct</code> so the numerical CLI can be installed alongside it.</p>
                <pre>{"# Linux x64\nbrew install rahulchaube1/blyx/blyx-direct\n\n# Windows x64 · PowerShell\nscoop bucket add blyx https://github.com/Rahulchaube1/scoop-blyx\nscoop install blyx/blyx-direct"}</pre>
                <p>Check the installed version with <code>blyxc-direct --version</code>. <a href="https://nest.blyx-lang.space/tools/blyxc_direct.html">Blyx Direct on Nest →</a></p>
                <p>The Direct {releases.directWinGetCheck.version} Windows package passed a local WinGet installation test that ran its bundled examples. <a href={"https://github.com/Rahulchaube1/blyxxxx/actions/runs/" + releases.directWinGetCheck.run}>Read the installation result</a> or <a href="https://github.com/microsoft/winget-pkgs/pull/497255">check Microsoft’s catalog review</a>.</p>
            </section>
            <div className="prose block">
                <section>
                    <h2>Download Blyx AI tools</h2>
                    <p>Use the published executables with your own data. Each tool’s page has platform downloads, example inputs and release checksums.</p>
                    <div className="actions">
                        <a href="/packages/blyxtorch">Train a neural network with BlyxTorch</a>
                        <a href="/packages/linearfit">Fit a regression with LinearFit</a>
                        <a href="/packages/residualwatch">Monitor errors with ResidualWatch</a>
                        <a href="/packages/modelgate">Compare classifiers with ModelGate</a>
                        <a href="/packages/albatross">Budget worker memory with Albatross</a>
                        <a href="/packages/kinglet">Locate checkpoint byte ranges with Kinglet</a>
                        <a href="/packages/chaffinch">Merge sparse gradients with Chaffinch</a>
                        <a href="/frameworks/flightdeck">Export tensor workflows with Flightdeck</a>
                    </div>
                </section>
                <section id="sources">
                    <h2>Download framework and library source</h2>
                    <p>The {sourceCollectionVersion} source collection includes {sourceCollectionCount} projects with runnable Blyx examples and their expected output. You can install a single dependency with Nest or Conda, or use the ZIP offline.</p>
                    <div className="actions"><a href={sourceCollectionArchive}>Download the source ZIP</a><a href="/packages#install">Package installation commands</a><a href="/frameworks/editors">VS Code framework extensions</a></div>
                </section>
                <section>
                    <h2>Install on Windows with Scoop</h2>
                    <p>On Windows x64, add the Blyx bucket once in PowerShell, then install the compiler or individual AI tools by name.</p>
                    <pre>{"scoop bucket add blyx https://github.com/Rahulchaube1/scoop-blyx\nscoop install blyx/blyx"}</pre>
                    <p>To train from CSV, monitor prediction errors and compare classifiers, install the command-line tools you need.</p>
                    <pre>scoop install blyx/blyxtorch blyx/linearfit blyx/residualwatch blyx/modelgate</pre>
                    <a href="https://github.com/Rahulchaube1/scoop-blyx">Windows manifests and a sample prediction</a>
                </section>
                <section>
                    <h2>Install with Homebrew</h2>
                    <p>
                        On Intel or Apple Silicon macOS and on x86-64 or ARM64 Linux, Homebrew installs
                        the release binary and checks its SHA-256 checksum.
                    </p>
                    <pre>brew install rahulchaube1/blyx/blyx</pre>
                    <a href="https://github.com/Rahulchaube1/homebrew-blyx">Homebrew formula</a>
                </section>
                <section id="arch-linux">
                    <h2>Install on Arch Linux</h2>
                    <p>On x86-64 Arch Linux, install Blyx from the project’s GitHub package recipe. The AUR listing is pending. Run these commands as your regular user.</p>
                    <pre>{`sudo pacman -Syu --needed base-devel git
git clone --depth 1 https://github.com/Blyx-Programming-Language/blyx-distribution.git
cd blyx-distribution/packaging/aur/blyx-bin
less PKGBUILD
makepkg -si
blyxc --version`}</pre>
                    <p>Press <kbd>q</kbd> after reviewing the recipe. The build checks the release checksum and runs a Blyx program that must print <code>42</code> before pacman installs the package. <a href="https://github.com/Blyx-Programming-Language/blyx-distribution/tree/main/packaging/aur/blyx-bin">View the Arch package recipe</a>.</p>
                </section>
                <section id="conda"><h2>Install the compiler with Conda</h2>
                    <p>The official Blyx channel ships a native compiler for Windows x64, Linux x64 and ARM64, and Intel and Apple Silicon macOS. Create an isolated environment and run its project command.</p>
                    <pre>{`conda create -n blyx-dev --override-channels -c ${condaChannel} blyxc=${releases.condaCli}\nconda run -n blyx-dev blyx --version`}</pre>
                    <div className="actions"><a href={condaChannel + "/channeldata.json"}>Channel package index</a><a href={condaChannel + "/compiler-SHA256SUMS"}>Compiler package checksums</a><a href={distributionRepository}>Packaging source and verification</a></div>
                </section>
                <section id="container"><h2>Run the compiler in a container</h2>
                    <p>The public organization image contains the CLI for Linux AMD64 and ARM64. Docker selects the architecture and runs <code>blyxc</code> as the entry point.</p>
                    <pre>{`docker run --rm ghcr.io/blyx-programming-language/blyx:${releases.containerCli} --version`}</pre>
                    <p>For a reproducible build, pin the image index by digest. Docker can also load a downloaded architecture-specific archive for offline use.</p>
                    <pre>{`docker run --rm ghcr.io/blyx-programming-language/blyx@${releases.containerDigest} --version`}</pre>
                    <a href={"https://github.com/Blyx-Programming-Language/blyx-distribution/releases/tag/container-v"+releases.containerCli}>Download the Docker load archives</a>
                </section>
                <section>
                    <h2>Verify and run</h2>
                    <p>
                        Compare the archive’s SHA-256 hash with the release
                        checksums. Extract it, add the executable to PATH, and
                        check the version.
                    </p>
                    <pre>blyxc --version</pre>
                    <div className="actions">
                        <a href={assets + "SHA256SUMS"}>Release checksums</a>
                        <a href={release}>Release on GitHub</a>
                    </div>
                </section>
                <section>
                    <h2>Install the Rust-hosted CLI with Cargo</h2>
                    <p>
                        Install Rust and a host linker to build the hosted CLI from its published source.
                        The release includes the bytecode VM, vector operations and selectable native backends.
                    </p>
                    <pre>cargo install --locked --version {cliVersion} blyxc</pre>
                    <div className="actions">
                        <a href={"https://crates.io/crates/blyxc/" + cliVersion}>Hosted CLI on crates.io</a>
                        <a href="/articles/blyx-030">Run the cosine similarity example</a>
                        <a href={guideLink("installation")}>Installation guide →</a>
                    </div>
                </section>
            </div>
        </main>
    );
}
