# salsa

> **Özet:** Girdileri sorgu grafiği olarak modelleyip sonuçları memoize eden, değişince yalnız etkilenen türetilmiş sorguları yeniden hesaplayan artımlı hesaplama çerçevesi (Apache-2.0 OR MIT; 0.29.0, "experimental" olarak tanımlı, 1.0 öncesi). UW'nin toplu derleme hattı ve alt süreç çağıran LSP'si için **şimdilik erken**; önce ölçüm ve hafif süreç-içi önbellek gerekir, Salsa ancak ölçülen darboğaz doğrularsa P2 prototipidir.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/salsa-rs/salsa> |
| Son commit | 2026-12-18, `9fab224` (`git log -1`: `2026-12-18 07:10:09 +0000`; GitHub API `pushed_at=2026-12-18`, `stars=3075`, `archived=false`; erişim 2026-12-18) |
| Lisans | Apache-2.0 OR MIT - kök `Cargo.toml` `workspace.package.license = "Apache-2.0 OR MIT"`, `LICENSE-APACHE` ve `LICENSE-MIT` mevcut; GitHub API tek alan olarak `Apache-2.0` döndürür. Dosyalar çift lisansı doğrular. |
| Klon | `_yerel/acikkaynakarastirma/repolar/salsa/` - SHA `9fab22455af3509f816ec781f93fc92bfdce5bbb` (`git log -1`) |
| Dil / boyut | Rust (sürüm 0.29.0, edition 2024, `rust-version = "1.95"`, repodaki `rust-toolchain.toml` kanalı `1.100`); klonda 326 `.rs`, 44.343 satır, 355 `#[test]` özniteliği (297'si `tests/` altında); `salsa`, `components/salsa-macros`, `components/salsa-macro-rules` |
| Öncelik | **P2** - "experimental" 0.x, hızlı API/mimari değişim, UW tarafında artımlılık ihtiyacı henüz ölçülmedi |

## Ne yapar (kanıtlı)

- README ana fikir (`README.md:18-31`): program **sorgular** kümesidir; her sorgu `K -> V` eşlemesidir. **Inputs** temel girdilerdir ve istendiğinde değiştirilebilir; **Functions** yan etkisiz saf fonksiyonlardır, sonuçları memoize edilir; girdi değişince memoize değerlerin hangilerinin yeniden kullanılıp hangilerinin yeniden hesaplanacağına çerçeve karar verir.
- API yüzeyi: `Database` trait'i (`src/database.rs:38`, `#[salsa::db]` ile alt trait türetilir), girdi/türetilmiş sorgu/izlenen struct makroları `#[salsa::input]`, `#[salsa::tracked]` (ör. `tests/cycle_initial_previous_value.rs:6`, `tests/accumulate-custom-debug.rs:9`), `#[salsa::tracked]` struct için `src/tracked_struct.rs`, interned değerler için `src/interned.rs`, döngü/`cycle_initial`, accumulator, iptal (`cancelled.rs`), durability (`durability.rs`), isteğe bağlı `rayon` paralel haritası ve `persistence` (serde/erased-serde) özellikleri (`Cargo.toml` `[features]`).
- Varsayılan özellikler `salsa_unstable`, `rayon`, `macros`, `inventory`, `accumulator`; bağımlılıklar arasında `boxcar`, `crossbeam-queue`, `crossbeam-utils`, `hashbrown`, `hashlink`, `indexmap`, `intrusive-collections`, `parking_lot`, `portable-atomic`, `rustc-hash`, `smallvec`, `thin-vec`, `tracing` vardır.
- Kitap ve örnekler: `book/src/` altında `tutorial.md`, `overview.md`, `how_salsa_works.md`, `cycles.md`, `tuning.md`, `common_patterns.md`, `reference.md`; `examples/calc` ve `examples/lazy-input`. Testler kapsamlı görünür: `tests/` altında döngü (`cycle_*`), biriktirme (`accumulate*`), iptal, backdate, derive, compile_fail/compile_pass, tracked struct vb.; 297 test özniteliği `tests/` altında, toplam 355.
- `CHANGELOG.md`: 0.29.0 **2026-12-16** tarihli; 0.29.0 içinde memo tablosu tahliyesi/okuyucu yarışı, Salsa ID'de ayrılmış indeks reddi, tracked alan revizyonları, tracked struct yuva yeniden kullanımı, interned yuva LRU, komşu yuvalar üzerinde ödünç alma, storage nonce yeniden kullanımı ve aynı veritabanında interner haritası/yuvaları gibi düzeltmeler listelenir (`#1535`-`#1543` ve devamı). Bu, aktif geliştirme kadar son sürümde bellek/yarış düzeltmelerinin de yoğun olduğunu gösterir.
- Upstream CI `.github/workflows/test.yml` içinde görülen işler `runs-on: ubuntu-latest` (satır 29, 69, 94, 127, 134); klonda Windows koşucusu görülmedi.

## Lisans ve kod alınabilir mi

- **Alınabilir (Apache-2.0 OR MIT; seçilen lisansın atıf/bildirim yükümlülüğüyle).** `Cargo.toml` workspace lisansı "Apache-2.0 OR MIT"; `LICENSE-APACHE` ve `LICENSE-MIT` tam metinleri klonda mevcut. GitHub API'nin yalnız Apache-2.0 göstermesi çift lisansı geçersiz kılmaz.
- Bağımlılık olarak eklenirse transitif crate'lerin lisans bildirimleri dağıtıma girer; kopyalama yapılmadan crate bağımlılığı tercih edilir. Copyleft bileşen bu depoda görülmedi (transitif denetim ayrı iş).

## UW'ye somut kazanç

- Hedef: IDE/derleyicide dosya değişince yalnız etkilenen syntax/type/definition/tanı sorgularını yeniden çalıştırmak; büyük projelerde `uw check`/`uw build` tekrarlarını hızlandırmak. Salsa bunun için olgunlaşmış kalıptır: memoizasyon, erken kesme (early cutoff), paralel sorgular (`rayon`), döngü yönetimi, accumulator ile tanı toplama, isteğe bağlı kalıcılık.
- UW'nin bugünkü durumu kanıtlı: `uw_core::parse` tek dosyayı işleyip sahipli `ast::File` (kaynak metni, importlar, warn'lar) döndürür ve hatalı dosyada `Err(Vec<Error>)` verir (`crates/uw_core/src/parse.rs:19-63`); her dosya/feature çağrısı bağımsız çalışır. LSP'de `didOpen`/`didSave` her seferinde alt süreçle `uw check --json` çalıştırır (`crates/uw_cli/src/lsp.rs:313-375`), `didChange` ise yalnız tamponu yeniden parse eder (`lsp.rs:2867-2888`, `parse_only_diag` `:405`). Kalıcı sorgu veritabanı, dosya bağımlılık grafiğiyle geçersiz kılma veya artımlı checker yoktur; `Cargo.lock`'ta `salsa` yoktur.
- Bu nedenle Salsa'nın kazancı **ölçülene kadar varsayımdır**: küçük/orta `.uw` projelerinde baskın maliyet parse/check sorgularının tekrarı değil, Python kit/alt süreç/atlas G/Ç ise Salsa yanlış çözümdür. Artımlılık gerekirse önce dosya-seviyeli önbellek + değişen dosya ve import bağımlılıklarının geçersiz kılınması (Salsa'sız, düşük riskle) çoğu kazancı sağlayabilir.
- Salsa'nın gerçek kazancı rust-analyzer ölçeğinde, aynı girdi üzerinde onlarca farklı türetilmiş sorgu (parse, item tree, tipler, çözünürlük, tanılar, tamamlamalar) sık sık ve kısmi çağrıldığında ortaya çıkar; UW'nin bugünkü `uw_core` hattı ise tek geçişli toplu lowering ağırlıklıdır.

## Maliyet (gün)

- **Ölçüm + hafif alternatif: 1-2 gün** - gerçek büyük mod kaynağı/korpus üzerinde `uw check`/`build` aşamalarını zamanla; LSP için alt süreç yerine süreç-içi analiz + dosya başına parse önbelleği + import grafiği geçersiz kılması tasarla. Salsa bağımlılığı gerekmez.
- **Salsa prototipi (ayrı crate/feature arkasında): 5-8 gün** - `parse_file(db, file_id) -> Arc<File>` / `diagnostics(db, file_id)` gibi birkaç sorguyla mevcut sonuçların bayt-aynı kaldığını golden kapısıyla doğrula, memo hit oranını ve süre kazancını ölç; `Database`, `#[salsa::input]`, `#[salsa::tracked]`, iptal/döngü davranışını öğren; 0.29 API'siyle uyumlu testler.
- **Üretim entegrasyonu: 15-25 gün+** - `ast::File`/lowering/check/view/emit sınırlarını sorgu grafiğine taşımak veya ikiz modeli senkron tutmak, Salsa'yı `uw_core` genel API'sine sızdırmadan sürüm yükseltmelerini takip etmek, determinizm (golden iki kez lowering) ve save-safety kapılarını korumak. Gerekçe: 0.29 hâlâ "experimental", kırıcı sürümler sık ve derleyici çekirdeğinde yüksek riskli refactor.

## Riskler ve tuzaklar

- **Olgunluk/API oynaklığı:** `Cargo.toml` açıklaması "(experimental)", sürüm 0.29.0 (1.0 yok); 0.29.0 iki gün önce çıkmış ve birçok eşzamanlılık/bellek/yarış düzeltmesi içeriyor. Yükseltmeler kırıcı olabilir; uzun ömürlü bakım yükü getirir.
- **MSRV/araç zinciri:** `rust-version = "1.95"`, edition 2024, repoda kanal `1.100`. Bu makinede `rustc 1.100.1` var, yani yerel derleme engeli görünmüyor; ancak projenin GitHub Actions CI'ı "stable" kuruyor (`.github/workflows/ci.yml:58-59`), stable'ın 1.95+ olduğu varsayımı sürüm anında doğrulanmalıdır.
- **Platform doğrulaması:** Upstream test işleri klonda yalnız `ubuntu-latest`; Windows'ta çalışma bu dalgada doğrulanmadı (saf Rust olsa da `boxcar`/`parking_lot`/`portable-atomic` gibi bağımlılıklar ve zamanlama testleri platform farkı gösterebilir). Klon derlenmedi/test edilmedi (kural: cargo yok).
- **Paralel sorgu ve determinizm:** `rayon`/paylaşılan veritabanı ile sorgu sırası ve panik/iptal davranışı derleyici çıktısını etkilememeli; UW'nin golden testleri iki kez lowering'in bayt-aynı olmasını bekler (`crates/uw_core/tests/golden.rs:769-800`).
- **Yanlış darboğaz teşhisi:** Asıl maliyet alt süreç başlatma, kit/Python veya büyük atlas G/Ç ise Salsa kazanç sağlamaz, karmaşıklık ekler. Ölçümsüz geçiş yasaktır.
- **Döngü ve bellek:** Karmaşık import döngüleri, `cycle_initial` gibi sezgisel değerler yanlış tanı üretebilir; artımlı grafik bellekte uzun ömürlü LSP oturumunda büyürse sınır/tahliye politikası gerekir (`tracked_struct`/interned slot yönetimi changelog'da sık değişiyor).

## Öneri

**P2 - şimdilik referans; ancak ölçümden sonra prototip.** İlk somut adım: büyük bir mod kaynağı/`.uw` projesi üzerinde `uw check`/LSP `didSave` süresini aşamalara ayırıp ölçmek (parse, lowering, checker, alt süreç, kit/atlas). Tekrar eden parse/check maliyeti baskınsa `uw_cli`/LSP içinde süreç-içi analiz + dosya önbelleği + import bağımlılık grafiği uygulanır; bu bile yetersiz kalırsa ayrı bir crate'te Salsa 0.29 ile `parse_file`/`diagnostics` sorguları üzerinden prototip yazılıp golden ve zaman ölçümleriyle karşılaştırılır. Salsa `uw_core`'a doğrudan ve ölçümsüz girmez.
