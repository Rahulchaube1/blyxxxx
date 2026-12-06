# Iris field study

How much time does a numerical program spend doing arithmetic after it starts? This study measures four reductions on 150 pairs of real measurements with the self-hosted Blyx compiler, Rust, Julia and NumPy. Each launch prints a checked checksum. The committed JSON contains all timings, versions, source-line counts and memory measurements. [UCI dataset](https://archive.ics.uci.edu/dataset/53/iris)

## Reproduce on Linux x86-64

Install Python 3.10 or later, NumPy, GNU time at `/usr/bin/time`, stable Rust and Julia. Extract the Linux x86-64 **main language archive** from Blyx 0.5.0. It contains the numerical `blyxc-selfhost` executable used here. Its SHA-256 is `bb3f4d18a062861bd0556fea5452ad0096811ed665dade8b4793278f9d3c2586`. The results were measured on one logical CPU using NumPy 2.5.5, Python 3.14.4, Julia 1.10.10 and Rust 1.92.0. The bundled compiler's compatibility banner reads `blyxc direct 0.6.0`. [Main language release](https://github.com/Rahulchaube1/blyxxxx/releases/tag/v0.5.0)

```sh
python3 -m venv .venv
.venv/bin/python -m pip install numpy==2.5.5
.venv/bin/python measure.py --compiler /path/to/blyxc-selfhost --julia /path/to/julia --output local.json
```

Use a Python/NumPy combination supported on your machine. The harness records the installed versions, loads only the included data, pins the process and its children to one CPU and sets the BLAS and Julia thread counts to one.

## Workload

The two vectors are sepal length and petal length in centimetres from the corrected `bezdekIris.data` member of UCI's archive. Each program evaluates a dot product, squared distance, cosine similarity and the sum of the left vector, swaps the vectors and repeats for 20,000 passes. The reference uses Python's `math.fsum` and `math.hypot`. Each launch checks both its initial score and its total to relative tolerances of 2 × 10⁻¹³ and 2 × 10⁻¹¹ respectively. Every implementation uses double precision. The input is materialised as literals before the experiment, so parsing CSV contributes no time to the comparison. [Data attribution and transformations](DATA.md)

The Blyx program calls four built-in reductions. Rust fuses its scalar arithmetic into one pass and uses `black_box` to keep each step observable. Julia uses `LinearAlgebra`, including a nonallocating difference reduction. NumPy calls vectorised array operations from a Python loop and allocates an intermediate difference vector. These are readable implementations of the same numerical expression with different execution and allocation costs. Large batches and training full machine-learning models are separate experiments.

## Reading the numbers

| Measure | Timing boundary |
| --- | --- |
| Build | Median of three fresh application builds after one warm-up. The compiler binary and sources run on a local filesystem. Rust uses `-C opt-level=3 -C target-cpu=native`. Julia and NumPy have no separate build step here. |
| Startup | Fresh control process that prints zero. Julia loads LinearAlgebra and Python loads NumPy. The compiled controls are minimal executables. |
| Kernel | Monotonic time inside the running program after one untimed score. Covers the 20,000-pass loop. |
| Full process | Host wall time from launch through printed output and exit. Includes startup, data initialisation, first-use compilation where applicable and the kernel. |
| Peak RSS | GNU time's maximum resident size in KiB during a separate checked launch for each sample. The warm operating-system page cache and shared runtime pages affect this measure. |
| Source lines | Nonblank lines in the handwritten workload implementation, excluding generated numeric constants and the measurement harness. |

Each program runs once as a warm-up before the seven measured process launches. A fixed seed randomises the order of the 28 measured launches. Source-line counts are descriptive and do not measure readability. The optional figure generator uses Matplotlib and reads the JSON directly.

```sh
python3 plot.py local.json chart.png
python3 dataset.py ./fixtures
```

The second command reconstructs the two standalone CSV tools' input files, including the held-out classifier probabilities. It uses only Python's standard library.

## Reference run

The included `linux-x64.json` records seven samples on an Intel Core i5-12450H under WSL2. All four implementations returned the same displayed checksum of 100876969.02692372. The higher-accuracy reference was 100876969.02692638. Medians are rounded for display.

| Implementation | Kernel, ms | Fresh process, ms | Startup control, ms | Peak RSS, KiB | Build, ms | Source lines |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Blyx | 3.25 | 4.59 | 1.51 | 392 | 2.12 | 21 |
| Rust | 2.79 | 4.78 | 2.15 | 2,204 | 140.63 | 26 |
| Julia | 3.38 | 547.46 | 188.26 | 273,624 | — | 19 |
| NumPy | 115.42 | 206.78 | 88.22 | 27,640 | — | 19 |

Study code is available under MIT or Apache-2.0. UCI's data and the derived CSV fixtures use CC BY 4.0. See `DATA.md` for attribution and the original file hash.
