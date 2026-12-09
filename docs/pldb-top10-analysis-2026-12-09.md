# PLDB Language & Creators Ranking Analysis — December 9, 2026

This report analyzes Blyx's live standing on the [Programming Language Database (PLDB)](https://pldb.io/concepts/blyx.html) and the [PLDB Creators list](https://pldb.io/lists/creators.html#q=Rahul%20Chaube), explains the exact ranking code implemented in [`breck7/pldb` (`Computer.js`)](https://github.com/breck7/pldb/blob/main/Computer.js), and maps the concrete engineering and adoption milestones required to climb toward the top tiers without manipulating or fabricating metrics.

## 1. Live Status as of December 9, 2026

Following the merge of [breck7/pldb#701](https://github.com/breck7/pldb/pull/701) (`330db15`, merged `2026-12-09T10:28:40Z`), PLDB republished its live dataset (`N = 5,188` tracked concepts, `1,789` creators):

- **Blyx overall PLDB rank:** **#694** (up from **#2,203** earlier on December 9), between `#693 RISC-V` and `#695 Volt`, and ahead of `#698 VLC` and `#699 Morse code`.
- **Rahul Chaube on `pldb.io/lists/creators.html`:** **Row #592 of 1,789 creators**, with **`topRank = 694`** (`Blyx`).

### How PLDB computes the Creators ranking

In `breck7/pldb/Computer.js` (`Tables.creatorsTable`), PLDB does **not** assign a separate personal score to creators. Each creator's row is sorted strictly ascending by:

```text
topRank = min(rank of every PLDB concept attributed to that creator)
```

As a result, the Top 10 Creators on `pldb.io/lists/creators.html` are simply the creators of PLDB's Top 10 overall concepts (`#1 Brendan Eich` for JavaScript through `#10 Rasmus Lerdorf` for PHP). Moving into the Top 10 Creators is mathematically identical to moving Blyx into the Top 10 overall concepts on PLDB.

## 2. Exact Five-Pillar Formula and Gap to Top 10

With `N = 5,188` concepts (maximum theoretical score `5 × 5,188 = 25,940`), `Computer.js` computes:

```text
PLDBScore(x) = 5*N
             - Rank_users(x)
             - Rank_foundation(x)
             - Rank_jobs(x)
             - Rank_inboundLinks(x)
             - Rank_measurements(x)
```

Each category rank is 0-indexed (`0` is best, ties receive the same rank). Every point of rank penalty reduces `PLDBScore` by 1.

| PLDB Pillar | Blyx Today (`#694`) | Blyx Category Rank (Penalty) | `#10 PHP` (Top-10 Floor) | `#11 Go` | `#15 TypeScript` | `#20 Rust` | `#41 Zig` | `#107 C3` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| **Users (`numberOfUsersEstimate`)** | **1,002** | **867** | 2,362,840 | 701,860 | 231,922 | 333,831 | 46,886 | 5,038 |
| **Measurements (`measurements`)** | **16** | **780** | 101 | 98 | 91 | 91 | 45 | 109 |
| **Inbound links (`inboundLinksCount`)** | **0** | **505** | 65 | 103 | 185 | 131 | 15 | 1 |
| **Foundation (`foundationScore`)** | **0** | **225** | 61 | 92 | 172 | 120 | 14 | 0 |
| **Jobs (`numberOfJobsEstimate`)** | **0** | **119** | 30,349 | 6,403 | 1,542 | 141 | 0 | 0 |
| **Total `pldbScore`** | **23,444** | **−2,496 total** | **25,827** (−113) | **25,821** (−119) | **25,801** (−139) | **25,767** (−173) | **25,485** (−455) | **24,943** (−997) |

### Mathematical reality of Top 10

To surpass `#10 PHP` (`pldbScore = 25,827`), a language's **combined rank penalty across all five categories must be at most `112`**.

1. **Zero jobs alone disqualifies Top 10:** Every concept with `numberOfJobsEstimate = 0` ties at `catRank = 119` (`-119` points). Even if Blyx were `#0` in all other four categories, `0` jobs alone yields a score of `25,821` — still below `#10 PHP`.
2. **All five pillars must rank near the top simultaneously:** Even Go (`#11`), TypeScript (`#15`), and Rust (`#20`) sit outside PLDB's overall Top 10 despite 14–17 years of global industry adoption.
3. **Why PR #701 jumped Blyx from `#2,203` to `#694`:** Adding `packageRepository https://nest.blyx-lang.space/` increased `numberOfUsersEstimate` from `2` (`website=1 + githubRepo=1`) to `1,002` (`+1,000` for an active package repository in `Computer.js`) and raised `measurements` from `13` to `16`.

## 3. Exact Signal Breakdown in `Computer.js`

PLDB derives its five pillars from explicit public signals:

- **`numberOfUsersEstimate`**: `linkedInSkill` + `subreddit memberCount` + `projectEuler members` + `meetup members` + `githubRepo stars` + `repoStats committers` + `3 × githubRepo forks` + `wikipedia dailyPageViews × 5` + `packageRepository (+1000)` + `annualReport (+1000)` + `linguistGrammarRepo (+200)` + `codeMirror (+50)` + `wikipedia (+20)` + `website (+1)` + `githubRepo (+1)`.
- **`numberOfJobsEstimate`**: `round(linkedInSkill × 0.01) + indeedJobs`.
- **`foundationScore`**: count of PLDB concepts listing `blyx` in `writtenIn`.
- **`inboundLinksCount`**: count of PLDB concepts linking to `blyx` via relationship fields (`writtenIn`, `influencedBy`, `compilesTo`, `dialectOf`, `related`, etc.).
- **`measurements`**: count of verified factual fields and language features documented in `concepts/blyx.scroll`.

## 4. Engineering Upgrades Shipped on December 9, 2026

Comparing Blyx against the 15 highest-ranked programming languages in PLDB highlighted four concrete everyday capabilities missing from Blyx's core runtime and external CI workflow. All four are now implemented, tested, and verified in this repository:

1. **Disk Output & Filesystem API (`std::fs` → `canWriteToDisk`):** Added `write_text`, `append_text`, `create_dir`, `is_dir`, and `remove_file` alongside `read_text`, `is_file`, and `path_join` in the native host runtime ([`native_host.rs.inc`](../compiler/blyxc/src/native_host.rs.inc), [`native.rs`](../compiler/blyxc/src/native.rs)), enabling real CLI tools and data pipelines to produce output files.
2. **Built-in Assertions (`assert!` / `assert_eq!` → `hasAssertStatements`):** Implemented across the parser, bytecode VM, WebAssembly playground runtime, direct x86-64 ELF backend, and native Rust backend so projects can write self-verifying test suites without external golden files.
3. **Executable Top-Level Constants (`const NAME: TYPE = EXPR;` → `hasConstants`):** Implemented compile-time evaluation, static type checking, lexical shadowing, and immutability enforcement across single-file VM, multi-module VM, WebAssembly, direct x86-64 ELF, and native Rust builds.
4. **Unix Shebang Support (`#!/usr/bin/env blyx` → `canDoShebang`):** Updated [`blyx_lexer`](../compiler/blyx_lexer/src/lib.rs) to skip a leading `#!` line at byte offset 0 while preserving `#![...]` inner attribute syntax.
5. **One-Step External CI Action ([`actions/setup-blyx/action.yml`](../actions/setup-blyx/action.yml)):** Added a reusable, SHA-256-verified composite GitHub Action covering all five published release platforms so independent projects can run Blyx in CI in minutes ([`docs/ci-setup.md`](ci-setup.md)).
6. **Automated Executable PLDB Feature Verifier ([`tools/verify-pldb-features.py`](../tools/verify-pldb-features.py)):** Executes 50 standalone Blyx programs against `blyxc` to prove every boolean language feature claim before it is ever documented or proposed to PLDB.

## 5. Honest Four-Stage Roadmap

Simulation against the live `N = 5,188` dataset shows what each genuine milestone achieves:

| Stage | Realistic Target | What Drives It (100% Genuine — Zero Gaming) |
| --- | --- | --- |
| **Stage 1: Complete Verified Metadata & Core Tooling** | **Overall `#130–#260`** · Creator Row `#160–#280` | Document Blyx's verified self-hosted implementation (`writtenIn blyx rust`), tokens, keywords, LSP/DAP, download/spec/release links, and the 50 executable-verified `has*`/`can*` features in `concepts/blyx.scroll` (only after maintainer review). |
| **Stage 2: Independent External Adoption** | **Overall Top 100** (`~#70–#100`) | Real third-party projects running Blyx in CI for 30+ days via `setup-blyx`; organic GitHub repositories reaching GitHub Linguist eligibility (`+200` users); CodeMirror, Pygments, Monaco, ANTLR, Compiler Explorer, and Exercism integrations; first independent tools/DSLs written in Blyx (`foundationScore` + `inboundLinks`). |
| **Stage 3: Community & Production Ecosystem** | **Overall Top 50** (`~#30–#50`) | Sustained external contributor base, active user communities (forums/Reddit/Discord/Meetups), independent press/conference coverage earning Wikipedia notability, 10+ tools/languages built with or influenced by Blyx, and initial commercial adoption/jobs. |
| **Stage 4: Industry-Scale Mainstream Language** | **Overall Top 10** & **Top 10 Creators** | Multi-year organic scale matching PHP/Ruby/Perl/Go: `~400,000–600,000+` PLDB user estimate, `~6,000–12,000+` job estimate, and `~60–100+` other PLDB-tracked languages/compilers/tools written in or influenced by Blyx. |

## 6. Reproducing the Feature Verification

Build the compiler and run the automated 50-feature executable suite:

```sh
cargo build --locked -p blyxc --bin blyxc
python3 tools/verify-pldb-features.py target/debug/blyxc
python3 tools/verify-pldb-features.py target/debug/blyxc --scroll
python3 tools/test-setup-blyx.py
```

The `--scroll` flag outputs only PLDB feature properties whose corresponding Blyx test programs compiled and passed on the current build. Any proposed update to `breck7/pldb` must rely strictly on verified capabilities and publicly auditable links.
