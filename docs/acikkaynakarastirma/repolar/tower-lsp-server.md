# tower-lsp-server

> **Özet:** Eski `tower-lsp`'nin topluluk çatalı; Tower üzerine kurulu, tipli `LanguageServer` trait'i ve stdio/TCP taşımalı async Rust LSP sunucu çerçevesi (MIT OR Apache-2.0; repodaki sürüm 0.24.0-rc.1 ön sürümü). UW'nin elle yazılmış, senkron, tek iş parçacıklı LSP'si (`crates/uw_cli/src/lsp.rs` + `lsp/`) hazır ve 45 testle kapsanmış durumda; bu çerçeve **hemen zorunlu değil, eşzamanlılık/iptal/protokol genişlemesi tetiklendiğinde P1 geçiş adayıdır**.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/tower-lsp-community/tower-lsp-server> |
| Son commit | 2026-09-11, `a6ab04d` (`git log -1`: `2026-09-11 11:21:16 +0200`, "make changelog for v0.24.0-rc.1"; GitHub API `pushed_at=2026-09-11`, `stars=243`, `archived=false`; erişim 2026-12-18) |
| Lisans | MIT OR Apache-2.0 - `LICENSE-MIT` (Copyright (c) 2025 Milo Moisson), `LICENSE-APACHE`, `Cargo.toml` `license = "MIT OR Apache-2.0"`, README "License" bölümü. GitHub API tek alan olarak `Apache-2.0` döndürür; çift lisans dosyada doğrulanmıştır. |
| Klon | `_yerel/acikkaynakarastirma/repolar/tower-lsp-server/` - SHA `a6ab04da7e6301a5b14a668ae303badc1b574e0c` (`git log -1`) |
| Dil / boyut | Rust (sürüm 0.24.0-rc.1, edition 2024, MSRV 1.87); klonda 22 `.rs`, 5.552 satır, 14 `#[test]` özniteliği, 4 örnek (`examples/`); bağımlılıklar arasında `tokio` (varsayılan `runtime-tokio`), `tower 0.5`, `gen-lsp-types 0.11`, `dashmap 6`, `futures-util`, `futures-channel`, `httparse`, `memchr`, `serde`, `serde_json`, `tokio-util`, `tracing`, `bytes` |
| Öncelik | **P1** - mevcut sunucu çalışıyor; geçiş tetikleyicileri gerçekleşince prototip/geçiş |

## Ne yapar (kanıtlı)

- README: `tower-lsp`'nin topluluk çatalı (`README.md:17`), Tower tabanlı LSP uygulaması (`README.md:30`); üç parça: `LanguageServer` trait'i, async `LspService` ve `stdio`/TCP üzerinden istek-yanıt işleyen `Server` (`README.md:41-47`). Minimal tokio örneği `README.md:53-91`'dedir; `runtime-agnostic` özelliğiyle tokio dışı çalışma iddiası `README.md:93-102`'dedir.
- Kod kanıtı: `pub trait LanguageServer: (Send + Sync + 'static)` (`src/server.rs:138`; `initialize` `:146`), `pub struct LspService` (`src/service.rs:56`, `new` `:64`), `pub struct Server` (`src/transport.rs:54`, `serve` `:105`), ayrıca `custom_notification`/`stdio`/`tcp`/`websocket` örnekleri `examples/` altında. `#[lints.rust] unsafe_code = "forbid"` (`Cargo.toml`).
- Kapsam: `FEATURES.md` başlığı "Overall status: (89.5/95) ~94%" der; dosya kendisinin "as-is" ve anlık gerçekle birebir örtüşmeyebileceğini söyler. `CHANGELOG.md` 0.24.0-rc.1 (2026-09-11) LSP 3.18 `inlineCompletion`, `rangesFormatting`, `workspace/textDocumentContent`, `workspace/foldingRange/refresh` gibi eklemeleri; tiplerin `tower-lsp-community/ls-types`'tan `ribru17/gen-lsp-types`'e değiştiğini (kırıcı) ve yalnız yaşam döngüsü çekirdeğiyle ikili boyut küçültme seçeneğini listeler.
- README proje listesinde Biome ve Oxc (`README.md:106-107`) ile Harper, Polarity, Veryl, ast-grep vb. sayılır. Klondaki testler ağırlıklı düşük seviyeli JSON-RPC/codec/service testleridir (`src/jsonrpc.rs:123-195`, `src/codec.rs:280-384`, `src/jsonrpc/error.rs:209-218`; toplam 14 test özniteliği); handler davranışını kapsayan entegrasyon testi görülmedi.

## Lisans ve kod alınabilir mi

- **Alınabilir (MIT OR Apache-2.0; atıf ve lisans bildirimiyle, iki lisanstan biri seçilerek).** `Cargo.toml`, `LICENSE-MIT` ve `LICENSE-APACHE` çift lisansı doğrular; GitHub API'nin tek başına `Apache-2.0` göstermesi dosyadaki MIT seçeneğini ortadan kaldırmaz.
- Crate bağımlılığı olarak eklenirse hem crate hem transitif bağımlılıkların lisans bildirimleri dağıtıma girmelidir; copyleft bileşen bu depoda görülmedi (transitiflerin tam denetimi ayrı iştir).
- Kod kopyalama yerine bağımlılık olarak kullanmak daha anlamlıdır; yine de gerekirse küçük parçalar MIT/Apache atfıyla alınabilir.

## UW'ye somut kazanç

- UW'nin mevcut sunucusu: `crates/uw_cli/src/lsp.rs` 4.077 satır + `lsp/{actions 87, catalog 603, docs 659, intel 491, semantic 577}` = ~6.494 satır, toplam **45 `#[test]`** (lsp.rs 29 + alt modüller 16); başlıkta listelenen yöntemler `initialize`, `hover`, `completion`, `signatureHelp`, `semanticTokens/full`, `definition`, `documentSymbol`, `references`, `rename`, `workspace/symbol`, `codeAction` ve `didOpen/didChange/didSave/didClose`+`publishDiagnostics` (`lsp.rs:3-18`). Döngü tamamen senkron: `while !self.exit { read_message(); handle(); }` (`lsp.rs:1582-1589`), JSON-RPC çerçeveleme elle (`read_message` `:1592`, `write_message` `:1617`), `handle` `:2790`. `didOpen`/`didSave`'de `uw check --json` alt süreci çalıştırılır (`lsp.rs:313-375` `cmd`/`check_json_provider`), `didChange`'de yalnız bellekteki tampon parse edilir (`lsp.rs:2867-2888`, `parse_only_diag` `:405`). Çalışma alanının `Cargo.lock`'unda `tokio`/`tower` yoktur.
- tower-lsp-server bu elle yazılmış katmanı **tipli protokol mesajları + makro dağıtımı + async eşzamanlılık/iptal + geniş LSP 3.18 kapsamı** ile değiştirebilir; özellikle Studio/Monaco veya yeni `textDocument/formatting`, `rangeFormatting`, `inlayHint`, `codeLens`, `callHierarchy` gibi yöntemler eklenirken JSON şeklini elle kurma yükünü kaldırır, `stdio`/TCP/WebSocket taşımalarını hazır verir. `uw fmt` LSP entegrasyonu için `formatting`/`rangesFormatting` destekli tipleri hazırdır.
- Buna karşılık şu an kullanıcıya görünür eksik bu çerçeve olmadan da kapatılabilecek yöntemlerdir; mevcut sunucu 45 test ve paketlenmiş VS Code istemcisiyle (`editors/vscode/package.json:46-49` `uw.lsp.enabled` açıklaması) çalışır durumdadır. Geçiş doğrudan yeni özellik kazandırmaz, mimari borç/ölçek hazırlığıdır.

## Maliyet (gün)

- **Ölçüm/prototip (ayrı crate): 3-5 gün** - `crates/uw_lsp` (ROADMAP L-K1'deki ad) ya da feature arkasında tower-lsp-server 0.24.0-rc.1 ile mevcut arka ucu sar; `didOpen`/`hover`/`completion`/`publishDiagnostics`/`semanticTokens` yöntemlerini taşı; tokio altında bloklayan `uw check` alt sürecini `spawn_blocking` veya süreç-içi analize al; mevcut ham JSON-RPC testlerini stdio üzerinden uyum testi olarak koştur.
- **Tam geçiş: 8-12 gün** - 11+ yöntemin tamamı, `serde_json::Value` tabanlı özel mantığın tipli isteklere uyarlanması, iptal/eşzamanlılık davranışı, didChange/didSave yarış koşulları, hata/kenar durumları, tüm 45 testin ve VS Code e2e testlerinin yeşili, bağımlılık/lisans bildirimleri ve CI derleme süresi/kalan ikili boyutu ölçümü. Gerekçe: protokol katmanı küçük değil (6 bin satırın üzerinde sunucu + test bağlamı), blocking check mimarisi async'e taşınırken davranış korunmalı.

## Riskler ve tuzaklar

- **Ön sürüm (0.24.0-rc.1):** Repodaki sürüm release candidate; 0.24'te protokol tip kütüphanesi `gen-lsp-types`'e geçmiş (kırıcı), yeni LSP 3.18 yöntemleri ekleniyor; API oynaklığı ve kararlı sürüm zamanlaması bu dalgada crates.io'dan doğrulanmadı.
- **Bağımlılık/derleme maliyeti:** `tokio` + `tower` + `dashmap` + `gen-lsp-types` + `futures-util` + `httparse` çalışma alanına girer (`Cargo.lock`'ta şu an yok); `uw_cli` derleme süresi, ikili boyut ve Windows'ta async runtime davranışı ölçülmelidir. Gerileme durumunda geri dönüş maliyeti yüksektir.
- **Senkron→async mimari farkı:** Mevcut sunucu tek iş parçacıklı, bloklayan, alt süreç çağıran bir döngüdür; `uw check` çocuk süreci ve dosya G/Ç async çalışma zamanında yanlış bloklanırsa editörde donma yapabilir; istek iptali ve eski `didChange` sıralaması dikkatle modellenmelidir.
- **Düşük upstream test yoğunluğu:** Klonda yalnız 14 düşük seviyeli test özniteliği var; handler davranışı ve editör uyumu için güvence UW'nin kendi 45 testi + JSON-RPC uyum testleri olmalıdır. `FEATURES.md` kapsam yüzdesini "as-is, güncel gerçekle birebir olmayabilir" diye açıkça sınırlar.
- **İkiz uygulama riski:** Prototip üretimdeki elle yazılmış sunucuyla aynı anda yaşarsa iki protokol yolu bakımı ağırlaşır; önce arka uç mantığının taşıyıcıdan ayrılması (`lsp/{catalog,docs,intel,semantic,actions}.rs` zaten bu yönde) ve net bir "tek sunucu" kararı gerekir.
- **Ölçülmemiş kazanç:** Mevcut sunucunun gerçek editördeki gecikmesi/eksik yöntemiyle ilgili bu dalgada ölçüm yapılmadı; geçiş kararı bu ölçüme dayanmalıdır.
- **Alternatif `lsp-server`:** RAPOR/notlarda rust-analyzer'ın düşük seviyeli, senkron, hafif transport sunucusu olarak geçer; bu dalgada klonlanmadı/doğrulanmadı, tokyo getirmeden tipli çerçeveleme yeterliyse ayrıca incelenmelidir.

## Öneri

**P1 - hemen geçme; hazırlık yap ve tetikleyici bekle.** İlk somut adım: (1) mevcut `lsp.rs`'deki `uw check --json` çocuk süreç yolunu süreç-içi bir analiz API'sine çevirmek için arka uç sınırını netleştir (taşıyıcıdan bağımsız `Backend` fonksiyonları); (2) `textDocument/formatting` ve `rangeFormatting` gibi `uw fmt` yöntemleri elle yazılmış sunucuya eklenirken maliyeti ölç; (3) eşzamanlılık/iptal ihtiyacı, Studio/Monaco veya çok sayıda yeni protokol yöntemi gerçekten ortaya çıkınca ayrı `crates/uw_lsp` prototipinde tower-lsp-server (kararlı 0.24+ sürüm veya sabitlenmiş rc) ile mevcut JSON-RPC testlerini uyum kapısı yaparak kıyasla; avantaj kanıtlanmadan `uw_cli`'nin sunucu yolu değiştirilmez.
