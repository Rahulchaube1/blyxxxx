# Cross-compilation and incremental builds

You can compile a supported Blyx program on Windows, Linux or macOS and produce a freestanding x86-64 Linux executable. The direct backend writes the Linux ELF itself. It needs no target sysroot, Rust compiler or external linker. Run the output on x86-64 Linux or inside x86-64 WSL.

```sh
blyx build examples/basic/loops.blyx --backend direct --target x86_64-unknown-linux-gnu --incremental -o loops-linux
```

Both `x86_64-unknown-linux-gnu` and `x86_64-unknown-linux-musl` work for this backend’s standalone, zero-libc subset. When a cross-built executable is copied from Windows to Linux, use `chmod +x loops-linux` if the transfer did not preserve execute permission.

Use `--target host` to select the platform of the running compiler. This is the default. The self-hosted backend compiles its Blyx subset to the host executable format on Windows x86-64 or Linux x86-64 and accepts multiple input files. It reports an error if you request another target.

## Other Rust-supported targets

The wider hosted backend can invoke a Rust toolchain set up for a particular target. Install the target’s Rust standard library, target linker and sysroot first. For example, a Linux system configured with ARM64 cross tools can use the following command.

```sh
blyx build examples/basic/loops.blyx --backend rustc --target aarch64-unknown-linux-gnu --linker aarch64-linux-gnu-gcc -o loops-arm64
```

`--linker` accepts one executable name or path. The compiler passes each argument separately. `--backend auto` tries direct Linux code generation on its two supported target triples and falls back to the wider backend when required. An explicit linker selects the externally linked backend. Cross-compilation builds an artifact. It does not run that artifact on the host.

## Repeat builds

`--incremental` creates a `.blyx-build` directory beside the output. For direct and self-hosted builds, it verifies the target, exact source bytes, compiler executable and installed output checksum. An unchanged executable keeps its modification time. Reordering or editing a self-hosted input, modifying the output bytes, changing the compiler or changing target invalidates the receipt.

The hosted Rust backend resolves the entire current import graph and uses rustc’s on-disk incremental dependency tracking. It still invokes the target linker on each build so external libraries and linker changes are incorporated. Failed builds preserve the previous executable. To bypass cached work, omit `--incremental`.

```sh
python tools/test-build-targets.py target/debug/blyx
```

On Windows, pass `--wsl` with the Ubuntu distribution installed to execute the cross-compiled ELF as part of the test. On Linux x86-64 the test executes it directly.

## Inspect native Blyx source locations on Linux

The direct x86-64 Linux backend can attach DWARF 4 line tables and function ranges
to an executable. A program compiled on Windows or macOS can be inspected on Linux.

```sh
blyx build main.blyx --backend direct --target x86_64-unknown-linux-gnu --debuginfo -o demo
readelf --debug-dump=decodedline --wide demo
# Supply an address printed by readelf's Starting address column.
addr2line -f -e demo ADDRESS
```

Debug builds preserve function boundaries. Rows identify statements that emit instructions.
The tables record the build machine's absolute source directory and source filename.
Move the source with the executable or configure path substitution in your debugger.
The debug sections add disk space and are outside the loaded execution segment.
Use `--incremental` with or without `--debuginfo`. Changing the debug setting or
the debug source path rebuilds the executable.

Native variable locations, unwind information and Windows PDBs are pending.
The VS Code bytecode debugger has its own stack and locals support.
