# Blyx compiler

This Cargo package contains the hosted Blyx driver. On Windows x64 and Linux x64 it also includes the Blyx-written native compiler. The release builds that compiler from its source with a published seed and verifies the resulting executable byte for byte. [Self-hosted compiler source](https://github.com/Rahulchaube1/blyxxxx/tree/v0.6.0/compiler/blyxc/bootstrap)

`blyxc` checks, interprets, and compiles programs written in Blyx. Save this program as `main.blyx`.

```blyx
fn main() {
    println!(dot([2.0, 3.0], [4.0, 5.0]));
}
```

Run `blyxc check main.blyx` to check the syntax, then `blyxc run main.blyx` to print `23`. The run command compiles the program to bytecode and executes it on the built-in virtual machine.

Use `blyxc build main.blyx -o example` for a standalone executable. On x86-64 Linux the driver tries its direct ELF backend for supported integer, control-flow, timer, scalar float and vector programs. The wider hosted native subset lowers to Rust and requires a Rust compiler and host linker. On macOS, the driver uses this hosted path for native builds.

## Project tools in 0.6.0

Run a project with `blyx run` or a source file with `blyx run main.blyx`. The `blyx` executable also serves the language server and debugger protocol used by editors. A project can import its own modules and libraries installed by Nest. [Project commands and examples](https://github.com/Rahulchaube1/blyxxxx/blob/v0.6.0/docs/project-tools.md)

The release archives include a C header, a native shared library and a Python binding for running a Blyx program inside a host application. A host can register a named numeric callback for a program to use through `host_call`. The VM also exposes `parallel_sum` and `parallel_dot` for numerical vectors. [Embedding examples](https://github.com/Rahulchaube1/blyxxxx/tree/v0.6.0/library/bindings)

## Choosing a native backend

| Command | Runs on | Output |
| --- | --- | --- |
| `blyxc build --backend direct main.blyx -o example` | Linux x86-64 | Standalone ELF from the hosted x86-64 emitter |
| `blyxc build --backend selfhost main.blyx -o example` | Windows and Linux x86-64 | Standalone PE or ELF from the compiler written in Blyx |
| `blyxc build --backend rustc main.blyx -o example` | Supported hosts with Rust and a linker | Standalone executable for the wider hosted native subset |

The self-hosted backend accepts multiple source files, for example `blyxc build --backend selfhost main.blyx math.blyx -o example`. On Windows use an output name such as `example.exe`. The binary archives for Windows and Linux also include `blyxc-selfhost` and `share/blyx/compiler.blyx`. After a Cargo installation the driver can run its embedded copy. The component retains its `blyxc direct 0.6.0` banner. The version of this distribution is `blyxc 0.6.0`.

The Linux numerical emitter selects its AVX2/FMA kernels when supported and uses SSE2 on other x86-64 CPUs. These kernels run on the CPU. Its native vector arena retains intermediate allocations for the lifetime of the process. Use the hosted Rust backend for numerical workloads that repeatedly create large, short-lived vectors. The VM and the hosted native backend continue to support their existing workflows.

## Timing and numeric inputs in 0.4.0

The `std::rt` functions share a monotonic clock. Express deadlines in nanoseconds against `clock_ns()` and sleep durations in microseconds. The operating system schedules the process, so it can wake after a deadline.

```blyx
use std::rt;
fn main() {
    let due = clock_ns() + 1000000;
    deadline_wait(due);
    println!(clock_ns() >= due);
}
```

Vector literals can contain more than 65,535 elements on the VM. Cosine similarity scales each input before accumulating its norms and inner product, including for very small and very large finite inputs. It reports an error for zero vectors. Nested block comments and Unicode scalar escapes are supported in the language frontend.

[Installation](https://www.blyx-lang.space/download) · [Language guide](https://doc.blyx-lang.space/) · [Playground](https://www.blyx-lang.space/play)

## Native numeric buffers

Compiled programs can import `std::buffer` to construct vectors at runtime.
`buffer_fill(n, value)` creates an `n`-element f64 vector. `buffer_set(v, i, value)`
returns a vector with the indexed element replaced. Vector copies keep their
original contents. When a program writes back into the same unshared vector,
the native backend reuses its allocation. Negative lengths and out-of-range
indices produce a runtime error.

```blyx
use std::buffer;
fn main() {
    let mut weights = buffer_fill(2048, 0.0);
    weights = buffer_set(weights, 2047, 1.5);
    println!(at(weights, 2047));
}
```

## Connect with Rahul Chaube

[Portfolio](https://www.rahulchaube1.com/) · [GitHub](https://github.com/Rahulchaube1) · [LinkedIn](https://www.linkedin.com/in/rahulchaube1) · [Hugging Face](https://huggingface.co/oncody) · [X](https://x.com/RahulChaube_) · [EverestQ](https://www.everestqai.com/) · [Contact](https://www.rahulchaube1.com/contact)

[Blyx website](https://www.blyx-lang.space/) · [BlyxTorch](https://www.blyx-lang.space/packages/blyxtorch) · [Handbook](https://doc.blyx-lang.space/) · [Community](https://www.blyx-lang.space/community)

Support Rahul’s open-source work through [GitHub Sponsors](https://github.com/sponsors/Rahulchaube1) or [Buy Me a Coffee](https://buymeacoffee.com/rahulchaube).
