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

## Inspect native Blyx source locations on Windows

In a source build containing Windows symbol support, open an x64 Visual Studio
Developer Command Prompt. Use Python 3.9 or later and the Microsoft linker. The
Python packager uses the standard library. To select a particular interpreter,
set `BLYX_PDB_PYTHON` to its executable. A full path passed to `--linker` can
select `link.exe`, `lld-link.exe` or the Rust toolchain's `rust-lld.exe`.

```powershell
blyx build main.blyx math.blyx --backend selfhost --debuginfo -o app.exe
.\app.exe
```

The compiler prints the path of the sibling `blyx-<sha256>.pdb` referenced by the
executable. Keep the two files together and preserve the PDB basename when moving
the program. The PDB contains original absolute source paths, checksums, function
ranges and executable statement lines. Set a source breakpoint in Visual Studio
or WinDbg, or pass a machine address to `llvm-symbolizer --obj=app.exe`. Windows
DbgHelp can look up both the address of a source line and the source line of an
address. If the source moved, use your debugger's source-file mapping.

The self-hosted compiler records file-relative parser byte offsets while it emits
machine instructions. A COFF object with those exact instruction bytes supplies
its CodeView records to the PDB linker. The packager verifies the linked code's
section number, address and bytes before adding its symbol identifier to the
original PE. Installing the immutable PDB first keeps a previous executable
debuggable when another build fails. Older PDBs can still belong to saved copies
of an executable.

Use a full build for this debug path. It supports the Windows x64 self-hosted
subset. The PDB covers source positions and function names. Native variable
locations and unwind information remain separate work. VS Code's bytecode DAP
has its own stack and locals. This Windows symbol path is a source change after
both the stable CLI 0.6.0 and the December 6, 2026 nightly.

Run `python tools/test-windows-pdb.py target/debug/blyx.exe` on Windows for a
two-file example checked by both DbgHelp and LLVM. [Microsoft CodeView reference](https://github.com/microsoft/microsoft-pdb/tree/master/include) · [LLVM PDB format](https://llvm.org/docs/PDB/index.html)
