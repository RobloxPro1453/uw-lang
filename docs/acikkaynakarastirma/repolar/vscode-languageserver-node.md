# vscode-languageserver-node

> **Özet:** Microsoft'un TypeScript/Node monoreposu: LSP 3.18 için `vscode-languageserver-protocol`, `vscode-languageserver-types`, `vscode-jsonrpc`, sunucu/istemci ve metin belgesi npm paketleri (MIT). UW'nin Rust `uw lsp` sunucusuna **doğrudan bağımlılık değil**, yetenek pazarlığı, belge senkronizasyonu, iptal/geri-basınç ve protokol şema alanları için P2 protokol referansı ve test fikri kaynağıdır.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/microsoft/vscode-languageserver-node> |
| Son commit | 2026-12-18, `111a472` (`git log -1`: `2026-12-18 16:43:57 +0100`, "Merge pull request #1985 ..."; `commits.atom` aynı; GitHub API `/search/repositories` `pushed_at=2026-12-18T17:45:26Z`, `stars=1805`, `forks=440`, `archived=false`; erişim 2026-12-18) |
| Lisans | **MIT** - `License.txt` ("Copyright (c) Microsoft Corporation ... MIT License"), kök `package.json` `"license": "MIT"`, her paketin `package.json` `license: "MIT"` (`types`, `textDocument`, `jsonrpc`, `protocol`, `server`, `client`), GitHub API `license.spdx_id=MIT`. Erişim: 2026-12-18. |
| Klon | `_yerel/acikkaynakarastirma/repolar/vscode-languageserver-node/` - SHA `111a472d1f955fbb05b17cfc1e1b0b3e47e035ba` (`git log -1`; `git clone --depth 1`, dal `main`) |
| Dil / boyut | TypeScript/Node monorepo; `.git` hariç 447 dosya, ~3,0 MB; 201 `.ts` dosya, ~48.644 TS satırı; 6 paket: `vscode-jsonrpc@10.0.2`, `vscode-languageserver-protocol@3.18.7`, `vscode-languageserver-types@3.18.6`, `vscode-languageserver-textdocument@1.0.16`, `vscode-languageserver@11.0.2`, `vscode-languageclient@12.0.0` (`*/package.json`); GitHub boyutu 9.471 KB. Testler Mocha (`tdd`); klonda `test(`/`suite(` eşleşmeleri (grep, kesin test sayısı değil): `jsonrpc` 138, `types` 61, `textDocument` 69, `client-node-tests` 279, `protocol` 30, `server` 24, `client` 1. |
| Öncelik | **P2** - v0.4'e doğrudan kod/kapı katmaz; `uw lsp` protokol doğruluğu ve yeni LSP yöntemleri için referans; Node bağımlılığı olarak eklenmez (RAPOR.md:316 ve notlar/14-tauri-monaco.md:31 ile uyumlu). |

## Ne yapar (kanıtlı)

- README (`README.md:3-18`) altı npm modülünü ve işlerini listeler: istemci (`vscode-languageclient`), Node sunucusu (`vscode-languageserver`), sunucu metin belgesi (`vscode-languageserver-textdocument`), protokol tanımı (`vscode-languageserver-protocol`), tipler (`vscode-languageserver-types`) ve alttaki mesaj protokolü (`vscode-jsonrpc`). Kurulum `npm install`, paketler arası bağ `npm run symlink`; `package.json` script'leri `tsc -b` derleme ve `mocha --ui tdd "build/test/**/*.test.js"` ile test koşar.
- Paket yapısı ve sürümler paket `package.json` dosyalarından: `types` 3.18.6, `textDocument` 1.0.16, `jsonrpc` 10.0.2, `protocol` 3.18.7, `server` 11.0.2, `client` 12.0.0; README'nin "3.18.7 Protocol, 10.0.2 JSON-RPC, 12.0.0 Client and 11.0.2 Server" başlığıyla aynı. Kaynak ağaçları: `jsonrpc/src/common/{connection,cancellation,semaphore,messageBuffer,messages,linkedMap,...}.ts`; `protocol/src/common/protocol.*.ts` (semanticTokens, fileOperations, notebook, inlayHint, inlineCompletion, textDocumentContent, diagnostic, progress vb.); `server/src/common/server.ts` + özellik modülleri; `client/src/common/client.ts` + ~60 özellik/kod dönüştürücü dosyası; `node/` ve `browser/` girişleri ayrı.
- Yetenek modeli: `protocol/src/common/protocol.ts` içinde `ClientCapabilities` (:1085; `workspace`, `textDocument`, `notebookDocument`, `window`, `general`, `experimental`, `id` gibi alanlar), `ServerCapabilities` (:1227; `positionEncoding`, `textDocumentSync`, `completionProvider`, `hoverProvider`, `signatureHelpProvider`, `definitionProvider`, `documentSymbolProvider`, `codeActionProvider`, `semanticTokensProvider`, `inlayHintProvider`, `inlineCompletionProvider`, `callHierarchyProvider`, `linkedEditingRangeProvider` dahil onlarca alan), `InitializeResult` (:1564), `TextDocumentSyncOptions` (:1909). `protocol/metaModel.json` + `metaModel.schema.json` ve `changes/impl-spec-diff-2026-5-2*.md` deklaratif spesifikasyon farkı dosyaları da repoda.
- JSON-RPC katmanı: `jsonrpc/src/common/connection.ts` iptal stratejisi (`CancellationStrategy.Message`, `$/cancelRequest` :33; `cancellationStrategy` seçimi :683; kuyruğa alınmış iptalin okunduğu anda ele alınması :782, :878-879), `semaphore.ts`, `sharedArrayCancellation.ts`, `linkedMap.ts`. README'nin 3.18.7/10.0.2 notları "repeated cancellation safe", "semaphore slots occupied until thenables resolve or reject", "LinkedMap.delete/LRUCache.delete existing falsy values" düzeltmelerini sayar.
- Sunucu yüzeyi: `server/src/common/server.ts` `createConnection` (:1471), `onInitialize` (:1011), `onCompletion` (:1160), `onDefinition` (:1188), `onDocumentFormatting` (:1275); ayrıca semanticTokens, inlayHint, inlineCompletion, inlineValue, callHierarchy, typeHierarchy, fileOperations, linkedEditingRange, moniker, notebook, textDocumentContent, workspaceFolder, diagnostic, foldingRange, progress, configuration, showDocument modülleri.
- İstemci yüzeyi: `client/src/common/client.ts` `class LanguageClient` (:2506), 2.700 satırlık `client.ts` ve VS Code istemci makinesi, özellik başına istemci modülleri (`definition.ts`, `formatting.ts`, `semanticTokens.ts`, `inlineCompletion.ts`, `notebook.ts`, `diagnostic.ts` vb.); `client-node-tests/` 36 dosya; ayrıca `testbed/` 28 dosya. Bu kısım VS Code uzantı API'sine bağlıdır, UW Studio/Monaco için taşınamaz.
- Doğrulama sınırı: klon sığ (`--depth 1`) olduğundan toplam commit sayısı ve eski sürüm geçmişi doğrulanmadı; test sayıları kaynak metinde `test(`/`suite(` grep sayımıdır, çalıştırılmadı.

## Lisans ve kod alınabilir mi

- **Alınabilir (MIT; atıf ve lisans bildirimiyle).** `License.txt`, kök ve tüm paket `package.json` MIT der; GitHub API de `MIT` döndürür. Kopyalanan her dosyada Microsoft telif + MIT izni korunmalıdır.
- Ancak bu repo bir **Node/TypeScript çalışma zamanı** sunar; UW Rust olduğundan kod kopyalamak pratikte yeni bir JS bağımlılığı doğurur. Önerilen kullanım protokol alan adları, yöntem/parametre şemaları, hata kodları ve test senaryolarının okunup Rust'ta temiz oda yeniden yazılmasıdır. Node paketi olarak eklenmez; ikili dağıtıma lisans bildirimi gerekmez (kod kopyalanmadıkça).
- `types`/`protocol` içindeki şema açıklamalarından alıntı yapılırsa MIT atfı verilmelidir; Microsoft adı/logosu UW ürününü onaylıyor gibi kullanılamaz.

## UW'ye somut kazanç

- UW'nin mevcut sunucusu `crates/uw_cli/src/lsp.rs` + `lsp/{actions,catalog,docs,intel,semantic}.rs` elle JSON-RPC çerçevelemesi ve elle kurulan JSON nesneleriyle çalışır; bu repodaki `protocol.ts` yetenek alanları, `TextDocumentSyncOptions` (açık/kapalı, artımlı tam senkron mu?), `InitializeResult` ve hata şekilleri **alan adı/isteğe bağlılık karşılaştırması** için kanonik LSP 3.18 kaynağıdır (RAPOR'da zaten "protokol referansı ve test düşünce kalıbı" diye konumlanmıştır).
- Yeni LSP yöntemleri eklenirken (formatting/rangeFormatting, inlayHint, codeLens, callHierarchy, inlineCompletion, fileOperations, diagnostic pull) istek/yanıt JSON şekilleri ve `ClientCapabilities` ↔ `ServerCapabilities` pazarlığı buradan satır satır karşılaştırılabilir; `tower-lsp-server` (tipli Rust çerçevesi) ve `lsp-types` (2024'te durmuş 0.97.0) raporlarıyla birlikte üçlü referans oluşur.
- JSON-RPC test fikirleri: `$/cancelRequest`'in okunmadan önce iptal edilmiş/atılmış token'da güvenli olması, istek kuyruğu/`maxParallelism` semaforunun thenable çözülene kadar slot tutması, `LinkedMap`/`LRUCache` truthy-falsy silme kenarları. UW'nin elle yazılmış `read_message`/`handle` döngüsünde benzer kenar durumları `cargo test` ile sınanabilir; testler Node çalıştırmadan Rust uyum testi olarak yazılır.
- Studio/Monaco tarafına dair doğrudan kodluk fayda yoktur: `client` paketi VS Code uzantı API'sine bağlıdır; `monaco-languageclient` / `lsp-client` raporlarındaki Monaco hattı esas alınmalıdır.

## Maliyet (gün)

- **Referans karşılaştırma: 1-2 gün** - `uw lsp`'nin mevcut initialize/capability yanıtlarını `protocol.ts` tipleriyle karşılaştır, eksik/yanlış alanları ve `uw fmt` için formatting/rangeFormatting eklerken gereken yetenekleri listele; test senaryoları için 3-5 JSON-RPC kenar durumu çıkar.
- **Uygulama (opsiyonel, mevcut Rust sunucusunda): 2-4 gün** - yalnız seçilen yöntemler + iptal/kuyruk semantiği + testler; yeni crate/Node bağımlılığı yok. Toplam **3-5 gün**; doğrudan ürün özelliği olmadığı için yalnız v0.5 LSP genişlemesi gerçekten istendiğinde harcanmalıdır.

## Riskler ve tuzaklar

- **Dil/runtime farkı:** Repo Node/TypeScript için ana makine sunar; Rust `uw_cli`'ye taşınacak bir kütüphane değildir. Yanlışlıkla npm paketi/Node sidecar bağımlılığı eklemek dağıtım boyutu, lisans bildirimi ve güncelleme yükü getirir.
- **Sürüm kırılganlığı:** `protocol` sürümü LSP spesifikasyon sürümünü izler, `jsonrpc`/`client`/`server` bağımsız semver kullanır (protocol README); README "Next" bölümü `MessageStrategy.handleMessage` için kullanımdan kaldırma/isteğe bağlı hale gelme uyarısı taşır. Kopyalanan protokol şekli hemen eskiyebilir; hedef LSP sürümü (3.18) sabitlenmelidir.
- **Test ölçümü:** Sayılar klondaki metin eşleşmesidir; testlerin bu dalgada koşturulması/Node bağımlılıklarının kurulması yapılmadı. `client` test yoğunluğu düşük görünür; gerçek güvence UW'nin kendi uyum testleridir.
- **Kapsam yanılsaması:** `client/src/common` (2.700 satırlık `client.ts` dahil) VS Code API'sine yöneliktir; Monaco/WebView istemcisine "uyarlanır" varsayılmaz. Bu repo "her şeyi yapan Rust LSP çerçevesi" değil, protokol sözlüğüdür.
- **API kanıt yöntemi:** Doğrudan `/repos/microsoft/vscode-languageserver-node` çağrısı bu oturumda anonim saatlik kota (403) nedeniyle alınamadı; meta veriler GitHub'ın arama API'si (`/search/repositories`, `license.spdx_id=MIT`) + `commits.atom` + HTML sayfası + klon `git log` ile doğrulandı. Erişim tarihi 2026-12-18.

## Öneri

**P2 - yalnız protokol referansı; şimdilik geç.** İlk somut adım: `uw lsp` için `protocol/src/common/protocol.ts` (`ClientCapabilities`, `ServerCapabilities`, `TextDocumentSyncOptions`, `InitializeResult`) alanlarını listeleyen kısa bir yetenek karşılaştırma notu çıkar; mevcut `lsp.rs` testlerine `$/cancelRequest` tekrarlı iptal ve istek sırası için 2-3 kenar testi ekle. Yeni LSP yöntemi işi gerçekten açıldığında (`uw fmt` → `textDocument/formatting` gibi) bu referanstan yararlan; Node bağımlılığı ekleme.
