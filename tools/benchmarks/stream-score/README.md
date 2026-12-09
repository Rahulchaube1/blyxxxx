# Scoring a million four-channel readings

[The Blyx program](../../../examples/numerics/stream_score.blyx) makes one vector from each row and immediately takes its dot product with fixed weights. A row starting at level `x` contributes `10x + 20`. The levels cycle from 0 through 7. Each cycle contributes 440 and the final checksum is 55,000,000. The example generates its input in memory.

On a Windows x64 laptop with an Intel Core i5-12450H, the self-hosted compiler at [the baseline revision](https://github.com/Rahulchaube1/blyxxxx/commit/6f7426208f70fce2e040c177818363a29487847e) generated an executable whose median peak working set was **66.84 MiB**. With the frame allocation change it was **5.77 MiB**. Median elapsed times were **61.80 ms** and **39.09 ms**. The measured programs both printed the checked total. [Individual runs, binary hashes and host](windows-x64.json)

The baseline requests a new vector from the native arena on each iteration. The new compiler reserves space in the current function's frame when a small dynamic literal is a direct argument to `sum`, `dot`, `squared_distance`, `vec_norm` or `cosine_similarity`. The limit is 16 elements per literal and the reservation must fit within the first 64 eight-byte frame slots. Named or returned vectors, other vector operations and larger literals keep their existing storage rules.

## Reproduce on Windows x64

Run from the repository root with Git and a 64-bit CPython installation. These commands read the baseline compiler directly from Git, build the same program with each compiler, and start each measured executable in a fresh process. The harness uses one warm-up per build followed by nine pairs, alternating the order. Wall time includes process startup. Windows reports the peak resident working set across the program's lifetime.

```powershell
python -c "import pathlib, subprocess; pathlib.Path('baseline.exe').write_bytes(subprocess.check_output(['git', 'show', '6f7426208f70fce2e040c177818363a29487847e:compiler/blyxc/bootstrap/prebuilt/windows-x86_64.bin']))"
Copy-Item compiler/blyxc/bootstrap/prebuilt/windows-x86_64.bin candidate.exe
python tools/benchmarks/stream-score/measure.py baseline.exe candidate.exe
```

## Check the memory budget on Linux x64

The self-host suite compiles the same example and runs its executable under a 32 MiB address-space limit on Linux. The suite also checks argument order, nested and recursive reductions, vectors returned from functions, length errors and the 16-element cutoff.

```sh
install -m 755 compiler/blyxc/bootstrap/prebuilt/linux-x86_64.bin ./candidate
python3 tools/test-self-host.py ./candidate --require-stage1
```

When reporting a reproduction, include the CPU, operating system, compiler hash and checksum along with your timings. Process working set on Windows and the Linux virtual address-space limit measure different things.
