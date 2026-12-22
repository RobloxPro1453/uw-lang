# Development

## Build and test

```
cargo build --workspace
cargo test --workspace
```

- The full test run includes a real kit build of about 30 seconds. When the Module System kit or Python 2.7 is missing, the integration tests skip themselves.
- Requirements: Python 2.7 from TaleWorlds' Module System 1.171, run only in the staging copy with `-B -E -s`.
- Today's language ([guide.md](guide.md)) is read by `crates/uw_core/src/pascal` and `native`, and put together by `crates/uw_decomp/src/project`. The examples of the guide, the README, the snippets and `pieces/` are built by `cargo test -p uw_cli --test pieces`; the Turkish guide is written by `python py/kilavuz.py`.
- Install the `uw` binary with `cargo install --path crates/uw_cli`; re-run it after pulling changes.
- The game alone is enough for `uw new` (`setup::game_atlas`): the words come from `kit-meta/easy/*.json` and `kit-meta/words.json` (`py/words.py`), what a number means from `kit-meta/easy/meanings.json` (`UW_LEARN=1 cargo test -p uw_decomp --lib the_book_is_what_the_kit_says` writes it from the kit's atlas). These hold names only, never a text or a record.
- Generate the atlas once, after placing the kit (it is not committed):
  1. `python py/kitrun.py --kit "Module_system 1.171" --staging target/uw-staging/d1`
  2. In `target/uw-staging/d1`: `C:/Python27/python.exe -B -E -s ../../../py/atlas_dump.py ../atlas.json`, which writes `target/uw-staging/atlas.json` (its `globals` list, the kit's `variables.txt`, came 2026-11-29: an
     older atlas makes `global.x` an error until it is dumped again).
  3. After regenerating the atlas, refresh the stripped golden-test fixture with
     `python py/refresh_atlas_fixture.py` (writes `crates/uw_core/tests/fixtures/atlas_kit.json`;
     the stripping rules are documented in the script, and
     `kit_fixture_matches_staging_atlas_modulo_documented_stripping` in `uw_atlas` tests fails when
     fixture and staging atlas drift apart — on 2026-12-13 the regeneration was byte-identical,
     dialog `dlga_...` ids included).
- Measurement commands:
  - `cargo run -q -p uw_cli -- coverage` reports golden-test coverage of tables, hooks and operations, and how many operations the core language reaches. It prints four numbers out of 1060 operations: named in the vocabulary / compiled by the core language / proven by golden tests / proven in game (today 1013 / 663 / 7 / 0). The ROADMAP measures table lists all targets.
  - `cargo run -q -p uw_cli -- view` reports how much of Native's operation blocks the core language can write.
  - `uw build examples/alex --no-install` compiles the example with the real kit without writing to the Warband folder.

## Adding a general facility to the core language (`uw_core`)

This section is about the classic syntax (`{ }`, `fn`).

Rule of thumb: if what you add is specific to one gameplay mechanic (sprint, stealth, ...), it does not belong in the compiler; write it as a `.uw` file of the mod (any folder; `features/` is only a convention). If it is a general mechanism that every modder can use for many different things, it does.

1. **Specification.** The syntax or concept must already be in `docs/meclis/v2/DIL_V1.md` (frozen; new constructs only through a council). DIL_V1 changes only via council; update `docs/dil/CORE-v0.md` while it exists (until E14/G9).
2. **Vocabulary (engine words).** Engine operations are not written into the compiler by hand (`crates/uw_core/tests/kit_vocab.rs` checks this). The naming rules live in `crates/uw_easy/src/ops.rs`; shape matching happens in `crates/uw_core/src/lower/kit.rs`.
3. **Parsing and lowering.** (Classes: `lower/class.rs`; kept text: `lower/text_runs.rs`; `wait`/`start` flows: `lower/flow.rs`; standard library files in UW: `crates/uw_core/std/`, imported as `import std.x`.) AST nodes go in `crates/uw_core/src/ast.rs` and `parser.rs`, code generation in `crates/uw_core/src/lower/mod.rs`, and the reverse reading for `uw view` in `crates/uw_core/src/view.rs`.
4. **Tests and documentation.** Add tests under `crates/uw_core/tests/` that fail when the behavior breaks, and update `CHANGELOG.md` and `docs/guide.md` for user-visible changes.

## Tests

- Run only what you touched while iterating (`cargo test -p uw_core`, or a single test target), and the full workspace before submitting.
- `Cargo.toml` sets `opt-level = 2` for `serde_json` in the dev profile so the large `atlas.json` loads quickly in tests.
- Tests leave a clean state: they use unique folders under the system temp directory and never touch the kit folder or a Warband `Modules/` folder.
- Report numbers (test counts, coverage) directly from command output.

### 3 Katmanlı Test Sistemi

Kaliteden ödün vermeden zaman kazanmak için her adımda etki alanına göre doğru test katmanı seçilir:

- **Katman 1 — Hedefli hızlı döngü (~1–3 sn):** Kod yazarken her ara adımda yalnız dokunulan paket veya tek test (`cargo test -p uw_core`, `cargo test --test docs_map -p uw_cli`).
- **Katman 2 — Etkilenen paketler (~5–15 sn):** Paketler arası değişiklikte ilgili paketler (`cargo test -p uw_core -p uw_easy -p uw_cli --bin uw`).
- **Katman 3 — Tam kapı (commit / push öncesi zorunlu):** Kod değiştiyse anlamlı iş bitince tam doğrulama:

```
cargo build --workspace
cargo test --workspace
```

*(Yalnız `.md` belgeleri değiştiyse `cargo test --test docs_map -p uw_cli` yeterlidir; yeni kod düzenlemesi olmadan geçmiş tam testi tekrar koşturmayın.)*

#### Ağır testler (Katman 3'ten ayrı, `#[ignore]` ile işaretli)

2026-12-11'de (Adım A) tam kit/atlas koşan canavar testler ana koşudan ayrıldı. Silinmediler; her birinde gerekçe yazar ve `--ignored` ile koşulurlar. Liste (`grep -rn '#\[ignore' crates/*/tests` ile de bulunur):

| Test dosyası | Neden ağır | Koşma komutu |
|---|---|---|
| `uw_cli/tests/roundtrip.rs` (2 test), `naming.rs` | tam gerçek atlas roundtrip (bir koşu ~16 dk sürmüştü) | `cargo test -p uw_cli --test roundtrip -- --ignored` |
| `uw_cli/tests/native_lock_build.rs` | tek testte 8 tam kit derlemesi | `cargo test -p uw_cli --test native_lock_build -- --ignored` |
| `uw_cli/tests/coverage.rs`, `coverage_missing_sal_e15.rs` | her kit kelimesi için probe üretme döngüsü (E15 denetim şerididir, kapı değildir) | `cargo test -p uw_cli --test <dosya> -- --ignored` |
| `uw_cli/tests/values_kit.rs`, `build_json.rs` (alex), `override_tables.rs`, `determinism_sal_e05.rs`, `determinism.rs`, `roundtrip_measure.rs`, `view_corpus.rs` (verify) | tam kit derlemesi(leri), tam örnek corpus ölçümü veya blok başına verify (biri 23 dk sürdü) | `cargo test -p uw_cli --test <dosya> -- --ignored` |
| `uw_studio/tests/real_brf_fast.rs` | makinedeki bütün `.brf` dosyalarını tarar | `cargo test -p uw_studio --test real_brf_fast -- --ignored` |

Hızlı kapı = Katman 3'ün `#[ignore]`'lılar hariç hâli (`cargo test --workspace`). Ağır testler durak sonunda bilinçli seçilip koşulur (örn. tek bir `-- --ignored` spot koşusu), rutin gece koşusuna girmez. `kit_identity` ağır listede değildir: ayrı adımda (Adım B) düzeltilir.

- **Bless (beklenen çıktıyı yeniden yazma):** `UW_BLESS=1` yalnız bilinçli bir değişiklikten sonra, yerel olarak ve üretilen diff satır satır okunarak kullanılır; CI'da asla koşulmaz (CI `UW_BLESS: "0"` ile sabitler — bless CI'da altın testleri her zaman-geçen yapardı).

**Round efficiency:** `python -I py/round_compare.py` compares 5-hour plan windows (real usage readings, load, context size, new lines, new tests) from local session logs and git; `--oturum` lists sessions.

## Code review with CodeRabbit CLI

The repository includes `.coderabbit.yaml` (V2 schema), keeping living project docs (`README.md`, `AGENTS.md`, `docs/VISION.md`, `docs/ARCHITECTURE.md`, `docs/ROADMAP.md`, etc.) visible for context with open-ended architectural guidance, while excluding heavy archives (`docs/arsiv/`, `docs/tasks/`, `docs/bilgi/`), agent metadata, `kit-meta/`, lockfiles, assets, and static test fixtures.

- **Before a coding session:** save the baseline commit: `$startCommit = git rev-parse HEAD` (PowerShell) or `startCommit=$(git rev-parse HEAD)`.
- **After passing local tests and committing:** run structured agent review with a severity gate:
  ```powershell
  coderabbit review --agent --committed --base-commit $startCommit --gate major
  ```
  - Exit codes: `0` = no findings at or above `major`; `2` = `major` or `critical` findings detected (gate automatically runs `--fresh`); `1` = error or rate limit.
  - Pre-commit local check: `coderabbit review --agent --uncommitted` (add `--include-untracked` for new files).
  - Large multi-crate diffs: split with `--dir crates/uw_core`, `--dir crates/uw_cli`, or `--dir py` (optionally add `--context <path>` for read-only context).
  - Check cached findings without spending quota: `coderabbit review findings`; inspect quota/health: `coderabbit usage` (10 included reviews per rolling hour) and `coderabbit doctor`.
  - On Windows, if `coderabbit` is not in `PATH`, use `$env:LOCALAPPDATA\Programs\coderabbit\coderabbit.exe`.
- **Full-directory audit when no diff exists (milestone/rare use):** never add fake empty/refill commits to `main`. Create a temporary branch from Git's empty tree without touching the working tree index (requires a clean working tree):
  ```powershell
  $emptyBase = git commit-tree 4b825dc642cb6eb9a060e54bf8d69288fbee4904 -m "tmp: empty base"
  $snap = git commit-tree 'HEAD^{tree}' -p $emptyBase -m "tmp: snapshot"
  git checkout -b cr-audit-tmp $snap
  coderabbit review --agent --committed --base-commit $emptyBase --dir crates/uw_core
  git checkout main
  git branch -D cr-audit-tmp
  ```
- **Decision workflow:** verify every finding against project invariants (`AGENTS.md`, Python 2.7 compatibility in staging scripts); fix and continue ROADMAP on clean/normal findings, pause new ROADMAP features and re-verify (`--fresh --gate major`) when findings are dense (`≥ 4` major, `≥ 2` critical, or data-loss/Native memory issues), capped at 2 review-fix cycles per diff.

## Roadmap format (`docs/ROADMAP.md`)

Moved here from the roadmap on 2026-12-06. The roadmap keeps only open work; closed items go to
`docs/arsiv/roadmap-2026-12-*.md` under the same `## <stop> — ` heading, and `assets/readme/make-progress.ps1`
(`progress.cmd`) counts their boxes towards that stop. Each stop heading is followed by
`<!-- ilerleme: ağırlık=<n> kapsam=çekirdek|v1 -->`; only `- [ ]` / `- [x]` lines count, grouped by the
`**X.N**` id, and a group counts as tested when its text names `Test:`, `tests/` or `golden`.


- **Durak** = kendi başına değerli adım; harf sırası yukarıdaki sıradır; aynı anda **tek etkin durak** (⏵).
- Durum: `[ ]` bekliyor · `[~]` sürüyor · `[x]` bitti (testli **ve** oyunda) · `[-]` bilerek bırakıldı (nedeni yanında).
- Her durakta: **Amaç** · **Neden şimdi** · **Giriş koşulu** · **Tasarım kararları** (DIL_V1 / CATISMA U# / masa M#) ·
  **Adımlar** (kimlik `C3.2`; dosya/crate + test) · **Oyun sınavı** · **Kayıt uyumu** · **Riskler** · **Bitti ölçüsü** ·
  **Bilerek yapılmayan** · iş tahmini.
- Yeni iş amacına hizmet ettiği en erken açık durağa adım olarak; uymuyorsa "Bekleyen havuz"a.
- Tasarım donmuştur: durak içinde yeni dil yapısı gerekirse önce `DIL_V1.md`'ye meclisle (mimar + risk + kırmızı takım)
  satır eklenir, sonra kod.


#### Durak açılış taraması (her durağın ilk işi)

1. Önceki durağın bulgularını oku; bu durağa düşenleri adım olarak ekle.
2. Adımları güncel koda göre doğrula (`grep`, `uw coverage`, `uw view`); yapılmışı `[x]`, eksiği ekle.
3. Durağın bağlı olduğu deney sonuçlarını (A6) oku; "sonuç şuysa şu seçenek" satırlarından seçileni adımın altına yaz.
4. Sınavları kesinleştir (`SINAVLAR.md`); tuşlar oyunun kısayollarıyla çakışmasın.

#### Durak sonu taraması (her durak bunsuz kapanmaz)

1. **Oyun:** durağın sınavları + **gerileme seti** (`SINAVLAR.md` §8: 5 sınav + A0-1 Native belleği) + **S1 adımı**
   (setin kaydı alınır → her sınava bir alan + liste elemanı + kayıt + `wait` eklenir → derlenir → eski kayıt yüklenir →
   hepsi hâlâ geçer) tek deney turu sayfasında (`docs/CHECKUP.md`).
2. **Kod:** `cargo build --workspace`, `cargo test --workspace`, `cargo clippy`; değişen her `lower/*.rs` baştan okunur
   (ölü yol, sınava özel dal, kitten gelmeyen kelime); kapalı kelime listesi testi; "Rust'ta Native adı = 0" taraması;
   "UW ataması Native aralığında = 0" testi; iki derleme bayt aynı.
3. **Ölçü:** dört kapsam rakamı, `uw view`, sınav x/N — komut çıktısından, PROGRESS'e.
4. **Kayıt:** derleme raporundaki kayıt etkisi bölümü okunur; `KAYIT KIRAR` satırı varsa nedeni PROGRESS'e.
5. **Belge:** `DIL_V1.md` (yalnız meclis kararıyla), `UW_KILAVUZU.md`, CHANGELOG, KNOWLEDGE ([DENEY] sonuçları), HARITA, DEVIR.
6. **Derlem kanıtı:** durağın yapılarıyla 17 moddan en az bir gerçek sistemin UW'de yazılabildiği gösterilir.
7. Bulgular: küçük olan o an; büyük olan sonraki durağa adım; durak `[x]`.
