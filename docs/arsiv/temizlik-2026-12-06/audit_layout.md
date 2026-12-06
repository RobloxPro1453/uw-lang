# Folder layout audit (read-only), 2026-12-06

KEY FACT: the "ignored" local folders are ignored through `.git/info/exclude` (machine-local, NOT `.gitignore`):
llm-raporlari/, ornek mod mekanik arastirmasi (stres testi)/, /site/, _yerel-arsiv/, ornek-modlar/, warband-opensource-mods/, yardimciolabilir/, .obsidian/, .manus/, .quiet/, .claude/worktrees/.
`.gitignore` only has: target/, `Module_system 1.171/`, flow*.json, akis.html, *.vsix, coderabbit-rapor*.md, some .evrim files, docs/graph_viewer bits.
=> Any move into a new local folder (e.g. `_yerel/`) needs ONE new line in `.git/info/exclude` (or `.gitignore`), else git sees hundreds of MB as untracked. `Module_system 1.171/` is ignored in .gitignore (kit; never touch).

## 1. Root entries

| Entry | Tracked/ignored | Size | What | Modified | Referenced by | Proposal |
|---|---|---|---|---|---|---|
| _yerel-arsiv | ignored (exclude) | 279M | old project copies (geminiversion, opencode-session), old hikayem dump, flow*.json, README.md | 2026-11-30 | HARITA line 76 only | move under `_yerel/` (rename `_yerel/arsiv`), fix HARITA row |
| coderabbit-rapor.md | ignored (.gitignore) | 20K | CodeRabbit report scratch | 2026-12-01 | nothing | `_yerel/` (AGENTS.md says "do not make report files"; the .gitignore pattern can stay) |
| llm-raporlari | ignored (exclude) | 380K | external LLM raw reports (manus-ai, perplexity) | 2026-11-15 | HARITA 77 | `_yerel/llm-raporlari`, fix HARITA |
| ornek mod mekanik arastirmasi (stres testi) | ignored (exclude) | 4.4M | S1 mechanics inventory (LND report) | 2026-12-02 | HARITA 75 | `_yerel/` ; rename to no-space name (e.g. `stres-testi-arastirma`), fix HARITA |
| ornek-modlar | ignored (exclude) | 85M | 6 open-source mods (1257AD, Diplado, ...) | 2026-11-15 | HARITA 54 (docs/bilgi/ornek-modlar.md) | `_yerel/` (mod corpus group) ; fix doc paths |
| warband-opensource-mods | ignored (exclude) | 849M | 17-mod corpus, MOD-INDEX.md, manifest.json | 2026-11-21 | 1 crates file (comment/string, check), docs | `_yerel/` (together with ornek-modlar); check the 1 crates hit first |
| yardimciolabilir | ignored (exclude) | 457M | 11 external Warband tools + `_raporlar` | 2026-11-24 | HARITA 78 | `_yerel/` |
| site | ignored (exclude, `/site/`) | 235M | separate web-site project with its own AGENTS.md | 2026-11-26 | AGENTS.md (explicitly "work in site/ => use site/AGENTS.md"), 20 crates files mention "site/" (mostly unrelated word) | LEAVE (AGENTS.md names the path) or move + edit AGENTS.md; recommend leave |
| tests | tracked (1 file: README.md) | 1K | empty workspace-test folder | 2026-11-15 | README.md, HARITA, 94 crates hits ("tests/" generic) | leave (or delete later by owner; nothing deleted) |
| ilerleme.cmd | tracked | 1K | double-click progress script -> assets/readme/make-progress.ps1 | 2026-12-06 | HARITA, README | leave (path in README); could go to `tools/` later |
| assets | tracked (10) | 4.4M | README banner/logo/progress svg | 2026-12-05 | README x7 | leave |
| lib | tracked (1: core.uw) | 4K | embedded core library; `build.rs` searches ancestors for `lib/` | 2026-11-26 | crates 52 hits, AGENTS.md | leave (compiler behaviour depends on it) |
| editors | tracked (11) | 93K | VS Code extension | 2026-11-16 | AGENTS.md, README, crates 3 | leave |
| target | ignored (.gitignore) | 19G | cargo output (target/hikayem, start_akisi.html, tmp inside) | 2026-11-28 | build | leave; `cargo clean` is owner's call (19G) |
| kit-meta | tracked (123) | 5.2M | kit-derived atlas/meta, core of compiler | 2026-12-06 | 99 crates hits | leave |
| .assets, .manus, .obsidian, .quiet | ignored (exclude / empty) | 0 / 457K / 7K / 1.4M | tool state (.quiet history is actively written, 9 crates refs) | | | leave (hidden tool dirs) |
| Module_system 1.171 | ignored | - | kit | | | NEVER touch |
| .agent .claude .codex .evrim .github .coderabbit.yaml | tracked | | agent/CI config | | | leave |
| docs (599 tracked, 17M), examples (64), py (20), crates (561) | tracked | | see below | | | |

Root cleanliness result: after moving the 7 local folders + coderabbit-rapor.md under `_yerel/`, visible root = README, LICENSE, NOTICE, CHANGELOG, AGENTS, CLAUDE, Cargo.*, crates, docs, examples, py, lib, kit-meta, assets, editors, tests, site, ilerleme.cmd, target (+ hidden). 8 fewer entries.

## 2. crates/ (lines of src/*.rs; tests count of files)

| Crate | src lines | tests | Depends on | Status |
|---|---|---|---|---|
| uw_core | 15687 | 45 | uw_atlas | NEW pipeline (core language) |
| uw_cli | 12104 | 24 | diag, atlas, kitrun, syntax, check, emit, decomp, easy, core | driver; still uses legacy crates |
| uw_decomp | 7176 | 30 | atlas, lower | decompiler; depends on LEGACY uw_lower |
| uw_check | 4430 | 0 | diag, syntax, atlas, lower, decomp | LEGACY checker (151 refs to uw_syntax/lower inside lib.rs) |
| uw_syntax | 2938 | 0 | diag | LEGACY parser |
| uw_easy | 1485 | 3 | atlas | NEW (easy layer) |
| uw_start | 1483 | 5 | atlas, decomp | start-flow helper; NOT a dependency of uw_cli (only workspace member) - check if alive |
| uw_lower | 822 | 0 | diag | LEGACY (used by uw_check, uw_decomp, uw_emit) |
| uw_emit | 657 | 0 | diag, check | emitter, depends on legacy check |
| uw_atlas | 467 | 3 | diag | NEW |
| uw_kitrun | 556 | 1 | diag | NEW |
| uw_diag | 298 | 0 | - | shared |
| uw_runtime | - | - | - | NOT a crate: it is `py/uw_runtime.py` (Python helpers, include_str!) |

Legacy usage grep (`uw_syntax::|uw_lower::|uw_check::`): uw_check/src/lib.rs 151, uw_cli/src/build.rs 17, core_build.rs 12, golden.rs 6, tmp_menu_demo.rs 5, uw_decomp/src/lib.rs 5, structured.rs 4, build_project.rs 3, roundtrip.rs 3, naming.rs 2, uw_emit 2, words.rs 1. So legacy is still live in cli build path (build.rs, core_build.rs): NOT removable, no crate moves recommended. Only noise: `crates/uw_cli/tests/tmp_menu_demo.rs` (name says temporary; 5 legacy refs; used with menu_demo identity) - candidate to rename later. No per-file dead-module scan beyond that (not exhaustively checked; run `cargo +nightly udeps`/manual `mod` check if wanted).

## 3. examples/ (11 dirs + README.md)

| Example | Purpose (main.uw first lines) | Used by tests? | Docs refs |
|---|---|---|---|
| alex | calculator exam, stamina HUD, sprint, custom start | kit_identity (PROJECTS), determinism, uw_core kit_vocab, native_ranges | many |
| company | flagship Free Company mod (~3000 lines) | determinism, native_ranges, uw_cli main.rs | many |
| steve | Alex without start flow | kit_identity | 2 |
| praven_start | char creation then map by Praven | kit_identity | |
| sahibindenemesi | override menu start_phase_2 test | kit_identity | 2 |
| menu_demo | menu text/option edits | kit_identity, tmp_menu_demo.rs | |
| log_probe | two mistakes only game finds (log tool) | uw_cli/tests/log.rs + fixtures (names it by fixture path, not by examples/ path - verify) | 7 |
| hook_probe | engine hook probe (E-line, 2026-12-06) | none | 8 docs |
| start_probe | creation-free start + C hook (A2.2) | none | 3 docs |
| override_probe | native script override (ROADMAP E) | none | 3 docs |

kit_identity PROJECTS = ["alex","praven_start","steve","sahibindenemesi","menu_demo"]; it reads `repo()/examples/<p>`; goldens in `crates/uw_cli/tests/kit_identity/<p>.txt`. Probes (hook/start/override) are NOT in that list, no test touches them; log_probe is referenced by tests (check `crates/uw_cli/tests/log.rs` paths before moving).

Proposed grouping:
- `examples/` showcase+exam: alex, company, steve, praven_start, menu_demo, sahibindenemesi (keep; tests depend).
- `examples/probes/`: hook_probe, start_probe, override_probe (safe: no code/test refs; ~14 doc mentions of `examples/<name>` to rewrite, and the probes' own README/comments). log_probe: move only after checking log.rs; leave for now.
- Also update examples/README.md (it lists only 5 of 10 examples).

## 4. py/ (20 scripts)

Used by Rust (include_str!/path): `uw_runtime.py` (include_str + 26 docs), `atlas_dump.py` (include_str, 10 rs refs), `kitrun.py`, `hooks_meta.py`, `describe.py`, `registers.py`, `slot_bases.py`, `event_tables.py`, `flow_export.py` (1-2 rs refs each; verify whether path or just a comment). Keep all of these in py/.
Doc-only/one-off, 0 rs refs: `anlam_check.py`, `anlam_prep.py`, `company_specs.py` (DeepSeek-era task specs, obsolete since 2026-11-28), `d2_empty_patch.py`, `d2_extra.py`, `d2_runtime.py`, `d3_reprint.py` (0 docs), `d4_sonda.py` (0 docs) (Faz 0 experiments), `order_ties.py`, `round_compare.py` (planning), `test_uw_runtime.py` (a test; keep next to uw_runtime.py).
Proposal: new `py/arsiv/` (tracked) for the 10 one-offs; docs mention them (anlam_prep 47 docs refs - most inside docs/arsiv/tasks probably; check with grep before moving, only live docs outside arsiv need edits).

## 5. Move plan (safest first)

| # | From -> To | Tracked? | Risk | Must update |
|---|---|---|---|---|
| 1 | coderabbit-rapor.md -> `_yerel/` | no | none | nothing (pattern in .gitignore still matches root only; add `_yerel/` ignore line anyway) |
| 2 | Create `_yerel/`; add `_yerel/` to `.git/info/exclude` (or .gitignore) FIRST | - | low | do this before step 3 |
| 3 | llm-raporlari, yardimciolabilir, ornek-modlar, warband-opensource-mods, `ornek mod mekanik arastirmasi (stres testi)` (rename without spaces/parens), _yerel-arsiv -> `_yerel/...` | no | low: 1 crates hit for warband-opensource-mods to check; anything pointing at these paths from py/docs scripts | HARITA.md rows 54, 75-78 (docs_map test requires map entries; update row text, do `cargo test --test docs_map -p uw_cli`); docs/bilgi/ornek-modlar.md; remove old lines from `.git/info/exclude`; AGENTS.md has no ref. NOTE: ignored folders are not in git history, so an accidental move/copy error = unrecoverable data loss (rule 1): use same-volume rename only, no copy+delete. Big folders (849M) rename instantly on same drive |
| 4 | examples/{hook_probe,start_probe,override_probe} -> examples/probes/ (git mv) | yes | low: no tests/code refs | ~14 doc refs `examples/<name>` (docs/CHECKUP, KNOWLEDGE, PROGRESS, DEVIR, bilgi/*, .evrim notes); examples/README.md; inside-probe README/comments with `uw build examples/x` commands; docs_map if it lists them |
| 5 | examples/README.md refresh (lists 5 of 10) | yes | none | - |
| 6 | py one-offs (10 files) -> py/arsiv/ (git mv) | yes | low-medium: docs refs, python imports between d2_* and uw_runtime (they import py/uw_runtime.py by path - check relative paths after move) | HARITA rows (3 refs), docs mentioning script names |
| 7 | log_probe -> examples/probes/ | yes | medium: log.rs + fixtures (log_probe_sourcemap.json) may contain path strings | uw_cli/tests/log.rs, fixture JSON, docs (7) |
| 8 | tests/ (empty, README only) | yes | leave; (owner decision) | - |
| 9 | site/ | no | leave (AGENTS.md hardcodes `site/AGENTS.md`) | - |
| 10 | Legacy crates (uw_syntax/uw_lower/uw_check) | yes | HIGH: still on uw_cli build path; do not move | needs council (ARCHITECTURE) |
| 11 | uw_start: not a dep of uw_cli; confirm alive or archive | yes | medium | needs owner/meclis; cargo workspace member list |
| 12 | `kit_identity.rs` PROJECTS | - | untouched by steps 1-7 as long as the 5 listed examples stay in `examples/<name>` | if ever moved, change `repo().join("examples")` and the goldens dir |

Do NOT touch: `Module_system 1.171/`, target/, kit-meta/, lib/, assets/, editors/.
Checks after steps 3-6: `cargo test --test docs_map -p uw_cli`, then `cargo test -p uw_cli` (kit_identity/determinism skip when kit missing; they cover examples paths).
