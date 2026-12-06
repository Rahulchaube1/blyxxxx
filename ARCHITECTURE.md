# How Blyx runs a program

Start with the command being investigated. Parsing, running bytecode and producing a native file share parts of the implementation but exercise different code.

| Entry point | Code path |
| --- | --- |
| Read a source file | `compiler/blyx_lexer/src/lib.rs` turns source into tokens with byte spans. `compiler/blyx_parser/src/lib.rs` builds items, expressions and statements defined in `compiler/blyx_ast`. |
| Run a program | `compiler/blyxc/src/main.rs` selects the operation. `compiler/blyxc/src/vm.rs` compiles supported expressions into VM instructions and executes them with a step budget. |
| Run in the browser | `compiler/blyxc/src/wasm.rs` drives the same VM. A worker supplies output, diagnostics and clock events. |
| Emit an executable | `compiler/blyxc/src/native.rs` selects a backend. `compiler/blyxc/src/direct_codegen.rs` contains the driver's machine-code emitter. `compiler/blyxc/src/selfhost.rs` locates the shipped, platform-specific companion built from `compiler/blyxc/bootstrap/compiler.blyx`. The Rust lowering also lives in `native.rs`. Different backends accept different programs. |
| Work on static analysis | `compiler/blyx_semantic`, `compiler/blyx_typeck` and `compiler/blyx_bir` contain the semantic analysis, type-checking and intermediate representation components. Trace their actual callers before assuming that a change there affects the CLI or playground. |

To trace an expression such as `a + b`, find the corresponding token, the infix parser rule, the AST binary operator, its VM instruction, and each native backend that supports the operator. Add a regression case that exercises the entry points affected by the change. [Start with one compiler test](HACKING.md)
