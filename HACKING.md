# Your first compiler change

Install stable Rust with Cargo, then clone the public compiler. The lexer test below is small enough to run without building the website or native backend. A first build may need to download crates.

```sh
git clone https://github.com/Rahulchaube1/blyxxxx.git
cd blyxxxx
cargo test --locked -p blyx_lexer --lib tests::test_nested_block_comments -- --exact
```

The selected test lexes `/* /* nested */ */ let` and expects the next token to be `let`. Its implementation and regression case are in `compiler/blyx_lexer/src/lib.rs`. Check that Cargo reports one passing test.

Run the full parser tests and a real program when changing syntax.

```sh
cargo test --locked -p blyx_parser
cargo run --locked -p blyxc -- run examples/ml/linear_fit.blyx
```

The example prints 2 and 10 on successive lines. For a release change, run `cargo fmt --all -- --check`, the affected workspace tests, and `node tools/export-handbook.mjs --check` when editing handbook sources. See the [code map](ARCHITECTURE.md), [contribution guide](CONTRIBUTING.md), and [language specification](docs/specification.md).
