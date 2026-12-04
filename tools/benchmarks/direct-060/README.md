# Reproducing Blyx Direct 0.6.0

The [Windows](windows-x86_64.json) and [Linux](linux-x86_64.json) records identify the 0.5.0 seed, 0.6.0 compiler source and three self-build generations. Each compiler ran with an empty `PATH`. Generation two and three produced identical bytes on each target. The [primary release](https://github.com/Rahulchaube1/blyxxxx/releases/tag/direct-v0.6.0) and the [standalone release](https://github.com/Blyx-lang-space/blyx-direct/releases/tag/v0.6.0) distribute those binaries and the five matching asset digests.

To repeat the optimizer and stream tests, extract the previous and current compiler archives for your OS into separate directories. From the language repository, run the appropriate command.

```sh
python3 tools/test-direct-codegen.py path/to/0.5.0/blyxc path/to/0.6.0/blyxc
```

```powershell
python tools/test-direct-codegen.py path/to/0.5.0/blyxc.exe path/to/0.6.0/blyxc.exe
```

Run [measure-example-code.py](measure-example-code.py) with the same two compiler paths to reproduce the branch-count example's code size. The script subtracts the native executable code for an empty `main` built by each compiler. The example added 393 bytes in 0.5.0 and 317 bytes in 0.6.0 on both platforms. The whole executable also contains OS headers and the runtime. [Windows measurements](windows-code-size.json) · [Linux measurements](linux-code-size.json)

On Linux x86-64, run the two downloaded release archives through [the offline verifier](../../verify-direct-empty-root.py). It creates an empty filesystem and a fresh network namespace, then drops privileges before running the seed, the three compiler generations and their executables. The [offline record](empty-root.json) contains all sixteen commands and the file inventories. The branch-count example produced 3, 3 and 2.
