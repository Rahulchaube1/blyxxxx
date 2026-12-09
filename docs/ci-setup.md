# Running Blyx in GitHub Actions CI

External projects can install a verified Blyx toolchain in one step using the composite action bundled in this repository:

```yaml
name: Blyx CI

on:
  push:
  pull_request:

jobs:
  test:
    runs-on: ${{ matrix.os }}
    strategy:
      matrix:
        os: [ubuntu-latest, macos-latest, windows-latest]
    steps:
      - uses: actions/checkout@v4

      - uses: Rahulchaube1/blyxxxx/actions/setup-blyx@blyx-main
        with:
          version: v0.6.0

      - name: Check and run Blyx tests
        run: |
          blyx check
          blyx test
```

## What `setup-blyx` verifies

1. Resolves the runner's exact OS and CPU architecture (`x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, `x86_64-apple-darwin`, `aarch64-apple-darwin`, or `x86_64-pc-windows-msvc`).
2. Downloads both the official release archive and `SHA256SUMS` from GitHub Releases.
3. Verifies the archive's SHA-256 digest before extracting.
4. Adds the installed toolchain directory (`blyx`, `blyxc`, and on x64 archives `blyxc-selfhost`) to `GITHUB_PATH`.
5. Executes `blyxc --version` to confirm the installed binary runs.

## Selecting a dated nightly

To test compiler improvements published after a stable release (such as the December 9 numerical vector storage reuse nightly), pin the dated tag explicitly:

```yaml
- uses: Rahulchaube1/blyxxxx/actions/setup-blyx@blyx-main
  with:
    version: nightly-2026-12-09
```

## Writing self-verifying tests with `assert!`

Tests under `tests/` can check expectations directly with `assert!(cond)`, `assert!(cond, "message")`, and `assert_eq!(left, right)`. Any failed assertion terminates the program with exit status `4`, which causes `blyx test` and CI to fail immediately.

```blyx
const EXPECTED_SUM: i64 = 55;

fn triangular(n: i64) -> i64 {
    let mut total = 0;
    for i in 1..=n {
        total += i;
    }
    total
}

fn main() {
    assert_eq!(triangular(10), EXPECTED_SUM);
    assert!(triangular(0) == 0, "empty sum must be zero");
}
```

If you maintain an independent public repository running Blyx in CI, share the repository link, commit SHA, and compiler feedback in [issue #18](https://github.com/Rahulchaube1/blyxxxx/issues/18).
