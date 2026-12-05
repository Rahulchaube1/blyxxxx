# Native compiler evidence for Blyx 0.5.0

The language archive includes a self-hosted x86-64 compiler, `blyxc-selfhost`, alongside the default CLI. Its source is [compiler.blyx](../../../compiler/blyxc/bootstrap/compiler.blyx). The executable retains its component version banner, `blyxc direct 0.6.0`. The two files below were built and executed on their respective operating systems. The Linux test ran under WSL2.

| Platform | Bytes | SHA-256 of the executable | Local test record |
| --- | ---: | --- | --- |
| Linux x86-64 | 109,890 | `bb3f4d18a062861bd0556fea5452ad0096811ed665dade8b4793278f9d3c2586` | [Linux tests](linux-x86_64.json) |
| Windows x86-64 | 108,032 | `581d15fbd076cc6d5e725b1dc79ab30d5c33dc9ae47ca9e0f10af98b39d807cf` | [Windows tests](windows-x86_64.json) |

## Reproduce the build

Download the archive for your OS from the [previous self-hosted compiler release](https://github.com/Blyx-lang-space/blyx-direct/releases/tag/v0.6.0). The Linux tarball has SHA-256 `b32125428e372ce74f492e852985789f3683bf40519dc0d33dd18c66d45bf618`. The Windows ZIP has SHA-256 `3ba25bd4b31b4992cce0cc9b52d20e090ce5e1f4c9699d8f27b1421adc944790`. From this repository, pass the path to the bundled 0.5.0 compiler and the extracted seed executable to the verifier.

```sh
python3 tools/benchmarks/native-language-050/verify.py /path/to/blyxc-selfhost --seed /path/to/seed/blyxc --record reproduced.json
```

On Windows use `python`, `blyxc-selfhost.exe` and the extracted `blyxc.exe`. The verifier checks the seed digest and compiles the same source three times, passing each executable to the next stage. It compares the last two files byte for byte with the release candidate. Every compiler and every compiled program runs with an empty `PATH`. The Linux ELF contains no interpreter or dynamic segment. The Windows PE imports console, file, allocation and clock functions from `KERNEL32.dll`, and a command-line argument parser from `SHELL32.dll`. The JSON records include the full import table and generation digests.

On Linux the same self-build was repeated inside a fresh root filesystem with only the verified seed, the compiler source and an empty working directory. The compiler ran as UID 65534. Its network namespace contained only loopback. The harness ran outside this filesystem and recorded all 18 compile and execution commands, including the [floating-point and timing example](native-values.blyx). [Filesystem inventory and transcript](empty-root.json)

```sh
sudo unshare --net python3 tools/verify-direct-empty-root.py /path/to/blyxc-direct-linux-x86_64.tar.gz compiler/blyxc/bootstrap --main-language 0.5.0
```

## What the programs check

- A recursive Fibonacci function returns 6,765, a four-coordinate dot product returns 20, the monotonic clock advances and a deadline wait returns at or after its target.
- 538 decimal literals round trip through binary64. The tests include ties near 1, the minimum subnormal, the largest finite value, overflow to signed infinity and underflow to signed zero. Printing uses the shortest round-tripping digits in fixed decimal notation. The `e` syntax accepts signed decimal exponents.
- Cosine returns −1 for opposite vectors built from the smallest subnormal and a value of magnitude 10³⁰⁰. Empty or mismatched vectors, zero norms and nonfinite coordinates produce a checked error. Twenty-two additional pairs exercise lengths 15 through 65, cross-lane cancellation and signed nonintegral data. The reference uses exact binary64 input values converted to decimal and a 120-digit working precision.
- For vectors with at least 16 coordinates on AVX2/FMA hardware, reductions use a checked vector path. Exact reductions can finish in one pass. Rounding during a safe reduction triggers a second, compensated dot product. Exceptional intermediates or extreme squared norms use separate rescaling of the two inputs. The compiler restores the caller’s floating-point control settings after probing the fast path.
- [formatter.py](formatter.py) compares the two runtime routines embedded in compiled Blyx programs with the raw routines reused by the hosted backend. `--write` regenerates the raw copies from the native compiler.

[check-display.py](check-display.py) also compiles and runs 7,054 input rows, including neighbors of decimal and binary powers, ties, signed zero and nonfinite values. Its oracle derives the shortest decimal spelling from exact rational rounding intervals. On both platforms the SHA-256 of the ordered input-and-output transcript was `78908bf61bd49a5810ff81e33385a9f2a7c0967de85cbcec9d9d123af725292a`. Rust's standard `f64` display operation independently gave the same transcript.

```sh
python3 tools/benchmarks/native-language-050/check-display.py /path/to/blyxc-selfhost
```

## Original measurement and release measurements

The [original source record](source-point.json) independently reproduces the 96,682-byte Linux executable from [commit 44b55d9](https://github.com/Rahulchaube1/blyxxxx/commit/44b55d9690f1ebb3e371dccc79c5e40c5ed237af). Its SHA-256 begins `8da77797`. The fingerprints in the table above identify the corrected compiler. For timing work, the [native vector and deadline study](../native-vectors-050/) contains the workload and measurement procedure. Clock and deadline behavior depends on the host scheduler.
