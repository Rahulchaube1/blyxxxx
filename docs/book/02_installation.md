# Install Blyx

The hosted compiler runs on Windows x64, Linux x64 or ARM64, and macOS on Intel or Apple Silicon. The self-hosted Direct compiler currently runs on Windows and Linux x64. The release archives include a SHA-256 checksum manifest. [Official downloads](https://www.blyx-lang.space/download)

## Install the stable toolchain

Save the installer, then run it from your own account. On macOS or Linux, use a shell with curl and tar.

~~~sh
curl -fsSLo install-blyx.sh https://www.blyx-lang.space/install.sh
sh install-blyx.sh
~~~

On Windows x64, use PowerShell.

~~~powershell
Invoke-WebRequest https://www.blyx-lang.space/install.ps1 -OutFile install-blyx.ps1
& ./install-blyx.ps1
~~~

Add the bin directory printed by the installer to PATH. Releases that include the toolchain manager install Blyx and the pinned Nest client. Running an installer against a legacy release installs its compiler alone.

~~~sh
blyx --version
blyxc --version
nest --version
blyx new first-project
cd first-project
blyx run
~~~

## Use more than one compiler

The manager keeps verified copies under the current user's .blyx directory. Set BLYXUP_HOME to an absolute path before installation to choose another directory. Installing a compiler makes it active. An exact version can be installed again to verify the available local toolchain.

~~~sh
blyxup install direct
blyxup list
blyxup default stable
blyxup which blyxc
blyxup run direct --version
~~~

The stable channel resolves published hosted versions. The direct channel resolves a self-hosted compiler. To try CSV, JSON and Unicode on your own machine, install the December 6 nightly by date. The version command prints `blyx 0.6.0-nightly.20261206`. The last command selects the stable version you already installed. [Nightly archives, checksums and signed provenance](https://www.blyx-lang.space/download#nightly)

~~~sh
blyxup install nightly-2026-12-06
blyxup run nightly-2026-12-06 --version
blyxup default stable
~~~
