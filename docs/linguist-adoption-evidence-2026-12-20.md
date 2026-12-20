# Public Blyx GitHub Recognition & Linguist Audit, December 20, 2026

## 1. GitHub Code Search (`extension:blyx` outside project accounts)

Query executed on December 20, 2026 via GitHub Search API:

```
extension:blyx -user:Rahulchaube1 -org:Blyx-lang-space -org:Blyx-Programming-Language
```

Total indexed files returned: **8** (up from 2 on December 9, 2026).

| Repository | File | Status |
| --- | --- | --- |
| `antlr/grammars-v4` | `blyx/examples/hello.blyx` | Verified real Blyx code (merged PR #5282) |
| `antlr/grammars-v4` | `blyx/examples/vectors.blyx` | Verified real Blyx code (merged PR #5282) |
| `antlr/grammars-v4` | `blyx/examples/control_flow.blyx` | Verified real Blyx code (merged PR #5282) |
| `antlr/grammars-v4` | `blyx/examples/declarations.blyx` | Verified real Blyx code (merged PR #5282) |
| `boyter/scc` | `examples/language/Blyx.blyx` | Verified real Blyx code (merged PR #849) |
| `AlDanial/cloc` | `tests/inputs/Blyx.blyx` | Verified real Blyx code (merged PR #1009) |
| `GregTrevellick/FilesForEveryExtension` | `ByLetter/B/GitIgnore.BLYX` | Unrelated 2016 placeholder |
| `sonusario/The-Sterling-Python-Archive` | `The-Archive/SLUG/BLYX/example.blyx` | Unrelated 2024 file |

**Verified external real `.blyx` files:** **6 files across 3 independent repositories** (`antlr/grammars-v4`, `boyter/scc`, `AlDanial/cloc`).

## 2. Upstream GitHub Recognition Pull Requests

- **`github/explore#5490`** (*Curate the blyx topic*): OPEN, awaiting maintainer review (logo redistribution license documented in `COPYRIGHT` on Dec 16, 2026).
- **`github/gitignore#4971`** (*Add Blyx community gitignore template*): OPEN, awaiting maintainer review.
- **`github-linguist/linguist`**: **Not yet eligible.** Linguist's contribution policy requires **at least 2,000 indexed `.blyx` files in the preceding year across independent users and repositories** (excluding forks and single-author dumps). Submitting early results in automatic closure.

## 3. Concrete Path to Official GitHub Linguist Recognition

1. **Grow independent public `.blyx` repositories** via tutorials, hackathons, university courses, Rosetta Code / Exercism contributions, and community showcase projects (`issues/18`).
2. **Keep the TextMate grammar (`editors/code/syntaxes/blyx.tmLanguage.json`) synced** with the standalone MIT grammar repository (`Rahulchaube1/language-blyx-grammar`) and keep `node tools/test-blyx-grammar.cjs` green.
3. **Once independent public `.blyx` files cross 2,000+ indexed matches**, open a single clean PR to `github-linguist/linguist` registering `.blyx`, referencing `language-blyx-grammar`, and adding licensed sample files.
