# PLDB & Global Programming Language Ranking Analysis — December 28, 2026

This report updates [`docs/pldb-top10-analysis-2026-12-09.md`](pldb-top10-analysis-2026-12-09.md) against the live **December 28, 2026** [Programming Language Database (PLDB)](https://pldb.io/concepts/blyx.html) dataset (`N = 5,325` tracked concepts, `1,925` listed creators) and the exact ranking source code in [`breck7/pldb/Computer.js`](https://github.com/breck7/pldb/blob/main/Computer.js). It quantifies what is mathematically required to bring **Blyx** (and creator **Rahul Chaube** on [`pldb.io/lists/creators.html`](https://pldb.io/lists/creators.html#q=Rahul+Chaube)) into **Top 100**, **Top 50**, and **Top 5**, and maps Blyx's eligibility across the seven major global programming language rankings.

---

## 1. Live Standing on PLDB (December 28, 2026)

Since December 9, 2026 (when [breck7/pldb#701](https://github.com/breck7/pldb/pull/701) and [breck7/pldb#702](https://github.com/breck7/pldb/pull/702) merged), Blyx climbed from **#2,203 → #694 → #225** out of **5,325** tracked concepts:

- **Blyx overall PLDB rank:** **#225 / 5,325** (`pldbScore = 25,107`, total rank penalty = **1,518**, tied in score with `#224 Frege` and ahead of `#226 Carp`).
- **Rahul Chaube on `pldb.io/lists/creators.html`:** **#246 / 1,925 creators** (`topRank = 225`, sorted strictly ascending by `min(rank)` of concepts created by each person in `Tables.creatorsTable`).
- **Creator Top-50 milestone:** Only **73 of 1,925 creators** have a Top-50 concept on PLDB (`130` have a Top-100 concept). Moving Blyx into PLDB's overall Top 50 automatically places Rahul Chaube inside the top ~73 programming language creators tracked worldwide.

### Exact Five-Pillar Breakdown (`N = 5,325`, `Max Score = 5 × 5,325 = 26,625`)

In `Computer.js` (`calcRanks`), every concept's score is:

```text
PLDBScore(x) = 5*N
             - Rank_users(x)
             - Rank_foundation(x)
             - Rank_jobs(x)
             - Rank_inboundLinks(x)
             - Rank_measurements(x)
```

where each category rank is 0-indexed (`0` = best; ties receive the same rank). Every unit of rank penalty subtracts 1 from `PLDBScore`.

| Concept (Live Dec 28) | Overall Rank | `pldbScore` | Total Penalty | Users (Pen) | Foundation (Pen) | Jobs (Pen) | Inbound Links (Pen) | Measurements (Pen) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| **Blyx (Live)** | **#225** | **25,107** | **1,518** | **1,022 (900)** | **1 (195)** | **0 (119)** | **1 (284)** | **87 (20)** |
| `#100 Brainfuck` | #100 | 25,674 | 951 | 6,460 (347) | 8 (117) | 0 (119) | 10 (113) | 28 (255) |
| `#99 C3` | #99 | 25,676 | 949 | 7,532 (310) | 0 (229) | 0 (119) | 1 (284) | 109 (7) |
| `#53 Crystal` | #53 | 26,072 | 553 | 31,479 (143) | 7 (124) | 0 (119) | 9 (121) | 62 (46) |
| **`#50 TOML` (Top-50 Floor)** | **#50** | **26,104** | **521** | **23,788 (168)** | **220 (15)** | **0 (119)** | **224 (15)** | **31 (204)** |
| `#49 Pascal` | #49 | 26,107 | 518 | 7,708 (309) | 63 (39) | 102 (86) | 69 (39) | 63 (45) |
| `#20 Bash` | #20 | 26,441 | 184 | 61,750 (86) | 244 (13) | 4,774 (35) | 247 (13) | 68 (37) |
| `#18 Rust` | #18 | 26,459 | 166 | 372,289 (30) | 139 (20) | 141 (83) | 153 (19) | 91 (14) |
| `#10 Ruby` | #10 | 26,511 | 114 | 400,025 (28) | 98 (29) | 11,438 (22) | 105 (28) | 109 (7) |
| **`#5 C++` (Top-5 Floor)** | **#5** | **26,567** | **58** | **4,128,238 (4)** | **326 (12)** | **61,098 (5)** | **343 (12)** | **83 (25)** |
| `#1 JavaScript` | #1 | 26,612 | 13 | 5,962,666 (1) | 568 (4) | 63,993 (4) | 623 (4) | 149 (0) |

### Where Blyx's 1,518 Penalty Points Actually Come From

1. **`numberOfUsersEstimate = 1,022` → penalty `900` (59.3% of total penalty):**
   Currently computed from `packageRepository (+1,000)` + `githubRepo.stars (5)` + `3 × githubRepo.forks (9)` + `repoStats.committers (6)` + `website (1)` + `githubRepo (1)`.
2. **`inboundLinksCount = 1` → penalty `284` (18.7% of total penalty):**
   Currently only Blyx's own self-hosted reference (`writtenIn blyx`).
3. **`foundationScore = 1` → penalty `195` (12.8% of total penalty):**
   Currently only `blyx` itself is marked `writtenIn blyx`.
4. **`numberOfJobsEstimate = 0` → penalty `119` (7.8% of total penalty):**
   Computed as `round(linkedInSkill × 0.01) + indeedJobs`.
5. **`measurements = 87` → penalty `20` (1.3% of total penalty):**
   Blyx is already **#22 of 5,325** concepts by `measurements`. Even reaching **#2** (`142` verified measurements, behind only `#1 JavaScript` at `149`) eliminates 19 of those 20 penalty points (`1,518 → 1,499`, rank `#225 → #221`).

---

## 2. Exact Mathematical Simulation: Top 100, Top 50, and Top 5

Every scenario below was computed directly against all 5,325 rows of the live December 28, 2026 `pldb.csv` dataset using the exact tie-breaking rules of `Computer.js`:

| Scenario | Users (Pen) | Foundation (Pen) | Jobs (Pen) | Links (Pen) | Meas (Pen) | Total Penalty | Simulated PLDB Rank |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Live Blyx baseline (Dec 28, 2026) | 1,022 (900) | 1 (195) | 0 (119) | 1 (284) | 87 (20) | 1,518 | **#225** |
| Verified Metadata PR only (`meas = 142`) | 1,022 (900) | 1 (195) | 0 (119) | 1 (284) | 142 (1) | 1,499 | **#221** |
| Metadata + 500 stars + Linguist + WP | 1,950 (658) | 1 (195) | 0 (119) | 1 (284) | 145 (1) | 1,257 | **#149** |
| **Top-100 Path A (Users-led)** | **6,500 (346)** | 1 (195) | 0 (119) | 1 (284) | 145 (1) | **945** | **#99** |
| **Top-100 Path B (Balanced)** | **3,500 (493)** | **3 (160)** | 0 (119) | **4 (170)** | 145 (1) | **943** | **#99** |
| **Top-50 Path A (Zero Jobs)** | **25,000 (161)** | **10 (108)** | 0 (119) | **12 (99)** | 150 (0) | **487** | **#44** |
| **Top-50 Path B (Balanced + LinkedIn)** | **15,000 (217)** | **12 (96)** | **25 (99)** | **15 (89)** | 150 (0) | **501** | **#47** |
| **Top-50 Path C (Users-heavy)** | **50,000 (101)** | **6 (130)** | **20 (101)** | **8 (131)** | 150 (0) | **463** | **#42** |
| **Top-50 Path D (Ecosystem-led)** | **15,000 (217)** | **18 (77)** | 0 (119) | **22 (73)** | 150 (0) | **486** | **#44** |
| Top-20 Floor | 200,000 (46) | 50 (46) | 500 (66) | 60 (44) | 150 (0) | 202 | **#22** |
| Top-10 Floor | 400,000 (29) | 100 (29) | 5,000 (35) | 110 (27) | 150 (0) | 120 | **#12** |
| **Top-5 Floor (C++/Java/C/Python/JS)** | **4,200,000 (4)** | **330 (12)** | **65,000 (4)** | **350 (12)** | 150 (0) | **32** | **#2–#5** |

### Exact Pillar Penalty Ladders (`N = 5,325`)

- **`measurements`:** `87 → 20` | `100 → 11` | `110 → 7` | `120 → 5` | `130 → 1` | `150 → 0`
- **`numberOfUsersEstimate`:** `1,022 → 900` | `2,000 → 653` | `5,000 → 406` | `10,000 → 266` | `25,000 → 161` | `50,000 → 101` | `100,000 → 66` | `4,128,238 → 4`
- **`foundationScore`:** `1 → 195` | `2 → 173` | `3 → 160` | `5 → 136` | `10 → 108` | `20 → 74` | `50 → 46` | `326 → 12`
- **`inboundLinksCount`:** `1 → 284` | `2 → 217` | `3 → 189` | `5 → 153` | `10 → 113` | `20 → 76` | `50 → 47` | `343 → 12`
- **`numberOfJobsEstimate`:** `0 → 119` | `1 → 114` | `10 → 106` | `25 → 99` | `100 → 87` | `500 → 66` | `10,000 → 23` | `61,098 → 5`

### Key Takeaways on Top 50 vs. Top 5

1. **Metadata alone cannot break Top 200:** Even with `#1` worldwide measurements (`150+` facts), a language with `1,022` estimated users and `1` inbound link tops out at `#220`. (`#3` most-measured `speedie` has `129` facts and sits at `#1,394`.)
2. **Top 50 (`≤ 520` total penalty) is realistically achievable within 12–24 months of genuine developer adoption** without needing massive enterprise job boards (`#50 TOML` and `#53 Crystal` both have `jobs = 0`), provided Blyx reaches roughly `15,000–25,000` PLDB estimated users and `10–18` independent PLDB-tracked tools/DSLs/frameworks written in or linking to Blyx.
3. **Top 5 (`≤ 58` total penalty) is multi-year global industry scale:** The current Top 5 (`JavaScript`, `Python`, `C`, `Java`, `C++`) each have **3.8M–6.0M** estimated users, **60k–85k** estimated jobs, and **150–568** other PLDB-tracked languages/tools written in them. Even Rust (`#18`), Go (`#11`), TypeScript (`#14`), and Zig (`#39–#41`) sit outside PLDB's Top 10.
4. **Schema audit findings in `Computer.js`:**
   - `codeMirror` renders `https://github.com/codemirror/codemirror5/tree/master/mode/<slug>` — it only accepts official upstream CodeMirror 5 mode slugs, **not** third-party GitHub URLs.
   - `annualReport` in `Computer.js` line 2121 is unused by any parser (`measures.parsers` defines `annualReportsUrl`, which grants `0` user estimate points).
   - `gdbSupport true` in PLDB is reserved strictly for languages listed on GDB's official `sourceware.org/gdb/` support list; Blyx's DWARF-4 `--debuginfo` + DAP breakpoints belong under `supportsBreakpoints true`.

---

## 3. Global Programming Language Rankings Landscape (2026)

| Global Ranking | Primary Signal | Update Cadence | Eligibility / Entry Gate | Blyx Status (Dec 28, 2026) | Highest-Leverage Unlock |
| --- | --- | --- | --- | --- | --- |
| **PLDB** (`pldb.io`) | 5-pillar rank sum (Users, Foundation, Jobs, Inbound Links, Measurements) | Continuous (GitHub PRs) | Public language with verifiable facts | **Live: #225 / 5,325** (Creator #246 / 1,925) | Verified metadata PR (`meas → 142`), GitHub stars/forks, Linguist, Wikipedia, Reddit/Meetups, LinkedIn Skill, external Blyx-written tools |
| **TIOBE Index** | Search hits for `+"<lang> programming"` across 25 engines (incl. Google, YouTube, Wikipedia, Amazon; Mandarin added Oct 2026) | Monthly (Top 100) | (1) Dedicated Wikipedia article calling it a programming language, (2) Turing-complete, (3) ≥ 5,000 Google hits for `+"Blyx programming"` | Not yet eligible (no Wikipedia article yet) | Independent press/academic citations → English Wikipedia article + organic tutorial/video coverage |
| **GitHub Linguist / Octoverse** | Public `.blyx` files (Linguist) / monthly distinct active contributors (Octoverse Top 10) | Rolling (Linguist) / Annual (Octoverse) | **≥ 2,000 indexed `.blyx` files** in past 12 months excluding forks & owner-controlled repos, across independent developers | TextMate grammar & detection ready (`docs/linguist-adoption-evidence-2026-12-20.md`); waiting on independent repo volume | Community starter kits, hackathons, university labs, Advent of Code / Rosetta Code / CLI tools built by external developers |
| **RedMonk** | GitHub active repos/PRs (via Linguist) × Stack Overflow tag count | Bi-annual (Top 20) | Indexed in GitHub Linguist + active Stack Overflow `[blyx]` tag | Not yet listed | GitHub Linguist acceptance + real Q&A volume on Stack Overflow |
| **PYPL** | Google Trends tutorial searches (`"<lang> tutorial"`) | Monthly (Top ~30) | Sustained global Google search volume for `"Blyx tutorial"` | Not yet listed | YouTube tutorial series (`@Blyx-Lang`), Dev.to / Hashnode / university coursework driving organic tutorial searches |
| **IEEE Spectrum** | Weighted blend of Google, GitHub, Stack Overflow, Reddit, Hacker News, X, Jobs, and IEEE Xplore / arXiv | Annual (Top ~55) | Cross-platform search, discussion, code, and academic citation footprint | Not yet listed (IEEE conference paper prepared) | Peer-reviewed IEEE Xplore publication + GitHub Linguist + HN/Reddit technical traction |
| **Stack Overflow Survey** | Annual poll of ~65,000 developers | Annual | Inclusion on survey language list based on tag & ecosystem traction | Not yet listed | Real-world production users and Stack Overflow tag growth |

### Ecosystem Tooling Already Merged Upstream (Verified Dec 28, 2026)

- **Merged:** [`AlDanial/cloc#1009`](https://github.com/AlDanial/cloc/pull/1009) & [`#1011`](https://github.com/AlDanial/cloc/pull/1011), [`boyter/scc#849`](https://github.com/boyter/scc/pull/849), [`antlr/grammars-v4#5282`](https://github.com/antlr/grammars-v4/pull/5282), [`highlightjs/highlight.js#4692`](https://github.com/highlightjs/highlight.js/pull/4692), [`microsoft/language-server-protocol#2354`](https://github.com/microsoft/language-server-protocol/pull/2354), [`nvim-tree/nvim-web-devicons#663`](https://github.com/nvim-tree/nvim-web-devicons/pull/663), [`breck7/pldb#701`](https://github.com/breck7/pldb/pull/701) & [`#702`](https://github.com/breck7/pldb/pull/702), Open VSX (217/217 frameworks + core extension), VS Code Marketplace (core + 138 synced frameworks), Wikidata (`Q142447781`), Rosetta Code (`Category:Blyx`).
- **Open upstream PRs in review:** `pygments/pygments#3556`, `PrismJS/prism#4251`, `XAMPPRocky/tokei#1408`, `blackducksoftware/ohcount#96`, `radian-software/riju#221`, `adambard/learnxinyminutes-docs#5671`, `alecthomas/chroma#1616`, `microsoft/winget-pkgs#501767`, `conda-forge/staged-recipes#36118`, `github/gitignore#4971`, `helix-editor/helix#16549`, `zed-industries/extensions#8645`, `vscode-icons/vscode-icons#4583`, `material-extensions/vscode-material-icon-theme#3685`, `langserver/langserver.github.io#369`.

---

## 4. Concrete Upgrades Shipped Today (December 28, 2026)

1. **Expanded executable PLDB feature verifier ([`tools/verify-pldb-features.py`](../tools/verify-pldb-features.py)) from 50 → 97 live compiler proofs (`63 true`, `34 false`):**
   - Added multi-file module graph (`hasModules`, `hasExports`), explicit stdlib gating (`hasExplicitStandardLibrary`), runtime vector bounds and homogeneous element checks (`hasBoundedCheckedArrays`, `hasSingleTypeArrays`, `hasLists`), `hasStatements`, `hasGlobalScope`, `hasMultilineStrings`, `hasAccessModifiers`, `hasTypeAliases`, `hasReservedWords`, and DWARF-4 `.debug_line` native ELF verification (`supportsBreakpoints`).
   - Added 34 executable negative probes verifying exact `false` design properties directly against `blyxc` v0.6.0.
2. **Prepared schema-validated `breck7/pldb` PR branch (`Rahulchaube1/pldb:blyx-verified-metadata-2026-12-28`):**
   - Adds 12 verified metadata/relationship fields (`country Nepal`, `domainName blyx-lang.space`, `antlr`, `blog`, `discord`, `forums`, `youtubes`, `demoVideo`, `includeToken use`, `centralPackageRepositoryCount 1`, `compilesTo x86-64-isa rust wasm`, `influencedBy rust python c`) plus 43 newly verified boolean features (`+12 true`, `+31 false`), lifting Blyx from **87 → 142 measurements** (**#2 of 5,325** in PLDB, eliminating 19/20 measurement penalty points).

---

## 5. Legitimate Execution Blueprint: #225 → Top 100 → Top 50

Every step below generates genuine developer adoption and compounds across PLDB, GitHub Linguist, TIOBE, IEEE Spectrum, and PYPL simultaneously:

1. **Merge high-ROI onboarding & PRs immediately (Weeks 1–2):**
   - Submit the prepared `breck7/pldb` verified metadata PR (`meas: 87 → 142`).
   - Merge [`Rahulchaube1/blyxxxx#49`](https://github.com/Rahulchaube1/blyxxxx/pull/49) (above-the-fold README conversion) and keep responding promptly to maintainer review comments on `pygments#3556`, `prism#4251`, `tokei#1408`, `riju#221`, `winget-pkgs#501767`, `conda-forge#36118`, and `zed-extensions#8645`.
2. **Drive organic GitHub stars, forks & external repos (Months 1–6 → unlocks Top 100 & Linguist):**
   - Publish deep technical write-ups (Blyx Direct x86-64 codegen, BlyxPulse zero-VDOM UI, numerical SIMD reductions) on Hacker News, `r/ProgrammingLanguages`, Lobsters, Dev.to, and Hashnode with runnable browser playground links (`www.blyx-lang.space/play`).
   - Run **Blyx Developer Group (BDG)** workshops and university/Nepal/SRM coding challenges using `setup-blyx` and `blyx-starter` so independent developers commit real `.blyx` repositories (target: **2,000+ independent `.blyx` files** → unlocks **GitHub Linguist** + `+200` PLDB users + GitHub language bars + RedMonk tracking).
   - Target **500–2,000+ organic GitHub stars** and **100–300+ forks** (each fork counts `3×` in PLDB's `numberOfUsersEstimate`).
3. **Build verifiable community pillars that PLDB directly measures (Months 2–9):**
   - Launch and grow an active **`r/blyx` subreddit** (every real member adds `+1` to `numberOfUsersEstimate`).
   - Register official **Meetup.com Blyx Developer Groups** (Kathmandu, Chennai/SRM, Online Global — every real member adds `+1`).
   - Encourage real developers & students who learn Blyx to add **Blyx** as a skill on LinkedIn (`linkedInSkill` is the **highest-leverage single signal in PLDB** because it counts simultaneously toward `numberOfUsersEstimate` AND `numberOfJobsEstimate = round(linkedInSkill × 0.01)`!).
4. **Earn Wikipedia notability & academic indexing (Months 3–12 → unlocks TIOBE + PLDB traffic multiplier):**
   - Publish the prepared **IEEE conference paper** in IEEE Xplore (adds peer-reviewed academic citation for IEEE Spectrum, `paper` in PLDB, and secondary notability).
   - Pitch independent developer journalism (LWN, The New Stack, InfoQ, FOSS Force, Nepali tech media) so independent secondary sources meet Wikipedia's WP:GNG notability standard. Once an independent English Wikipedia article exists, TIOBE eligibility unlocks AND PLDB adds `20 + 5 × dailyPageViews`.
5. **Grow real ecosystem projects written in Blyx (`foundationScore` + `inboundLinksCount` → unlocks Top 50):**
   - Encourage and support genuinely useful, standalone open-source tools, compilers, query/config formats, and frameworks written in Blyx (e.g., BlyxPulse, Nest package manager, standalone CLI tools/DSLs) that earn real independent adoption. Reaching **10–15 independent PLDB-notable concepts** referencing Blyx drops `foundationScore` penalty from `195 → ~90` and `inboundLinksCount` penalty from `284 → ~90` (**~300 penalty points eliminated**), directly unlocking **PLDB Top 50** (`#40–#49`) and placing **Rahul Chaube in the Top ~73 programming language creators worldwide**.

---

## 6. Reproducing the Verification

```sh
cargo build --locked -p blyxc --bin blyxc
python3 tools/verify-pldb-features.py target/debug/blyxc
python3 tools/verify-pldb-features.py target/debug/blyxc --scroll
```
