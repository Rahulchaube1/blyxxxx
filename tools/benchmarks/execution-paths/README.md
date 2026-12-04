# Measure Blyx execution paths

Run the **Measure Blyx execution paths** GitHub Actions workflow with two full commits from this repository. One selects the hosted compiler and one selects the self-hosted source. The workflow builds the published `blyxc 0.3.0` crate and the specified hosted compiler in release mode on the same Linux x86-64 runner. It downloads the checksummed Blyx Direct 0.5.0 archive and bootstraps the candidate from it. Success requires identical second- and third-generation compiler binaries.

The harness checks every exit status and both Fibonacci answers. The shorter input runs under the interpreter’s default instruction budget. For the larger input it measures four native executables and CPython. Process times include launch, output capture and termination. Build times end at compiler exit. Executing the resulting file and checking its answer happens outside that interval. For a separate self-compilation experiment both compilers build the exact same 0.5.0 source and exercise their output. During direct builds the child process receives an empty `PATH`. The two rustc-backed and CPython controls use the system environment.

Each timing series rotates through the participants, uses two unrecorded warm-ups and retains the following nine samples. The vector workload alternates two 256-coordinate buffers over 4,096 passes. It accumulates a dot product and squared distance in two separately compiled executables. Python integer arithmetic provides the expected checksum. The deadline probe separately records 64 consecutive differences between a requested deadline and the first clock reading after it. Those differences use the native VM's monotonic clock and have units of nanoseconds. They describe one run of a general-purpose operating system.

Run locally on a Linux x86-64 machine with Python 3 and rustc on PATH:

```sh
python3 measure.py \
  --previous-cli /absolute/path/to/0.3.0/blyxc \
  --candidate-cli /absolute/path/to/candidate/blyxc \
  --direct-source /absolute/path/to/compiler.blyx \
  --cli-commit "$CLI_COMMIT" --direct-commit "$DIRECT_COMMIT" \
  --output linux-x64.json
```

For an offline rerun, pass `--previous-direct-archive` with the original 0.5.0 Linux archive. Its SHA-256 is checked in both modes. The JSON contains the complete timing series, CPU model, runtime versions, operating system, source revisions, compiler hashes, fixed-point evidence and executable sizes.
