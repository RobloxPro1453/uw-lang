# winnow-rs/winnow

> **Özet:** Rust için bayt/ödünçsüz (zero-copy) ayrıştırıcı birleştirici (parser combinator) kütüphanesi; `nom`'un ardılı ve bakımlı (997★). UW'nin `uw_syntax` çekirdeği için değil, küçük yardımcı alt-formatlar (INI, manifest, komut satırı) için aday bağımlılıktır — **P2 / yalnız referans + küçük formatlarda aday**.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/winnow-rs/winnow> |
| Son commit | 2026-12-01 (UTC; `2026-11-30 20:47:43 -0600`), kısa `fd701d7` — `git log -1`: Ed Page, "Merge pull request #961 from epage/template"; GitHub API `commits?per_page=1` aynı SHA/tarih; `pushed_at=2026-12-18T19:28:24Z` (main ucundan sonra başka ref etkinliği), `default_branch=main`, `archived=false`, `created_at=2022-10-11`, 997★, 97 fork, 62 açık konu; erişim 2026-12-18 |
| Lisans | **MIT** — GitHub API `license.spdx_id=NOASSERTION` (`Other`) döner çünkü kökte düz `LICENSE` yoktur; `LICENSE-MIT` 16 satırlık MIT izin metnidir, `COPYRIGHT` "Winnow is licensed under MIT terms ... Except as otherwise noted, winnow is licensed under the MIT license <LICENSE-MIT>, at your option. Winnow is forked from nom and, similarly, Geal and other nom contributors retain copyright" der, `Cargo.toml:8` `license = "MIT"`. SPDX: MIT |
| Klon | `_yerel/acikkaynakarastirma/repolar/winnow/` — SHA `fd701d7b66f069ebf08eb94ba5d65c728e9c1f5b` (`git clone --depth 1`; `git log -1`) |
| Dil / boyut | Rust (edition 2021, MSRV 1.65, sürüm 1.0.5); 159 izlenen dosya; `src/` 37.691 satır; `tests/testsuite/` 8 dosya 1.572 satır; 318 `#[test]`; 9 örnek format dizini + 3 tek dosya; 5 bench; 1 fuzz hedefi |
| Öncelik | **P2** — RAPOR'daki P2 kararı doğru: `uw_syntax` elle yazılmış kayıpsız sözdizimi ağacı kullanıyor, winnow onun yerine geçmez; yalnız ikincil formatlarda hafif aday |

## Ne yapar (kanıtlı)

- **Kimlik ve amaç:** `Cargo.toml:117-121` `name = "winnow"`, `version = "1.0.5"`, `description = "A byte-oriented, zero-copy, parser combinators library"`, `categories = ["parsing"]`, `keywords = ["parser", "parser-combinators", "parsing", "streaming", "bit"]`. `README.md:9-12` "Build up a parser for your format of choice with the building blocks provided by winnow"; `README.md:31-34` `nom` crate'inin yazarı Geal'e ve katkıcılarına teşekkür. `src/lib.rs:15` "aims to be your 'do everything' parser, much like people treat regular expressions".
- **Kod yapısı:** `src/` altında `ascii/` 3 dosya 6.607 satır, `binary/` 2 dosya 5.904, `combinator/` 8 dosya 7.334, `macros/` 5 dosya 2.346, `stream/` 10 dosya 4.495, `token/` 2 dosya 3.745; kökte `error.rs`, `lib.rs`, `parser.rs`. `Cargo.toml:143-154` özellikler: varsayılan `std`, `ascii`, `binary`; ayrıca `alloc`, `simd`, `unstable-doc`, `unstable-recover`, `debug` (anstream/anstyle/terminal_size ile bağımlılık).
- **Deneysel hata toparlama:** `unstable-recover` özelliği (`src/lib.rs:162,175`) `Parser::retry_after` (`src/parser.rs:951-971`: hatayı atlayıp yeniden dene), `resume_after` (`src/parser.rs:976-993`: bu ayrıştırmayı ve sonrasını atla) ve `recoverable_parse` (`src/parser.rs:1223-1233`) sunar; birden çok hatayı toplama tasarımı henüz kararsız (unstable) özellik ardındadır.
- **Test ve kalite:** `tests/testsuite/` dosyaları `custom_errors.rs` (41), `float.rs` (147), `fnmut.rs` (32), `issues.rs` (492), `multiline.rs` (27), `overflow.rs` (227), `reborrow_fold.rs` (26), `utf8.rs` (580); `#[test]` toplamı 318. `fuzz/fuzz_targets/fuzz_arithmetic.rs` tek fuzz hedefi; `benches/` 5 dosya (`contains_token`, `find_slice`, `iter`, `next_slice`, `number`); `examples/` 9 format (`arithmetic`, `c_expression`, `css`, `http`, `ini`, `json`, `ndjson`, `s_expression`, `string`, `json_iterator`) + `custom_error.rs`, `iterator.rs`. `third_party/nativejson-benchmark` yalnız veri/bağlantı içerir. `.github/workflows/` `ci`, `audit`, `committed`, `pre-commit`, `rust-next`, `spelling`, `template`.
- **Tasarım ilkeleri:** `DESIGN.md` "Compatibility expectations": büyük kırıcı sürümler 6-9 ayda bir, küçük uyumsuzluklar 2 ayda bir; "Deprecate, rather than break"; `Parser::*` yalnız dilbilgisi dışı çıktı/hata dönüşümü, dilbilgisi düzeyi `Parser`'lar serbest fonksiyon, tuple trait uygulamaları 10 öğeyle sınırlı (`DESIGN.md` "Limit code generation for tuples"), döngü kullanan ayrıştırıcılar `Stream` ilerlemezse `ParseError::assert` ile durur. `CHANGELOG.md` en yeni sürüm 1.0.5 (2026-11-05, `hex_uint` için `usize` desteği).
- **UW lock'unda zaten transitif:** kök `Cargo.lock:1488-1493` `winnow 0.7.15` (`toml_edit` üzerinden, `Cargo.lock:1082,1092`); `studio/src-tauri/Cargo.lock:5237-5240` ayrıca `winnow 1.0.5` taşır (Tauri tarafı). Yani doğrudan bağımlılık eklemek yeni kod indirmez, ama ikinci bir sürüm seçmek lock'u çoğaltır.

## Lisans ve kod alınabilir mi

- **Kod alınabilir (MIT).** `LICENSE-MIT` standart MIT izin metnidir; `COPYRIGHT` açıkça "Winnow is licensed under MIT terms" der ve telifin katkıcılarda kaldığını, `nom`/Geal kökeninin telifinin korunduğunu belirtir; `Cargo.toml:8` de `MIT` yazar. GitHub API'nin `NOASSERTION` sonucu yalnız kökte `LICENSE` adı olmamasındandır, lisans belirsizliği değildir.
- UW'nin PolyForm-Noncommercial-1.0.0 lisansıyla uyumludur. Kod alınırsa/uyarlanırsa MIT izin metni + `COPYRIGHT` dosyasındaki telif bildirimi (katkıcılar ve Geal/nom katkıcıları) korunmalıdır. `LICENSE-MIT` içinde telif satırı yoktur; telif listesi `COPYRIGHT`'tadır.

## UW'ye somut kazanç

- **Küçük alt-format ayrıştırıcıları için hazır aday:** UW çalışma alanında `uw_syntax` elle yazılmıştır (`crates/uw_syntax/Cargo.toml` yalnız `uw_diag`'a bağlı, `src/lib.rs` 3.230 satır); `uw_core` yapılandırma için `toml 0.8` + `serde_json` kullanır. winnow'un asıl faydası `.uw` çekirdeği değil, **tek geçişli ve satır/sütun hatalı yardımcı formatlar**dır: `module.ini`/INI benzeri yapılandırmalar, `uw` komutargümanı/ifade listeleri, paket/derleme günlükleri gibi elle `split`/satır taramasıyla yazılan küçük ayrıştırıcılar. `examples/ini`, `examples/json`, `examples/http` bu tür için çalışan kalıplardır.
- **Hata toparlama deseni:** `retry_after`/`resume_after`/`recoverable_parse` (`src/parser.rs:951-993,1223-1233`) birden çok hatayı tek seferde toplama için düşünülmüş API'dir; UW'nin `uw_diag` + `uw_check` çok-hatalı teşhis felsefesine tasarım referansı olur (API kararsız olduğundan kopyalanmaz, adlandırma/akış okunur).
- **Test/fuzz kalıbı:** 318 birim/entegrasyon testi, `issues.rs` (regresyon), `overflow.rs` (taşma), `utf8.rs` (UTF-8 sınırları), `fuzz_arithmetic` hedefi — UW parser'ları için negatif/regresyon/fuzz kabul listesi çıkarılabilir.
- **Sınır:** Kayıpsız sözdizimi ağacı (`rowan` deseni), artımlı analiz, span'lı CST üretimi winnow'un işi değildir; `uw_syntax`'ı winnow'a taşımak mimariye aykırı ve gereksizdir.

## Maliyet (gün)

- **0,5 gün (referans okuma):** `examples/ini`, `examples/json`, `examples/custom_error.rs`, `src/parser.rs` hata toparlama bölümü ve `tests/testsuite/utf8.rs`/`overflow.rs` okunup UW alt-format ihtiyaçları için kısa not çıkarmak.
- **1–2 gün (pilot bağımlılık):** Gerçekten elle yazılmış bir yardımcı parser (ör. INI/`module.ini` veya CLI listesi) seçilip winnow 1.0.5 ile yazılır, satır sayısı ve hata kalitesi eski kodla karşılaştırılır; kazanç yoksa geri alınır. Yeni crate indirimi yoktur (1.0.5 zaten studio lock'unda, 0.7.15 kök lock'ta).

## Riskler ve tuzaklar

- **Yanlış yere kullanım:** Combinator API'si generic yaşam süreleriyle derleme hatalarını uzatabilir; kayıpsız CST ve iyi span isteyen `.uw` sözdizimi için uygun değildir (`rowan`/elle yazılmış parser bu iş için seçilmiştir).
- **API kararlılığı:** Semver'e uyulur ama `DESIGN.md` 6-9 ayda bir kırıcı sürüm öngörür; hata toparlama API'si `unstable-recover` arkasındadır, üretimde ona güvenilmez.
- **Lisans API uyarısı:** GitHub `NOASSERTION` gösterir; `LICENSE-MIT` + `COPYRIGHT` okunmadan "lisanssız" sanılmamalı, atıfta `COPYRIGHT` (nom/Geal kökeni) korunmalıdır.
- **İki sürüm:** Kök lock 0.7.15, studio lock 1.0.5; doğrudan bağımlılık eklenirken 1.0.5 seçilip tek sürüme inilmesi gerekir.
- **Bakım:** 997★ ve aktif CI'ya rağmen 62 açık konu; mozaik güncellemeleri (pushed_at main ucundan ileri) takip gerektirir.

## Öneri

**Yalnız referans + küçük alt-formatlarda aday bağımlılık (P2).** İlk somut adım: `uw`'de elle satır/split ile yazılmış bir yardımcı parser (INI/`module.ini` okuma veya CLI listesi) belirlenip winnow 1.0.5 ile bir deneme dalında yeniden yazmak; LOC, hata mesajı kalitesi ve test yükü kıyaslanır, kazanç yoksa bağımlılık eklenmez. `uw_syntax` çekirdeğine dokunulmaz.
