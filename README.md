<p align="center"><img src="website/public/blyx.png" alt="Blyx" width="148"></p>

<h1 align="center">Blyx</h1>

<p align="center">
  <strong>An open-source compiled language for numerical workflows — portable bytecode VM, byte-for-byte self-hosted x86-64 native compiler, and zero-install WebAssembly playground.</strong>
</p>

<p align="center">
  <a href="https://github.com/Rahulchaube1/blyxxxx/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/Rahulchaube1/blyxxxx/ci.yml?branch=blyx-main&style=flat-square&label=CI" alt="CI"></a>
  <a href="https://github.com/Rahulchaube1/blyxxxx/releases/tag/v0.6.0"><img src="https://img.shields.io/github/v/release/Rahulchaube1/blyxxxx?style=flat-square" alt="Latest release"></a>
  <a href="https://crates.io/crates/blyxc"><img src="https://img.shields.io/crates/v/blyxc?style=flat-square&label=crates.io" alt="crates.io"></a>
  <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-blue?style=flat-square" alt="MIT or Apache-2.0"></a>
</p>

<p align="center">
  <a href="https://www.blyx-lang.space/play"><strong>Try the Browser Playground</strong></a> &nbsp;·&nbsp;
  <a href="https://doc.blyx-lang.space/">Language Guide</a> &nbsp;·&nbsp;
  <a href="#quick-start">Quick Start</a> &nbsp;·&nbsp;
  <a href="#measured-performance">Benchmarks</a> &nbsp;·&nbsp;
  <a href="https://github.com/Rahulchaube1/blyxxxx/releases/tag/v0.6.0">Releases</a>
</p>

---

## Blyx in 6 lines

Built-in numeric vectors (`len`, `at`, `sum`, `dot`) run identically on the WebAssembly playground, the bytecode VM, and the self-hosted native x86-64 backend:

```blyx
fn main() {
    let readings = [5.0, 7.0, 9.0];
    let weights = [1.0, 1.0, 2.0];
    println!(dot(readings, weights) / sum(weights));
}
```

Outputs **`7.5`**. [Run and edit in your browser](https://www.blyx-lang.space/play?example=weighted-mean) · [Source file](examples/numerics/weighted_mean.blyx) · [Nearest-centroid native example](https://www.blyx-lang.space/play?example=nearest-centroid)

## Why Blyx?

- **Self-hosted native compiler:** `blyxc build file.blyx --backend selfhost` compiles numerical and scalar Blyx programs directly to standalone Linux and Windows x64 executables—and the Direct compiler rebuilds itself byte for byte from Blyx source.
- **One toolchain, multiple targets:** Start in the browser WASM VM, run locally on the bytecode VM (`blyx run`), embed via C headers or Python bindings, or compile natively (`--backend selfhost` or `--backend rustc`).
- **Complete developer tooling in v0.6.0:** `blyx new` / `blyx run` project CLI, Language Server (definitions & rename), bytecode debugger, VS Code & Zed extensions, and SHA-256 verified release archives across Windows, Linux, and macOS.

## Quick start

```sh
# macOS / Linux (Homebrew)
brew install rahulchaube1/blyx/blyx

# Windows x64 (Scoop)
scoop bucket add blyx https://github.com/Rahulchaube1/scoop-blyx
scoop install blyx/blyx

# Any platform with Rust (crates.io)
cargo install --locked --version 0.6.0 blyxc
```

Create and run a project, or check/run/compile a single file:

```sh
blyx new hello && cd hello && blyx run
blyxc check readings.blyx
blyxc run readings.blyx
blyxc build readings.blyx --backend selfhost
```

Need a CI runner, starter repo, or raw binaries? [Release archives & SHA-256 checksums](https://github.com/Rahulchaube1/blyxxxx/releases/tag/v0.6.0) · [Starter template](https://github.com/Rahulchaube1/blyx-starter) · [GitHub Action (`setup-blyx`)](https://github.com/Rahulchaube1/setup-blyx) · [Project commands](docs/project-tools.md) · [Embedding API (C & Python)](library/bindings) · [Native build guide](https://doc.blyx-lang.space/guide/native-builds)

## Measured performance

Reproducible timings captured on Linux x86-64 (each timing includes process startup and verifies output):

| Benchmark | Execution path | Median time | Reproduce |
| --- | --- | ---: | --- |
| Recursive `Fibonacci(22)` | Blyx 0.4.0 bytecode VM (vs. `13.42 ms` in 0.3.0) | **2.96 ms** | [Harness](tools/benchmarks/execution-paths) |
| Recursive `Fibonacci(35)` | Hosted direct native executable | **73.79 ms** | [Raw data](website/public/articles/execution-paths/linux-x64.json) |
| Recursive `Fibonacci(35)` | `rustc`-backed native executable | **49.19 ms** | [Study & graphs](https://www.blyx-lang.space/articles/execution-paths) |
| `LinearFit` (100,000 rows) | Native ridge regression vs. Python / NumPy | [Measured results](https://www.blyx-lang.space/benchmarks#linearfit) | [bench_linearfit.py](tools/bench_linearfit.py) |
| `ModelGate` (100,000 rows) | Binary classifier gate vs. Python CSV | [Measured results](https://www.blyx-lang.space/benchmarks#modelgate) | [bench_modelgate.py](tools/bench_modelgate.py) |

[Native vectors release study](https://www.blyx-lang.space/articles/native-vectors) · [Begin the interactive handbook](https://www.blyx-lang.space/learn) · [Sensor-report walkthrough](https://doc.blyx-lang.space/guide/sensor-report) · [Plain-text handbook (`llms-full.txt`)](https://doc.blyx-lang.space/llms-full.txt)

## A small machine-learning example

Fit a line of the form `y = slope × x` to observations. For a fit through the origin, the least-squares coefficient is `dot(x, y) / dot(x, x)`. The inputs below have equal lengths and a nonzero denominator.

```blyx
fn fit(x: vector, y: vector) -> f64 {
    dot(x, y) / dot(x, x)
}

fn main() {
    let x = [1.0, 2.0, 3.0, 4.0];
    let y = [2.0, 4.0, 6.0, 8.0];
    let slope = fit(x, y);
    println!(slope);
    println!(slope * 5.0);
}
```

The first line of output is `2`, the fitted slope. The second is `10`, the prediction at `x = 5`. [Run the fit](https://www.blyx-lang.space/play?example=linear-fit) · [Walk through the model](https://doc.blyx-lang.space/guide/numerical-models)

| Explore next | Language features | Expected output |
| --- | --- | --- |
| [Greatest common divisor](https://www.blyx-lang.space/play?example=gcd) | Mutable bindings, remainder, and a `while` loop | `6` for 48 and 18 |
| [Threshold classifier](https://www.blyx-lang.space/play?example=threshold) | Vector dot product, bias, and a conditional | `positive` |
| [Smoothed readings](https://www.blyx-lang.space/play?example=smoothing) | Indexed reads and a rolling calculation | `10`, `12`, `15` |

## Build with Blyx frameworks

[Browse the framework directory](https://www.blyx-lang.space/frameworks) for the project walkthroughs, versioned downloads and input contracts.

The [workflow collection 0.3.0](https://github.com/Rahulchaube1/blyxxxx/releases/tag/ecosystem-v0.3.0) includes **51 native commands and 102 reusable source libraries**. Each command accepts its original arguments or a TSV file with named columns. [Avocet](https://www.blyx-lang.space/packages/avocet) calculates how much stock to buy after reservations. [Fulmar](https://www.blyx-lang.space/packages/fulmar) finds the offset a consumer can commit when deliveries finish out of order. [Blackbird](https://doc.blyx-lang.space/guide/blackbird) selects the intended occurrence of a repeated local time.

To try [Warbler](https://www.blyx-lang.space/packages/warbler), extract the native ZIP for your platform and pass four audio samples, a clipping threshold of one and an allowance of one consecutive clipped sample.

```powershell
.\bin\warbler.exe "1,-1,0,0" 1 1
```

On Linux and Apple Silicon macOS, run `./bin/warbler "1,-1,0,0" 1 1`. The four output lines are `1`, `0.5`, `2` and `1`. They give the peak amplitude, mean-square energy, longest clipped run and alert flag. Change the final argument to `2` to clear the alert. [Edit the example in the playground](https://www.blyx-lang.space/play?example=package-warbler) · [Import a library in your own project](docs/ecosystem-packages.md#use-the-workflow-collection) · [Reproduce the benchmarks](https://www.blyx-lang.space/benchmarks#workflows)

Each framework has a bird logo and its own editor extension. Open a framework in the gallery for its VSIX, starter project and installation guide. [Browse the framework birds and editor downloads](https://www.blyx-lang.space/frameworks/logos)

Other Blyx frameworks offer these project walkthroughs.

| Framework | Example project |
| --- | --- |
| <img src="website/public/packages/swiftlet.png" width="32" alt=""> [Swiftlet](https://github.com/Blyx-lang-space/blyx-swiftlet) | Route a book catalog request. [Run the example](https://www.blyx-lang.space/play?example=package-swiftlet) |
| <img src="website/public/packages/shrike.png" width="32" alt=""> [Shrike](https://github.com/Blyx-lang-space/blyx-shrike) | Merge two help-center searches. [Run the example](https://www.blyx-lang.space/play?example=package-shrike) |
| <img src="website/public/packages/bunting.png" width="32" alt=""> [Bunting](https://github.com/Blyx-lang-space/blyx-bunting) | Publish a support-queue report. [Run the example](https://www.blyx-lang.space/play?example=package-bunting) |
| <img src="website/public/packages/wren.png" width="32" alt=""> [Wren](https://github.com/Blyx-lang-space/blyx-wren) | Test an invoice and packing calculation. [Run the example](https://www.blyx-lang.space/play?example=package-wren) |
| <img src="website/public/packages/weaver.png" width="32" alt=""> [Weaver](https://github.com/Blyx-lang-space/blyx-weaver) | Render a file chooser as SVG. [Run the example](https://www.blyx-lang.space/play?example=package-weaver) |
| <img src="website/public/packages/dipper.png" width="32" alt=""> [Dipper](https://github.com/Blyx-lang-space/blyx-dipper) | Import a two-column notes file. [Run the example](https://www.blyx-lang.space/play?example=package-dipper) |
| <img src="website/public/packages/kestrel.png" width="32" alt=""> [Kestrel](https://github.com/Blyx-lang-space/blyx-kestrel) | Replay a bouncing ball across a stalled frame. [Run the example](https://www.blyx-lang.space/play?example=package-kestrel) |
| <img src="website/public/packages/heron.png" width="32" alt=""> [Heron](https://github.com/Blyx-lang-space/blyx-heron) | Audit a sensor heartbeat trace. [Run the example](https://www.blyx-lang.space/play?example=package-heron) |

## Train and evaluate models with Blyx packages

Fit a regression model from a CSV, estimate prediction intervals on held-out examples, and detect persistent errors after deployment. Each package has a tagged source release, executable tests and a browser example. BlyxTorch, LinearFit, ResidualWatch and ModelGate also ship native commands for Windows x64, Linux x64 and Apple Silicon macOS.

| Package | What it does |
| --- | --- |
| <img src="website/public/packages/blyxtorch.png" width="32" alt=""> [BlyxTorch 0.7.0](https://github.com/Blyx-lang-space/blyxtorch/releases/tag/v0.7.0) | Train dense CPU networks with automatic differentiation, mini-batch SGD and Adam, then deploy a standalone native model. [Editor and projects](https://www.blyx-lang.space/packages/blyxtorch#editor) · [Tutorial](https://doc.blyx-lang.space/guide/blyxtorch) |
| <img src="website/public/packages/linearfit.png" width="32" height="32" alt=""> [LinearFit 0.4.0](https://github.com/Blyx-lang-space/blyx-linearfit/releases/tag/v0.4.0) | Train, merge and deploy a single-feature least-squares or ridge regression with an unpenalized intercept. |
| <img src="website/public/packages/conformal.png" width="32" height="32" alt=""> [Conformal 0.3.0](https://github.com/Blyx-lang-space/blyx-conformal/releases/tag/v0.3.0) | Calibrate a regression interval from held-out errors and measure coverage on a separate test set. |
| <img src="website/public/packages/moments.png" width="32" height="32" alt=""> [Moments 0.1.0](https://github.com/Rahulchaube1/blyx-moments/releases/tag/v0.1.0) | Summarize paired observations as they arrive and merge statistics from independent batches. |
| <img src="website/public/packages/residualwatch.png" width="32" height="32" alt=""> [ResidualWatch 0.3.0](https://github.com/Blyx-lang-space/blyx-residualwatch/releases/tag/v0.3.0) | Freeze a reference distribution and monitor later prediction errors for sustained upward or downward shifts. |
| <img src="website/public/packages/cusum.png" width="32" height="32" alt=""> [CUSUM 0.1.0](https://github.com/Rahulchaube1/blyx-cusum/releases/tag/v0.1.0) | Detect persistent shifts in a sequence of standardized observations with a two-sided cumulative sum. |
| <img src="website/public/packages/modelgate.png" width="32" height="32" alt=""> [ModelGate 0.3.0](https://github.com/Blyx-lang-space/blyx-modelgate/releases/tag/v0.3.0) | Compare two binary classifiers on the same observations and stop a release when mistake costs or Brier score regress. |
| <img src="website/public/packages/classification.png" width="32" height="32" alt=""> [Classification 0.1.1](https://github.com/Rahulchaube1/blyx-classification/releases/tag/v0.1.1) | Measure threshold decisions, false alarms, missed positives and their costs. |
| <img src="website/public/packages/calibration.png" width="32" height="32" alt=""> [Calibration 0.1.1](https://github.com/Rahulchaube1/blyx-calibration/releases/tag/v0.1.1) | Check agreement between predicted probabilities and observed outcomes. |
| <img src="website/public/packages/retrieval.png" width="32" height="32" alt=""> [Retrieval 0.1.1](https://github.com/Rahulchaube1/blyx-retrieval/releases/tag/v0.1.1) | Score ranked search or RAG results without giving repeated document IDs extra credit. |
| <img src="website/public/packages/backtest.png" width="32" height="32" alt=""> [Backtest 0.3.0](https://github.com/Blyx-lang-space/blyx-backtest/releases/tag/v0.3.0) | Evaluate forecasts in time order with a gap for delayed observations and disjoint test windows. |

The LinearFit fixture learns a slope of 2 and predicts 11 at x = 5. In the ResidualWatch shift fixture the first alert is data row 5. Download the archives, extract each one and run its command in that directory. In PowerShell use `.\linearfit.exe` or `.\residualwatch.exe`.

```sh
./linearfit fixtures/line.csv --predict 5
./residualwatch fixtures/shift.csv --reference 3 --limit 3
```

The [forecast monitoring example](examples/ml/forecast-monitor) imports LinearFit, Conformal and ResidualWatch in one Blyx application. It trains a model, reports a prediction interval and detects two consecutive forecasts that fall below the actual values.

[Package catalog](https://www.blyx-lang.space/packages) · [Training and monitoring tutorial](https://doc.blyx-lang.space/guide/training-and-monitoring) · [Evaluation tutorial](https://doc.blyx-lang.space/guide/ai-packages) · [Machine-readable catalog](https://www.blyx-lang.space/packages.json) · [Contribute a package](docs/ecosystem-packages.md)

## Self-hosted compiler

Direct 0.6.0 compiles Blyx to standalone Windows x64 and Linux x64 executables. The new release specializes checked integer operations and can branch directly on a comparison. It writes output files in 4 KiB blocks and preserves immediate writes to inherited streams. Build the bundled branch-count example to classify eight delays into groups of 3, 3 and 2. The compiler rebuilds byte for byte from its Blyx source. [Download Direct 0.6.0](https://github.com/Blyx-lang-space/blyx-direct/releases/tag/v0.6.0) · [Build a program and reproduce the checks](compiler/blyxc/bootstrap/README.md)

For the numerical self-hosted compiler, use the main 0.6.0 language archive. It ships `blyxc-selfhost` on x64 Linux and Windows and accepts vector operations and `std::rt`. The standalone 0.6.0 archive above contains the earlier scalar compiler. [Build and measure a native vector program](https://www.blyx-lang.space/articles/native-vectors)

Homebrew on Linux x64 installs Direct with `brew install rahulchaube1/blyx/blyx-direct`. On Windows x64, add the Blyx Scoop bucket shown below and run `scoop install blyx/blyx-direct`. Both expose the executable as `blyxc-direct`. [Package files and platform downloads on Blyx Nest](https://nest.blyx-lang.space/tools/blyxc_direct.html) · [Native VS Code downloads](https://www.blyx-lang.space/vscode)

## Execution paths

| Component | What you can use today |
| --- | --- |
| Language | Functions and recursion, block scope, mutable bindings, conditionals, loops, checked `i64` arithmetic, `f64`, and numeric vectors with `len`, `at`, `sum`, and `dot`. |
| Language CLI 0.6.0 | Use the project commands or run a single file on the bytecode VM. Select the bundled self-hosted compiler on Windows and Linux x64, the Linux hosted direct emitter, or the rustc backend for package imports and native macOS builds. |
| Blyx Direct | Check and compile one or more Blyx files, including the compiler itself, to a Windows x64 or Linux x64 executable. |
| Browser and editor | The playground and Blyx Language 1.7.0 run single files on the WebAssembly VM. Timed programs suspend and resume in the worker. Trusted desktop workspaces can run local module imports through the installed CLI. |

Blyx has its own lexer, parser and interpreter. Nest hosts versioned source packages. For device execution, Flightdeck exports numerical graphs. The release study records the results for 50 workflows on a CPU and an Intel Vulkan GPU. [Package registry](https://nest.blyx-lang.space/) · [Device measurements](https://www.blyx-lang.space/articles/range-windows#frameworks) · [Execution support by toolchain](https://doc.blyx-lang.space/guide/compatibility) · [Roadmap](ROADMAP_PUBLIC.md)

## Reproduce the results

With Rust, Cargo, a host linker, and Node.js installed, run these commands from the repository root.

```sh
cargo test --locked --workspace
cargo run --locked -p blyxc -- run examples/ml/linear_fit.blyx
node editors/code/scripts/prepare.cjs
node tools/test-editor-runtime.mjs
```

The editor test checks the browser examples against their source files and expected output, then exercises the editor worker. CI also runs compiler tests on Linux, macOS, and Windows. [Test harness](tools/test-editor-runtime.mjs) · [CI runs](https://github.com/Rahulchaube1/blyxxxx/actions/workflows/ci.yml)

This project is tested with BrowserStack.
We use [SpeedLab](https://www.browserstack.com/speedlab) to measure how quickly the [Blyx playground](https://www.blyx-lang.space/play) loads.

**Model evaluation.** The ModelGate benchmark reads 100,000 paired predictions, checks all JSON metrics and the exit decision against a Python CSV implementation, and times new processes in rotating order. Reproduce it with the release binary and `python tools/bench_modelgate.py --modelgate ./modelgate`. [Benchmark harness](tools/bench_modelgate.py) · [Raw samples and hashes](website/public/data/modelgate-benchmark.json) · [Measured timings](https://www.blyx-lang.space/benchmarks#modelgate)

**Regression training.** The LinearFit benchmark fits one ridge model on 100,000 rows and checks every result against exact rational arithmetic. It times two Blyx releases, standard-library Python, NumPy reading a CSV, and NumPy with arrays already loaded. [Benchmark harness](tools/bench_linearfit.py) · [Raw samples and executable hashes](website/public/data/linearfit-benchmark.json) · [Timing boundaries and results](https://www.blyx-lang.space/benchmarks#linearfit)

**Language measurements.** On a Linux x86-64 runner, Blyx 0.4.0 ran recursive Fibonacci(22) in a median of **2.96 ms**, compared with **13.42 ms** for the published 0.3.0 interpreter. Each timing includes startup. For Fibonacci(35), the hosted direct executable took **73.79 ms** and the rustc-backed executable took **49.19 ms**. Every sample checked the expected answer. The same study measures compiler self-builds, vector reductions and 64 short deadlines. [Benchmark harness](tools/benchmarks/execution-paths) · [Raw observations](website/public/articles/execution-paths/linux-x64.json) · [Article and graphs](https://www.blyx-lang.space/articles/execution-paths)

## Community, recognition & star the repo

If Blyx is useful or interesting to you, **[star the repository](https://github.com/Rahulchaube1/blyxxxx)** to follow compiler releases and help more developers discover it.

Building an independent Blyx project? Share a public repository with reproducible build/run instructions in [community showcase issue #18](https://github.com/Rahulchaube1/blyxxxx/issues/18). We welcome real projects and useful bug reports, not artificially generated files or mirrored examples. [Read the public adoption evidence](docs/linguist-adoption-evidence-2026-11-20.md) and [the official registration requirements](docs/linguist-readiness.md). GitHub Linguist language registration is **not yet complete**.

**Catalogs, editor support & references:** [Project website](https://www.blyx-lang.space/) · [Nest package registry](https://nest.blyx-lang.space/) · [Conda source collection](https://rahulchaube1.github.io/blyx-packages/) · [Zed extension](https://github.com/Rahulchaube1/zed-blyx) · [PLDB entry](https://pldb.io/concepts/blyx.html) · [PLDB creators](https://pldb.io/lists/creators.html#q=Rahul%20Chaube) · [Wikidata](https://www.wikidata.org/wiki/Q142447781) · [Rosetta Code](https://rosettacode.org/wiki/Category:Blyx) · [cloc PR](https://github.com/AlDanial/cloc/pull/1009) · [scc PR](https://github.com/boyter/scc/pull/849)

<details>
  <summary>Public 14-day repository traffic & framework collection overview</summary>
  <br />
  <!-- blyx-repository-traffic -->
  <p>
    <a href="https://github.com/Rahulchaube1/blyxxxx/blob/codex/github-traffic/README.md#blyxxxx">
      <img src="https://raw.githubusercontent.com/Rahulchaube1/blyxxxx/refs/heads/codex/github-traffic/cards/blyxxxx.svg" alt="Blyx repository traffic for the last 14 days">
    </a>
  </p>
  <p>
    The broader ecosystem on <a href="https://nest.blyx-lang.space/">Nest</a> spans 215 frameworks (100 Workbench event-window frameworks, 65 standalone TSV frameworks, and 50 Flightdeck tensor-export frameworks), each with a runnable batch example and installation check. Try <code>nest add blyxtorch@0.7.0 &amp;&amp; blyxc native-run vendor/blyxtorch/batch_example.blyx</code> or <a href="https://www.blyx-lang.space/frameworks/editors">browse framework editors</a>.
  </p>
</details>

## Project and people

Rahul Chaube created Blyx and leads compiler development. Ujjwal Chaudhury is a core contributor. The project is maintained by Neuroblyx and community contributors. [Rahul on GitHub](https://github.com/Rahulchaube1) · [Rahul on LinkedIn](https://www.linkedin.com/in/rahulchaube1) · [Blyx community](https://www.blyx-lang.space/community)

| Working on | Start here |
| --- | --- |
| Language and toolchain | [Compiler source](compiler/), [examples](examples/), [design proposals](RFC/) |
| Editor and documentation | [VS Code extension](editors/code/README.md), [website contributor guide](website/README.md) |
| Contributing or reporting an issue | [Contribution guide](CONTRIBUTING.md), [issue tracker](https://github.com/Rahulchaube1/blyxxxx/issues), [private security reporting](SECURITY.md) |
| Project stewardship | [Governance](GOVERNANCE.md), [maintainers](MAINTAINERS.md), [support development](https://buymeacoffee.com/rahulchaube) |

The language project is dual-licensed under your choice of the [MIT License](LICENSE-MIT) or [Apache License 2.0](LICENSE-APACHE). The editor extension has its own [MIT license](editors/code/LICENSE).

## Connect with Rahul Chaube

[Portfolio](https://www.rahulchaube1.com/) · [GitHub](https://github.com/Rahulchaube1) · [LinkedIn](https://www.linkedin.com/in/rahulchaube1) · [Hugging Face](https://huggingface.co/oncody) · [X](https://x.com/RahulChaube_) · [EverestQ](https://www.everestqai.com/) · [Contact](https://www.rahulchaube1.com/contact)

[Blyx website](https://www.blyx-lang.space/) · [BlyxTorch](https://www.blyx-lang.space/packages/blyxtorch) · [Handbook](https://doc.blyx-lang.space/) · [Community](https://www.blyx-lang.space/community)

Support Rahul’s open-source work through [GitHub Sponsors](https://github.com/sponsors/Rahulchaube1) or [Buy Me a Coffee](https://buymeacoffee.com/rahulchaube).
