# Native integer ranges and stack frames in Blyx Direct 0.5.0

Two experiments use the published 0.4.0 compiler and a 0.5.0 compiler rebuilt from it. Each JSON file records the compiler hashes, platform, program sizes and the individual timing samples.

## Local storage

One accumulator stays live for the entire function. Each of 512 successive blocks adds a temporary local to it and ends. Compiling identical source on either platform produces a 4,104-byte stack frame with 0.4.0 and a 16-byte frame with 0.5.0. Both executables print 4,608. These sizes are the stack reservation in the emitted function prologue. They exclude the operating system, compiler process and executable image.

## Counted loop

The source sums `i & 7` for ten million successive indices and prints 35,000,000. Each observation starts a fresh executable and includes startup and reading stdout. After a warm-up, nine rotating rounds measured each variant. Both platforms were measured on the same workstation. Linux used WSL 2. Background system activity affects these short measurements.

| Platform | 0.4.0 `while` | 0.5.0 `while` | 0.5.0 `for` |
| --- | ---: | ---: | ---: |
| Windows x64 | 127.34 ms | 124.69 ms | 123.06 ms |
| Linux x64 under WSL 2 | 23.94 ms | 21.95 ms | 14.21 ms |

To repeat, run `python tools/benchmark-direct-ranges.py PATH_TO_0_4_0 PATH_TO_0_5_0 results.json` with native compilers for the host OS. [Windows observations](windows-x86_64.json) · [Linux observations](linux-x86_64.json)
