# Blyx Direct 0.4.0 compile-time measurements

Each process builds the same source file to a fresh native executable on the same filesystem. The harness alternates which compiler runs first in each pair. It discards two warm-up pairs and reports the median of nine measured pairs. Both compilers wrote identical executables for each workload on each platform. The harness ran those outputs and checked their expected text.

| Workload | Windows 0.3.0 → 0.4.0 (ms) | Linux under WSL2 0.3.0 → 0.4.0 (ms) |
| --- | ---: | ---: |
| Batch counts | 37.895 → 36.927 | 20.394 → 20.532 |
| Build the released 0.3.0 compiler source | 255.655 → 253.730 | 51.499 → 53.131 |
| 768 scoring functions | 376.878 → 396.247 | 47.239 → 46.852 |
| 384 named sensor fields, 1,536 reads | 435.483 → 286.815 | 256.397 → 83.246 |

The field generator emits one function with 384 independent declarations and four passes that sum every field. The resulting program prints `295680`. Direct 0.4.0 indexes local names after the first eight bindings. In this workload the median elapsed time fell by 34% on Windows and 68% under WSL2. Smaller workloads changed in both directions. The 768-function Windows build took about 5% longer. These are end-to-end compilation times from one Intel Core i5-12450H host.

Download and extract both native releases into separate directories. From the language repository, run the following on Linux. Use `python` and the `.exe` paths on Windows.

```sh
python3 tools/bench-direct.py /path/to/0.3.0/blyxc /path/to/0.4.0/blyxc /path/to/0.3.0/compiler.blyx
```

The raw samples record each compiler and source digest, generated executable size and digest, command output and all timing samples. [Windows samples](windows.json) · [Linux WSL2 samples](linux.json) · [Benchmark harness](../../bench-direct.py) · [Field generator](../direct-field-table.blyx)

## Rebuild in an empty filesystem

The separate offline test started with the released 0.3.0 Linux executable, the 0.4.0 compiler source and an empty scratch directory. It ran each compiler as user 65534 with an empty `PATH` in a network namespace with only loopback. The second and third generations matched the public 0.4.0 executable byte for byte. The rebuilt compiler also compiled and ran the two-file reading example, the packed sensor decoder and the status policy. [Inputs, commands, outputs and checksums](empty-root.json) · [Reproduce the test](../../verify-direct-empty-root.py)
