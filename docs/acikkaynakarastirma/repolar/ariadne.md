# ariadne

> **Özet:** Çok etiketli, çok satırlı ve renkli derleyici tanıları çizen olgun bir Rust kütüphanesi (MIT). Ancak GitHub deposu **arşivlenmiş** ve geliştirme Codeberg'e taşınmış (API: `archived=true`, README rozeti `codeberg.org/zesterer/ariadne`); UW için P2'lik biçim/yerleşim referansıdır, çekirdek `uw_diag` bağımlılığı adayı değildir.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/zesterer/ariadne> (README rozeti ve API açıklaması Codeberg'i işaret ediyor: <https://codeberg.org/zesterer/ariadne>) |
| Son commit | 2026-03-22, `5e62913` (`git log -1`: `2026-03-22 22:45:05 +0100`; GitHub API `pushed_at=2026-03-23`, `archived=true`; erişim 2026-12-18) |
| Lisans | MIT - `LICENSE` (Copyright (c) 2021-2022 Joshua Barretto), `Cargo.toml` `license = "MIT"`, GitHub API `MIT`. Not: `README.md:5` rozeti "MIT/Apache-2.0" diyor; dosya ve Cargo esas alındığında lisans **MIT**'tir. |
| Klon | `_yerel/acikkaynakarastirma/repolar/ariadne/` - SHA `5e62913d34dabf34140ad812448dc8faae5abf15` (`git log -1`) |
| Dil / boyut | Rust (sürüm 0.7.0); klonda 18 `.rs`, 3.662 satır, 44 `#[test]` özniteliği; bağımlılıklar `yansi`, `unicode-width`, `strip-ansi-escapes`, opsiyonel `concolor`; dev-dep `insta` (`Cargo.toml:20-28`) |
| Öncelik | **P2** - GitHub arşivli / Codeberg'e taşınmış; fikir ve yerleşim referansı değerli, canlı bağımlılık riskli |

## Ne yapar (kanıtlı)

- `Report::build(kind, span)` ile rapor başlatır, `Label` ve `with_label`/`with_note` ile çok sayıda etiket, renk, öncelik/sıra ekler, `finish` sonrası `write`/`print`/`eprint` ile herhangi bir `Write` hedefine çizer (`examples/` ve `README.md:10-52`; `src/report/mod.rs:28`, `src/report/builder.rs:111`, `src/report/write.rs:172`, `src/label.rs:18-51`).
- Özellik listesi (`README.md:60-73`): satır içi ve çok satırlı etiketler, çok dosyalı hatalar, özel span ve dosya önbellekleri (`Cache`, `FileCache`, `FnCache`; `src/source/mod.rs:13,343,376`), karakter kümesi seçimi (`CharSet`, `Config`; `src/config.rs:8,196`), 8/24-bit renk, etiket öncelik/sıralaması, sekme genişliği ve değişken genişlikli karakter düzeltmeleri, çakışma önleyen yerleşim sezgileri.
- Test düzeni: `src/report/tests.rs:1-10` testlerin `insta` snapshot'larıyla yazıldığını ve `assert_snapshot!` ile satır içi snapshot kullanıldığını belgeler; klonda 44 test özniteliği var. Örnekler: `examples/multiline.rs`, `examples/multifile.rs`, `examples/labels.rs`, `examples/simple.rs`, `examples/stresstest.rs`.
- `README.md` "Stability" bölümü (`README.md:103` civarı) API'nin semver izlediğini, fakat **çıktı yerleşiminin semver kapsamında olmadığını** ve küçük değişikliklerle hata metni biçiminin kayabileceğini açıkça söyler; MSRV 1.85.0 olarak yazılıdır.

## Lisans ve kod alınabilir mi

- **Alınabilir (MIT, atıfla).** `LICENSE` MIT metnidir; `Cargo.toml` ve GitHub API de MIT der. Kod alınırsa telif/lisans bildirimi ve kaynak bağlantısı dosya başına/commit'e konur.
- Tek uyuşmazlık README rozetinin "MIT/Apache-2.0" demesi, fakat `LICENSE`, `Cargo.toml` ve API'nin MIT demesi: **MIT kabul edilir**, Apache varsayılmaz.
- GitHub arşivli olduğu için güncel bakım ve olası lisans değişikliği Codeberg'deki asıl depodan ayrıca doğrulanmalıdır; bu dalgada Codeberg deposu klonlanmadı/doğrulanmadı.

## UW'ye somut kazanç

- `crates/uw_diag/src/lib.rs:172-230` içindeki mevcut `Diagnostic::render` tek bir birincil span'ı düz metin, `^^^` ve `help:`/`note:` satırlarıyla çizer; ikincil etiket, çok satırlı span, çok dosyalı rapor, renk veya terminal genişliğine göre yerleşim yoktur.
- Ariadne'nin çok etiketli/çok dosyalı yerleşim sezgileri, `Label` önceliği, sekme ve Unicode genişliği işleme fikri `uw_diag`'a çok etiketli bir model eklenirse referans olur. `uw_cli`/`uw check` için renkli, zengin terminal çıktısı hedeflenirse alternatif renderer adayıdır.
- Ancak UW'nin varsayılan tanı metni golden testlerle bayt düzeyinde sabitlenmiş durumdadır (`crates/uw_core/tests/golden.rs:15-20`, tanıların `uw_diag` çerçevesinde dump'a katıldığını söyler); varsayılan çıktıyı değiştirmek yüzlerce golden dosyasını etkiler. Bu yüzden kazanç ancak **opsiyonel, renkli/ikincil katman** olarak gerçekleşir; varsayılan düz metin korunmalıdır.

## Maliyet (gün)

- **Yalnız referans/inceleme: 0,5-1 gün.** `Config`/yerleşim sezgilerini okuyup `uw_diag`'ın çok etiketli taslağına aktarmak; kod alınmaz.
- **Bağımlılık olarak uyarlama: 1-2 gün** + **1-2 gün test/uyum** (tercih edilmez). `uw_diag` şu an sıfır bağımlılıklıdır (`crates/uw_diag/Cargo.toml` boş `[dependencies]`), ariadne `yansi`/`unicode-width`/`strip-ansi-escapes` getirir; renk kodları, terminal algılama ve yerleşim farkları golden çıktıda kırılganlık yaratır.

## Riskler ve tuzaklar

- **Bakım/konum riski:** GitHub deposu arşivli; API açıklaması "[Ariadne has moved to Codeberg!]" diyor, README rozeti Codeberg URL'sine gidiyor. GitHub'daki son commit 2026-03-22; Codeberg'deki güncel durum bu dalgada doğrulanmadı.
- **Yerleşim semver dışı:** README "Stability" bölümü çıktı düzeninin değişebileceğini söyler; snapshot/altın testlerde kırılganlık.
- **Lisans metadata uyuşmazlığı:** README rozeti MIT/Apache-2.0, `LICENSE` ve Cargo MIT; hukuki metin MIT'tir.
- **Bağımlılık ve çıktı ağırlığı:** renk/Unicode satır hesapları `uw_diag`'ın sıfır-bağımlılık, saf yapısını bozar; varsayılan golden tanı metni bayt-aynı kalmalıdır.
- **Sürüm 0.7.0, 1.0 öncesi:** API kırıcı değişebilir.

## Öneri

**Şimdilik geç / yalnız biçim referansı (P2).** İlk somut adım: `uw_diag` çok etiketli çıktı ihtiyacı doğarsa Ariadne ve Miette'nin çok etiketli renderer'ları yan yana küçük örnek çıktıyla kıyaslanır; varsayılan düz metin golden'ları değiştirilmeden, tercihen kendi `uw_diag` renderer'ımızı genişletmek veya yalnız `uw_cli`'de opsiyonel bir katman kullanmak seçilir. Ariadne doğrudan bağımlılık yapılmaz.
