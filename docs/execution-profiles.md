# Choosing an execution profile in Blyx 0.6

Start with `blyxc run file.blyx` for a portable numerical program. To test whether the same source fits the bundled native compiler, request it explicitly:

```sh
blyxc build file.blyx --backend selfhost -o program
```

On Windows use `-o program.exe`. The 0.6.0 language archive supplies the companion compiler. This backend targets the documented numerical subset on Windows and Linux x86-64. Keep the companion alongside the driver. Some hosted native programs need Rust and a linker at build time. A successful run in the browser alone does not establish native build support. See the [profile table and embedding contract](spec/0.6.md).

## A boundary worth testing

```blyx
fn overflow(n: i64) -> bool { n + 1 > 0 }
fn main() {
    let max = 9223372036854775807;
    println!(false && overflow(max));
    println!(true || overflow(max));
}
```

Both right operands are skipped. The program prints `false` then `true`. Change the first operand to `true` and the addition must execute and trap. An optimizer that speculatively evaluates both operands or assumes signed overflow is impossible can change the observable result. The [conformance cases](../tests/conformance/0.5/cases.json) also check the output printed before a trap.

Run the cross-profile suite from a checkout with Node and a released CLI. Supply the compiler path for your host:

```sh
node tools/test-language-conformance.mjs --cli /path/to/blyxc --selfhost
```

The suite uses the checkout's WebAssembly artifact unless supplied with `--wasm PATH`. Record the checkout, CLI version, target, and WASM artifact with any result. The cases exercise a shared subset. They do not establish equivalence for all programs or host interfaces.
