# miette

> **Özet:** `std::error::Error` tabanlı zengin tanı protokolü, türetme makrosu ve grafik/narrated/JSON raporlayıcıları sunan Apache-2.0 lisanslı olgun Rust kütüphanesi (7.6.0). UW'nin sıfır-bağımlılıklı `uw_diag` modelini değiştirmeden, **opsiyonel renkli/erişilebilir CLI katmanı** veya çok etiketli tanı şeması referansı olarak P1 değerindedir.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/zkat/miette> |
| Son commit | 2026-06-25, `e853bbf` (`git log -1`: `2026-06-25 11:33:52 -0700`; GitHub API `pushed_at=2026-06-25`, `stars=2629`, `archived=false`; erişim 2026-12-18) |
| Lisans | Apache-2.0 - `LICENSE` ("Apache License Version 2.0"), `Cargo.toml` `license = "Apache-2.0"`, `miette-derive/Cargo.toml` Apache-2.0, GitHub API `Apache-2.0` |
| Klon | `_yerel/acikkaynakarastirma/repolar/miette/` - SHA `e853bbf9bc78bbe0b225995de54a3108d77dcaf8` (`git log -1`) |
| Dil / boyut | Rust (sürüm 7.6.0, edition 2018, MSRV 1.82.0); klon geneli 69 `.rs`, 16.334 satır, 222 `#[test]` özniteliği; `miette` + `miette-derive` workspace |
| Öncelik | **P1** - opsiyonel CLI raporlayıcı / çok etiketli tanı referansı; çekirdek `uw_diag` bağımlılığı olarak değil |

## Ne yapar (kanıtlı)

- `Diagnostic` trait'i (`src/protocol.rs:20`, `std::error::Error` üst sınırıyla) kod, yardım, şiddet, URL, etiketler (`SourceSpan`), ilgili hatalar ve kaynak kodu (`SourceCode` trait'i `src/protocol.rs:236`) taşır; `#[derive(Diagnostic)]` makrosu `miette-derive` crate'indedir (`README.md:96-130` örneği).
- Raporlayıcılar: `GraphicalReportHandler` (`src/handlers/graphical.rs:26`, `render_report` `:242`), ekran okuyucu/braille dostu `NarratableReportHandler` (`src/handlers/narratable.rs:15,69`), JSON (`src/handlers/json.rs:60`), debug; `MietteDiagnostic` (`src/miette_diagnostic.rs:14`).
- README özellik listesi (`README.md:59-82`): tekil/çok satırlı vurgulama, `NO_COLOR`/CI sezgileriyle açılan screen-reader modu, özelleştirilebilir tema, neden zinciri, destekleyen terminallerde hata kodu bağlantıları, `Report`/`Result`/`miette!` tipleri, rastgele `SourceCode` desteği.
- Testler: `tests/graphical.rs` (70 KB), `tests/narrated.rs` (20 KB), `tests/test_json.rs` (29 KB), `tests/derive.rs` (16 KB) ve daha fazlası; klonda 222 test özniteliği. Grafik/renk, otomatik sarma, çoklu span, boş kaynak gibi senaryolar test edilir (`tests/graphical.rs:57,231,277,327,414,447` başlıkları).
- Bağımlılık/özellik yapısı (`Cargo.toml`): varsayılan yalnız `derive`; `fancy-base` = `owo-colors` + `textwrap`; `fancy-no-backtrace` ayrıca `terminal_size`, `supports-hyperlinks`, `supports-color`, `supports-unicode`; `fancy` ayrıca `backtrace` + `backtrace-ext`; `syntect-highlighter` ayrıca `syntect` ister. README `fancy` özelliğinin birçok bağımlılık getirdiğini ve yalnız üst düzey crate'te açılması gerektiğini söyler (`README.md:30-32`).

## Lisans ve kod alınabilir mi

- **Alınabilir (Apache-2.0, atıf ve lisans/NOTICE bildirimiyle).** `LICENSE` Apache 2.0 tam metnidir; Cargo ve API de Apache-2.0 der.
- `README.md` "License" bölümü (son satırlar) kütüphanenin Apache-2.0 olduğunu, ayrıca `eyre` ve `thiserror`'dan Apache-2.0 kod ve `ariadne`'den MIT lisanslı kod içerdiğini belirtir; kod parçası alınacaksa bu köken bildirimleri korunmalıdır. Bağımlılık olarak eklenirse Apache-2.0 telif/lisans bildirimi dağıtıma girer.
- Copyleft yoktur; UW'nin PolyForm-Noncommercial-1.0.0 lisansıyla uyum açısından izin verici lisanstır, bildirim yükümlülüğü vardır.

## UW'ye somut kazanç

- Mevcut `uw_diag` (`crates/uw_diag/src/lib.rs:172-230`) tek birincil span'ı düz `^^^` ile çizer; renk, ikincil/çoklu etiket, ilgili hata, kod bağlantısı, `NO_COLOR`/CI'da screen-reader modu, terminal genişliğine göre sarma yoktur. Miette bunların olgun uygulamasıdır.
- UW `uw_diag` sıfır bağımlılıklı, saf ve tek doğruluk kaynağıdır (`crates/uw_diag/Cargo.toml` boş `[dependencies]`; `lib.rs:1-21` katalog + `SourceFile` + `render`). Golden testler tanıları `uw_diag` çerçevesiyle döküp bayt-aynı bekler (`crates/uw_core/tests/golden.rs:15-20`). Bu yüzden Miette'yi `uw_diag`'ın yerine koymak modeli ikizler ve yüzlerce golden'ı kırar.
- Güvenli kazanç deseni: **`uw_diag` modelini koru**, yalnız `uw_cli`'de isteğe bağlı bir "süslü rapor" özelliği arkasında `uw_diag::Diagnostic` → `miette::MietteDiagnostic`/`ReportHandler` çevirisi yap; varsayılan `uw check` metni bayt-aynı kalsın. Alternatif: Miette'nin `Diagnostic` alan şemasından (code/url/help/labels/related/severity) ilham alıp `uw_diag`'a çok etiketli alanlar eklemek (bağımlılıksız).

## Maliyet (gün)

- **Yalnız referans: 0,5 gün** - çok etiketli alan/raporlama şemasını okuyup `uw_diag` tasarımına aktarmak.
- **Opsiyonel CLI katmanı: 2-3 gün** - `uw_cli`'ye opsiyonel özellik (`fancy-no-backtrace` veya `fancy`, `uw_diag`'a bağımlılık eklemeden) + `Diagnostic`→`MietteDiagnostic`/`ReportHandler` eşlemesi + renkli/`NO_COLOR`/CI/narrated snapshot testleri + lisans bildirimi. Varsayılan çıktı değişmediği için golden churn yoktur.
- **`uw_diag`'ı Miette tabanlı yeniden yazmak: 5-8 gün + yüksek golden kırılma riski** - önerilmez.

## Riskler ve tuzaklar

- **Bağımlılık ağırlığı:** `fancy` `backtrace`, `backtrace-ext`, `terminal_size`, `supports-*`, `owo-colors`, `textwrap` getirir; `syntect-highlighter` çok daha ağırdır (`Cargo.toml` özellik blokları). CLI ikili boyutu ve derleme süresi artar.
- **Varsayılan çıktıyı değiştirme:** Golden tanı metni bayt-aynı beklenir; Miette'yi varsayılan renderer yapmak testlerde toplu kırılma ve kullanıcı çıktısında habersiz değişim demektir.
- **Test kırılganlığı:** Renk/terminal genişliği/ortam algılama (CI, `NO_COLOR`, `CLICOLOR`, terminal boyutu) snapshot testlerinde platform ve ortama duyarlı olabilir; açık ayarlarla sabitlenmeli.
- **Lisans bildirimi:** Apache-2.0 atıf/NOTICE ve `README`'de belirtilen eyre/thiserror/ariadne kökenli kod bildirimleri unutulmamalıdır.
- **Türetme makrosu bağımlılığı:** Bizim tanılar `std::error::Error` türevi değil düz veri yapılarıdır; `#[derive(Diagnostic)]` yerine `MietteDiagnostic`/handler ile dinamik çeviri gerekir.
- **Sürüm ve bakım:** 7.6.0, Apache-2.0; son commit 2026-06-25, 1.0 değil ama olgun; nadir de olsa API değişebilir.

## Öneri

**Koşullu al (P1): çekirdeğe değil, opsiyonel CLI katmanına.** İlk somut adım: `uw_cli` içinde özellik bayraklı küçük bir prototip (`fancy-no-backtrace` tercih edilerek) ile birkaç `uw_diag::Diagnostic`'i renkli, çok etiketli rapor olarak yazdırıp `NO_COLOR`/CI/narrated çıktısını snapshot'la; varsayılan `uw check` metninin bayt-aynı kaldığını mevcut golden testlerle doğrula. Kullanıcıya belirgin fayda yoksa bağımlılık eklenmez, yalnız referans kalır. Ariadne'den (arşivli) önce tercih edilecek adaydır.
