# boa-dev/boa

> **Özet:** Rust ile yazılmış, ECMAScript'in %90'ından fazlasını destekleyen gömülebilir JavaScript motoru (MIT OR Unlicense, 0.22.0, ~223 bin satır). UW için runtime bağımlılığı veya JS uyumluluğu değil; **`uw_sim`/Studio `sim` paneli için VM/debug fikirleri** değerlidir: `--trace`, Graphviz/Mermaid `--flowgraph`, `RuntimeLimits` (döngü/özyineleme/geri izleme tavanları), `$boa` debug nesnesi (gc/nesne/şekil/limit/optimizer) ve `insta` bytecode snapshot testleri. JS uyumluluğu kapsam dışı olduğu için **P2** referanstır.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/boa-dev/boa> (API açıklaması: "Boa is an embeddable Javascript engine written in Rust.") |
| Son commit | 2026-12-17 (commit `2026-12-17T22:09:00Z`), `a16783b` (`git log -1`; `commits/main.atom` aynı; canlı `git ls-remote` HEAD aynı; GitHub API `pushed_at=2026-12-18T17:38:31Z`, `archived=false`, `stars=7762`, `size=65820` KB, `default_branch=main`; erişim 2026-12-18) |
| Lisans | GitHub API `MIT`; depoda iki lisans dosyası: `LICENSE-MIT` (MIT License, Copyright (c) 2019 Jason Williams) ve `LICENSE-UNLICENSE` (Unlicense/public domain); workspace `Cargo.toml`: `license = "Unlicense OR MIT"` (tüm crate'ler workspace'ten devralır). |
| Klon | `_yerel/acikkaynakarastirma/repolar/boa/` — SHA `a16783b107ffe5836a7900260995a01d53601271` (`git log -1`) |
| Dil / boyut | Rust (workspace sürüm 0.22.0, edition 2024, `rust-version = "1.100.0"`); klonda 767 `.rs`, 222.849 satır, `.git` hariç ~29,5 MB. `boa_engine` 400 dosya / 140.730 satır (builtins 149 dosya / 70.416; vm 82 dosya / 14.303 + `vm/opcode/mod.rs` 2.007 satır; bytecompiler 29 dosya / 8.393; object 40 / 15.129; value 30 / 8.394; context 5 / 3.447; optimizer 6 / 726), `boa_parser` 114 / 27.142, `boa_ast` 77 / 21.600, `boa_gc` 23 / 3.943, `boa_runtime` 28 / 6.963. `core`+`cli`+`tests/src`'te 1.731 `#[test]`; `tests/insta-bytecode`'ta 8 `.js` + 8 `.snap`. |
| Öncelik | **P2** — büyük ölçekli yabancı dil VM'i; UW'ye bağımlılık değil, yalnız VM/debug/araç fikirleri referansı (envanterdeki P2 korunur) |

## Ne yapar (kanıtlı)

- Gömülebilir JavaScript lexer/parser/compiler/interpreter; README "more than 90% of the latest ECMAScript specification" diyor ve `boa_ast`, `boa_cli`, `boa_engine`, `boa_gc`, `boa_parser`, `boa_runtime` vb. crate'leri listeliyor. Workspace üyeleri `core/*`, `ffi/*`, `tests/*`, `tools/*`, `examples`, `cli`, `utils/*`, `benches` (`Cargo.toml`).
- **Çalıştırma hattı ve VM:** `docs/vm.md:9-13` "Source Code → Parser → AST → ByteCompiler → CodeBlock → VM → Result". `CodeBlock` bytecode, sabit havuzu, bağlama konumları, hata işleyici aralıkları, inline cache'ler, `register_count` ve `source_info` taşır (`docs/vm.md:19-40`). `Opcode` enum'u `core/engine/src/vm/opcode/mod.rs:367` (dosya 2.007 satır); `Context` `core/engine/src/context/mod.rs:96`, `ContextBuilder` :1011; `JsValue` :NaN-boxing (`core/engine/src/value/mod.rs:119`, istenirse `jsvalue-enum` özelliği); kendi GC'si `boa_gc` (`Trace` türetmesi).
- **Çalışma anı limitleri:** `RuntimeLimits` (`core/engine/src/vm/runtime_limits.rs:3-25`): `stack_size` (varsayılan 10.240), `loop_iteration` (`u64::MAX`), `backtrace_limit` (50), `recursion` (512); `Context::runtime_limits`/`set_runtime_limits`/`runtime_limits_mut` ile dışarıdan ayarlanır (`context/mod.rs:590-603`), `lib.rs` testlerinde aşıldığında hata doğrulanır (`assert_runtime_limit_error`).
- **Debug/inceleme CLI'ı:** `cli/src/main.rs` Opt alanları: `--dump-ast` (Debug/Json/JsonPretty, :111; docs/debugging.md), `--trace` (:115), `--time`, `--optimize`/`--optimizer-statistics`, `--flowgraph [FORMAT]` (:131-140; Graphviz ve Mermaid çıktısı :211, :371-372), `--flowgraph-direction` (:150; TopToBottom/BottomToTop/LeftToRight/RightToLeft :363-366), `--debug-object` (:154), `--test262-object`, `--no-can-block`, `--strict`. Motor tarafında `flowgraph` özelliği `core/engine/src/vm/mod.rs:56-57`, `set_trace` `context/mod.rs:470`, `Vm` içinde `trace` alanı `vm/mod.rs:100`.
- **`$boa` debug nesnesi:** `cli/src/debug/mod.rs:9-70` — çalışan motora `$boa` global nesnesi enjekte edilir; modülleri `function`, `object`, `shape`, `optimizer`, `gc`, `realm`, `limits`, `string` (her biri kendi dosyasında: `debug/gc.rs`, `debug/object.rs`, `debug/limits.rs`…). Yani dil içinden VM/gc/şekil/limit sorgulama yüzeyi.
- **Test altyapısı:** `tests/insta-bytecode/` — `basic-loop.js`, `double-loop-function.js`, `try-finally.js`, `with-statement-call.js` vb. 8 girdi için `insta` bytecode snapshot'ları (`insta_bytecode__compile_bytecode@*.snap`); `tests/tester`, `tests/wpt`, `test262_config.toml` (test262 commit sabitli), `tests/fuzz` Windows'ta "weird things" yaptığı için workspace'ten hariç tutulmuş (`Cargo.toml` exclude). Klonda 1.731 `#[test]`, ayrıca `boa_engine/src/tests` 14 dosya / 5.150 satır.
- `docs/debugging.md` AST dump, bytecode üretimi/çalıştırma ve trace akışını anlatır; `docs/profiling.md` dış araçlarla (Flamegraph/Valgrind) profil önerir; `docs/vm.md`, `docs/bytecompiler.md`, `docs/shapes.md`, `docs/string.md`, `docs/boa_object.md`, `docs/native_object.md` gibi tasarım belgeleri vardır.

## Lisans ve kod alınabilir mi

- **Alınabilir (MIT veya Unlicense; atıfla).** `Cargo.toml` `license = "Unlicense OR MIT"`; `LICENSE-MIT` ve `LICENSE-UNLICENSE` depoda mevcut; GitHub API `MIT` gösterir. İzin verici, copyleft yok.
- Kod alınırsa **hangi lisansın seçildiği belirtilmeli**: MIT seçilirse telif hakkı ve izin bildirimi (`LICENSE-MIT`) korunur; Unlicense seçilirse public domain beyanı eklenir. Pratikte MIT seçmek atıf izlenebilirliği için daha nettir.
- Bağımlılık olarak eklenirse yalnız `boa_engine`'in değil, transitif crate'lerin (icu4x veri sağlayıcıları, `serde`, `ryu`, `regress` vb.) lisansları da ayrıca denetlenmelidir; bu rapor transitifleri doğrulamadı. UW için zaten bağımlılık önerilmiyor.

## UW'ye somut kazanç

- **Hedef:** `crates/uw_sim` (oyunsuz Module System işlem yürütücüsü; `README.md` — deterministik RNG, slotlar, kayıtlar, menü/ekran kaydı; `SimError::StepLimitExceeded`, `CallDepthExceeded`; varsayılan `step_limit: 200_000`, `call_depth_limit: 64`, `steps` sayacı `src/lib.rs:110-130,718-720,818-820`) ve Studio **`sim` paneli** (`studio/src/panels/sim/index.tsx:1-4`: yalnız son durumu — mesajlar, globaller, menü/sahne, adım sayısı — gösterir). `uw_sim`'de şu an:
  1. **Adım adım iz (trace) yok:** yalnız son durum ve toplam adım sayısı var; hangi işlemin hangi argümanlarla neyi değiştirdiği görünmüyor. Boa'nın `--trace` + `set_trace` + `trace` alanı ve `CodeBlock` dump'ı, `uw_sim`'e "her adımda işlem, argümanlar, değişen global/reg/slot" izi ve `uw sim --trace` çıktısı fikrini verir; Studio `sim` paneli bu izi adım adım gösterebilir.
  2. **Akış grafiği yok:** Boa'nın `flowgraph` + `--flowgraph [Graphviz|Mermaid] --flowgraph-direction` ayrımı, UW'nin `decompile`/`flow` panelleri ve `uw_sim` için düşük maliyetli bir görselleştirme referansıdır: dal (`try_begin`/`jump`), `call_script`, döngü bloklarını DOT/Mermaid'e basmak. (UW Studio'da zaten `flow` paneli var; bu fikir onu besler.)
  3. **Limitler:** `step_limit` + `call_depth_limit` yanına Boa'daki gibi `loop_iteration_limit` (izole `try_for_range` döngüsü kurallarında), `backtrace_limit` (derin `call_script` zincirinde hata izini kısma) ve `stack_size_limit` eklemek; `$boa` benzeri **`$uw` debug nesnesi** (Studio konsolu/`uw sim` REPL'inde globaller, reg'ler, akış kayıtları, limitler, `unbound_names` üzerinde sorgu).
  4. **Bytecode/işlem snapshot testleri:** `tests/insta-bytecode`'ın "her dil kurgusu için derlenmiş çıktıyı snapshot'la" disiplini, UW'nin `uw_sim`/lower çıktısı için örnek olur (UW zaten golden test kullanır; `insta` eklenmese de her yeni kurgu için izlenen işlem listesi golden'ı fikri doğrudan uygulanabilir).
- **Alınmayacaklar:** ECMAScript uyumluluğu, JS parser/bytecompiler/GC, `boa_gc` gibi 140 bin satırlık motor. `uw_sim`'in işlem uzayı (Module System op'ları) Boa'nın JS opcode'larından tamamen farklıdır; kod taşıma değil kavram uyarlaması yapılır.
- **Örnek ilk adım:** `uw_sim` için "trace + genişletilmiş limitler + flowgraph + `$uw` sorgu nesnesi" tasarım notu çıkar; `uw sim --trace` ve `--limit-loop` bayrakları için ROADMAP maddesi aç (bu dalgada kod değişmez).

## Maliyet (gün)

- **Yalnız referans okuma + tasarım notu: 1 gün** (`docs/vm.md`, `runtime_limits.rs`, `cli/src/debug/*`, `tests/insta-bytecode/`, `flowgraph` çıkışlarına kısa bakış).
- **UW'de kendi kodumuzla küçük prototip (trace + limitler + DOT/Mermaid akış grafiği): 2-4 gün** — `uw_sim`'e iz toplayıcı (opsiyonel, bellek sınırlı) + hata türleri + bayraklar + golden testler; Studio `sim` panelinde iz görünümü ayrıca 1-2 gün.
- **Boa'yı gömme veya Rust bağımlılığı yapma: haftalar, UW için gereksiz** (ICU/Intl, 64 MB depo, farklı yürütme modeli, rust-version 1.100.0); önerilmez.
- **Tam `$uw` debug nesnesi:** 3-5 gün (REPL/konsol altyapısına bağlı); önce trace/limit/flowgraph sonra değerlendirilir.

## Riskler ve tuzaklar

- **Büyük, hızlı değişen dev repo:** 0.22.0, 1.0 öncesi, edition 2024 + `rust-version = "1.100.0"`; API sık değişir. Referans alınan dosya:satır bilgileri bu SHA'ya (`a16783b`) bağlıdır.
- **Yanlış kapsam kayması:** Boa "Rust'ta VM/debug nasıl yapılır" diye örnek alınırken UW'ye JS motoru veya 140 bin satırlık motor mimarisi taşımak, Perspektif Anayasası'na aykırı bir "hazır mekanik ithalatı" olur; yalnız fikir/iş akışı alınır.
- **Lisans seçimi:** Çift lisans (Unlicense OR MIT); alınan her kod parçası için seçilen lisans ve atıf commit'te belirtilmeli; GitHub API yalnız MIT gösterdiği için Unlicense'i yok saymamak gerekir.
- **Mekanik farkı:** Boa bytecode'u ve `RuntimeLimits` anlamları JS motoruna özgüdür; UW `uw_sim`'deki `step_limit` her işlemi sayarken Boa'nın `loop_iteration` limiti ayrı bir sayaçtır; doğrudan eşleme yanıltıcı olur, kendi semantiğimizle tasarlanmalı.
- **Testler platforma duyarlı:** `tests/fuzz` Windows'ta çalışmıyor (workspace dışı), test262/WPT dış veri gerektirir; "1.731 test" sayısı bu klonun o günkü halidir.
- **Doğrulanamayan:** Boa'nın test262 geçiş yüzdesi bu incelemede ölçülmedi (README yalnız "%90'dan fazla" diyor); bağımlılık lisansları tek tek doğrulanmadı.

## Öneri

**P2 — yalnız referans (VM/debug fikirleri), bağımlılık değil.** İlk somut adım: `uw_sim` + Studio `sim` paneli için 1 günlük tasarım notu: `--trace` (her adımda op/argüman/değişen durum), `loop_iteration_limit`/`backtrace_limit`/`recursion_limit` benzeri limitler, akış grafiği (DOT + Mermaid), `$uw` debug nesnesi ve her UW kurgusu için iz golden'ı; not ROADMAP'e aday madde olarak girer, uygulama ayrı işte yapılır. Kod alınmaz (gerekirse MIT atıfla küçük parça, ama plan kod taşımadan fikri uygulamak).
