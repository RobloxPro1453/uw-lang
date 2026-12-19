# Artımlı derleme ve LSP hızı (L08 araştırması)

> **Tarih:** 2026-12-19. **Tür:** Araştırma (L08, P1); kod yazılmadı. **Kaynaklar:** `docs/acikkaynakarastirma/ozet_derleyici.md` §3b–3c, `repolar/{salsa,rust-analyzer,ty,rowan,papyrus-tools,sourcepawn-studio}.md`, `crates/uw_cli/src/lsp.rs` (HEAD `2ef039fb`) + `lsp/`, `crates/uw_core/src/parse.rs`, `crates/uw_core/src/error.rs`, `docs/bilgi/DERLEME_SURESI.md`; kaynak kod ve gerçek ölçümler.
> **Kanıt kuralı:** Sayılar aksi yazılmadıkça bu oturumda alınan komut çıktısıdır; ölçülmeyenler **tahmin** ya da **ölçülmedi** diye işaretlidir. Ondalıklar nokta ile, birim ms/s'dir.
> **Paralel iş notu:** Ölçüm sırasında başka ajanların commit edilmemiş L09 (`lsp/workspace.rs`, `lsp.rs`), `uw_core/lower/*`, `report.rs`, Studio değişiklikleri çalışma ağacındaydı ve `target/debug/uw.exe` 01:43'te yeniden derlenmişti. Ölçümler bu ikilinin `%TEMP%\opencode\l08_uw.exe` kopyasıyla yapıldı: **uw 0.3.1, 19.12.2026 01:43:10, 35.4 MB, SHA-256 `9ED6C00B…F2F8B447`**. `HEAD` = `2ef039fb` (00:57). `lsp.rs` satırları HEAD'e, diğer dosyalar bu oturumda okunan çalışma ağacına aittir; L09 birleşince `lsp.rs` satırları kayar (fonksiyon adları kalıcıdır).

## 1. Kısa sonuç (karar özeti)

- **Yavaş olan "her değişiklik" değil.** `didChange` zaten çok hızlı: küçük dosyalarda 0.2–0.9 ms, 74 KB tek dosyada 16.4 ms (yalnız bellek-içi `uw_core::parse`). Yavaş olan **didOpen/didSave**: 1.8–8.6 s; çünkü her açma/kaydetme `uw check --json <klasör>` alt sürecini baştan çalıştırır. Bunun **~1.48 s**'si sabit açılış + `atlas.json` (6.56 MB) yükleme + boş proje lower/check; `parse` payı yalnız 8–29 ms.
- **En büyük tek darboğaz `uw_core::error::line_col`**: her çağrıda metni baştan tarıyor (`crates/uw_core/src/error.rs:70-86`). `semanticTokens/full` her token için çağırıyor (`crates/uw_cli/src/lsp/semantic.rs:273-282`); 74 KB dosyada **12.5–16.6 s** (19 KB 1.85 s → 39 KB 4.45 s → 74 KB 16.59 s, süper-doğrusal). Aynı yavaşlık `span_to_lsp` → `extract_document_symbols` üzerinden hover/completion/definition/documentSymbol/workspaceSymbol isteklerini de 74 KB'de 0.4–1.1 s'ye çıkarıyor.
- **Salsa benzeri query DB tek başına bu tabloyu çevirmez:** parse zaten 8–29 ms; asıl maliyet alt süreç + atlas yükleme + lower/check (`uw check` toplamı 1.87–5.46 s) ve karesel `line_col`. Salsa 0.29.0 "experimental" (Apache-2.0 OR MIT), rapor tahmini 5–8 gün prototip + 15–25+ gün üretim.
- **NET karar:** Salsa bağımlılığı **şimdi eklenmez**. Sırayla: (1) satır dizini + `line_col` düzeltmesi, (2) belge/sembol/parse memo ve `didOpen`/`didSave`'da içerik özetiyle erken çıkış, (3) `uw check` çekirdeğini süreç-içi çağrılabilir hale getirip LSP'de atlas/lock'u bir kez yüklemek (açık buffer'ları da hesaba katar), (4) ancak ölçüm hâlâ hedefi aşıyorsa ayrı crate'te Salsa prototipi. Ayrıntı §7.

## 2. Bugünkü mimari (kanıt)

| Alan | Bugün (kanıt) |
|---|---|
| Sunucu | `uw lsp`: elle yazılmış stdio JSON-RPC, `Content-Length` çerçeveleme, tek senkron döngü `read_message` → `handle` (`lsp.rs:1582-1588, 1592-1619, 2790`; async/tokio yok). `initialize` yetenekleri: `textDocumentSync: 1` (Full), hover, completion, signatureHelp, semanticTokens (full), definition, documentSymbol, references, codeAction, workspaceSymbol, rename (`lsp.rs:2823-2844`). |
| didOpen/didSave | `publish_full` → `check_json_provider`: `current_exe()`'i `["check","--json",<proje klasörü>]` ile **alt süreç** olarak bloklayarak çalıştırır, stdout NDJSON'unu belgeye süzer (`lsp.rs:334-384, 2685-2690, 2859-2865, 2963-2969`). Buffer yalnız klasör yoksa/alt süreç açılamazsa fallback; yani kaydedilmemiş buffer'ın anlamsal tanıları kaydetmeden gelmez. |
| didChange | Buffer'a `splice_range`/tam metin uygular, `parse_only_diag` çağrılır: yalnız `uw_core::parse` hataları; uyarı/anlamsal/checker yok (`lsp.rs:405-447, 2867-2886`). |
| uw check (core) | `check_core` (`crates/uw_cli/src/check.rs:477-551`): `Atlas::from_path` (6.56 MB JSON; `check.rs:488-495`) → `lower_project` (`core_build.rs:825-987`: `read_project`, **tüm dosyaları parse** [Phase::Parse sayaçla ölçülür, `:874-881`], `imported_files`, `assign_modules`, `lower_with`) → **ikinci kez** `project_checker_problems` (`core_build.rs:720-740`: `read_project` + tüm dosyaları yeniden parse + `imported_files` + `checker_problems` → `check_file_with`, `:697-707`). Yani her `uw check` her dosyayı iki kez parse eder; istekler arası önbellek yoktur. |
| İstek işleyicileri | `span_to_lsp` her çağrıda `line_col` (`lsp.rs:529-532`); `extract_document_symbols` dosyayı baştan tarar ve her sembol için iki `span_to_lsp` çağırır (`lsp.rs:565+`, çağrılar `:527-780`); `semantic_tokens_result` her istekte `extract_document_symbols` + import dosyalarını yeniden çıkarır + `semantic::compute` (`lsp.rs:2157-2187`). |
| Katalog | `catalog.rs` `OnceLock`'ları: kelimeler, std modülleri, şemalar, `kit_identifiers` (`catalog.rs:507-562`); `kit_identifiers` ilk kullanımda `Atlas::from_path` ile 6.56 MB atlası yükler (`:540-562`). İlk semanticTokens/hover/completion çağrılarındaki 0.6–2.6 s soğuk gecikme bunu içerir. |
| Parser | `uw_core::parse` (`crates/uw_core/src/parse.rs:17-68`): lex + özyinelemeli iniş; hata varsa `Err(Vec<Error>)`, yoksa sahipli `ast::File` (kaynak `String` kopyası). Artımlı yeniden ayrıştırma, CST/trivia yok (lexer yorumları atar). |

**L09 notu (bizim işimiz değil):** Commit edilmemiş `crates/uw_cli/src/lsp/workspace.rs` bir arka plan işçisi, `WORKSPACE_DEBOUNCE = 250 ms`, `WATCH_DEBOUNCE = 120 ms` ve `workspace/didChangeWatchedFiles` ekliyor; workspace sağlayıcısı da hâlâ `uw check --json` alt sürecini çağırıyor (`workspace.rs:418-465`). L09 birleşince bu belgedeki LSP akış/satırları ve ölçümler yeniden kontrol edilmeli.

## 3. Gerçek ölçümler

**Yöntem:** Windows, PowerShell; `uw check --json <proje>` 5 kez (medyan/min/maks); aynı ikiliyle `--debug-counters` ile `Phase::Parse`; `uw lsp`'ye Python 3.12 stdio istemcisiyle `Content-Length` çerçeveli mesajlar gönderilip `textDocument/publishDiagnostics` (aynı URI) veya istek yanıtı gelene kadar geçen duvar süresi ölçüldü. Betikler repo dışında: `%TEMP%\opencode\l08_lsp_measure.py`, `l08_lsp_save.py`, `l08_lsp_warm.py`. Sabit taban için `%TEMP%\opencode\l08_min\main.uw` (`on game.start {\n    let x = 1\n}`, 32 B) kullanıldı; repo dosyalarına yazılmadı. **Kural gereği release derleme yapılmadı; tüm sayılar `target/debug` (optimize değil) ikilisidir.**

### 3a. `uw check --json` duvar süresi ve aşamalar

| Proje | Dosya / bayt (parse sayaç birimi) | `uw check` medyan (min–maks) | İlk `parse` (sayaç) | Sabit düşülünce kalan (lower+checker, çıkarım) |
|---|---|---:|---:|---:|
| `l08_min` (geçici) | 1 / 32 B | 1476 ms (1371–1533) | 0.23 ms | ~0 (sabit taban) |
| `examples/c8_dip` | 3 / 33.295 B | 1871 ms (1714–2142) | 7.9 ms | ~379 ms |
| `examples/merchant` | 4 / 47.741 B | 2380 ms (2227–2407) | 10.9 ms | ~882 ms |
| `examples/alex` | 24 / 35.468 B | 2890 ms (2708–3217) | 15.3 ms | ~1383 ms |
| `examples/deney_ui` | 1 / 74.077 B (2.015 satır) | 5029 ms (4655–5652) | 18.0 ms | ~3517 ms |
| `examples/company` | 11 / 169.175 B | 5459 ms (5362–5650) | 29.0 ms | ~3925 ms |

- **Sabit taban ~1.48 s** (boş sayılabilecek proje): süreç açılışı + atlas yükleme + iskelet lower/check. Atlas yüklemenin bu 1.48 s içindeki payı ayrı ölçülmedi; `atlas.json` 6.56 MB'dır (`target/uw-staging/atlas.json`).
- **Parse payı toplamın %0.4–1.6'sı** (ilk geçiş 8–29 ms; ikinci geçiş `project_checker_problems` sayaçla ölçülmüyor, ≈aynı kabul edilirse toplam parse 16–58 ms).
- "Kalan" = medyan − 1476 − 2×parse. Lowering ile checker'ı bugünkü CLI'da ayrı koşturan yol yok; `--debug-counters` yalnız `lower_project` içindeki parse'ı sayıyor, `Phase::Check` yalnız gated `uw build` içinde ölçülüyor. **Ayrı lowering/checker bölünmesi ölçülemedi.** Eski bir ölçüm (18.12.2026, HEAD `018fc7aa`, `docs/bilgi/DERLEME_SURESI.md`): `uw build examples/alex` içinde parse 0.018 s, checker 0.224 s, lower kalanı (okuma + `assign_modules` + lowering) 2.045–3.100 s — yani alex'te checker küçük, lowering baskın. `uw report --no-check` 25–95 ms sürüyor ama lower yapmıyor, bu yüzden aşama ölçümü için kullanılmadı.
- Not: Ilk koşu turunda (başka ajanların derleme yükü altında) `deney_ui` 5.41–20.27 s aralığında salındı; tablodaki değerler sakin koşudandır.

### 3b. `uw lsp` yanıt süreleri (ana dosya açıkken; soğuk = ilk çağrı, sıcak = sonraki)

| Proje (ana dosya) | didOpen | didChange medyan (10 düzenleme) | didSave medyan (3 kayıt) | hover sıcak | completion sıcak (soğuk) | semanticTokens sıcak (soğuk) | documentSymbol | workspace/symbol | definition |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `alex` (2.541 B) | 2735 ms | 0.5 ms (0.5–0.9) | 2741 ms | 6 ms | 76 ms (594) | 53 ms (660) | 1.4 ms | 112 ms | 4.2 ms |
| `merchant` (1.249 B) | 2373 ms | 0.4 ms (0.3–4.3) | 2521 ms | 59–77 ms | 90–102 ms (467) | 67 ms (653) | 1.5 ms | 78 ms | 73 ms |
| `company` (2.236 B) | 8560 ms | 0.9 ms (0.6–1.5) | 5765 ms | 3.4 ms | 466–478 ms (883) | 502 ms (961) | 1.5 ms | 498 ms | 2.5 ms |
| `c8_dip` (967 B) | 1815 ms | 0.2 ms (0.2–0.5) | 2033 ms | 0.4 ms* | 291–336 ms (751) | 38 ms (611) | 0.6 ms | 45 ms | 39 ms |
| `deney_ui` (74.077 B) | 6289 ms | 16.4 ms (15.2–29.8) | 5535 ms | 495–590 ms | 598–837 ms (1099) | **15.482–15.863 ms** (12.545) | 653 ms | 605 ms | 771–819 ms |

\* `c8_dip` seçilen konum (0,0) yorum satırı; sözcük yok, bu yüzden hover hızlı. Ölçümler ana dosya küçükken bile proje genelini (`uw check --json <klasör>`) kapsar. İkinci bir solo koşuda didOpen: alex 2639, merchant 2255, company 5416, c8_dip 1839, deney_ui 4824 ms (medyanlar ±%30 ortam yüküyle oynayabiliyor).

**Yorumlar:**
- `didOpen` ≈ `didSave` ≈ `uw check` duvarı + 0–0.5 s (alex 2741'e karşı 2890; company 5765'e karşı 5459; deney_ui 5535'e karşı 5029). Yani LSP'nin açma/kaydetme gecikmesi neredeyse tamamen alt süreçteki `uw check`'tir; alt süreç **diskteki** dosyayı okur.
- `didChange` yalnız parse: 0.2–16.4 ms. Bu yüzden **yorum satırı önbelleği** en iyi durumda 74 KB'de ~16 ms kazandırır (küçük dosyada <1 ms) — düşük öncelik.
- Soğuk ilk `semanticTokens` küçük dosyada bile 611–961 ms: `catalog::kit_identifiers()` atlası ilk kullanımda yüklüyor (`catalog.rs:540-562`). İlk `completion` 467–1.1 s (soğuk kelime listesi); ısındıktan sonra 76–837 ms.
- `deney_ui`'de semanticTokens sıcakken bile 15.5 s; diğer bütün istekler ~0.4–0.8 s (her biri `extract_document_symbols` → `span_to_lsp` → `line_col` çağırıyor). Sunucu senkron olduğundan bu süre boyunca diğer istekler kuyrukta bekler.

### 3c. Boyut ölçeklemesi (geçici kopya: `deney_ui/main.uw` ilk 1/4, 1/2, tamamı; `%TEMP%\opencode\l08_synth`)

| Parça | Bayt / satır | didOpen | didChange (3) | semanticTokens | documentSymbol |
|---|---|---:|---|---:|---:|
| 1/4 | 19.421 B / 504 | 1699 ms | 4.0–7.9 ms | 1848 ms | 83 ms |
| 1/2 | 38.973 B / 1.008 | 2275 ms | 11.8–22.6 ms | 4452 ms | 217 ms |
| tam | 74.077 B / 2.015 | 5682 ms | 18.3–31.2 ms | 16591 ms | 653 ms |

Bayt ~4× büyürken semanticTokens ~9× büyüyor (line_col O(token × dosya uzunluğu)); parse ~4× (4→18 ms, doğrusal); documentSymbol da süper-doğrusal (83→653 ms).

## 4. rust-analyzer ve ty mimarilerinden dersler

| Kaynak (rapor) | Mimari özü | UW'ye ders / sınır |
|---|---|---|
| `rust-analyzer` (MIT OR Apache-2.0; `repolar/rust-analyzer.md:16-25`) | El yazımı hata toleranslı parser olay akışı üretir, **asla hata döndürmez** `(T, Vec<Error>)`; `syntax` rowan kayıpsız CST + ungrammar'dan tipli AST (salsa/LSP bilmez, ağaç değer tipidir); `base-db` salsa 0.28.6: girdiler dosya metni/CrateGraph/cfg, opak `FileId`, dosya sistemi/Cargo bilmez; `hir-*` ad çözümü/tip; `ide-*` saf sorgular; LSP handlers istek/bildirim/session/main_loop'a ayrık. | Katman sınırları ve "girdi (metin, atlas/lock) ↔ türetilmiş (parse, check, tanı, sembol)" ayrımı bizim için de doğru çerçeve. Ama bugün `uw_core::parse` hatalı dosyada AST vermez (`parse.rs:52-67`), `lower_with` sahipli AST ve kilit durumuyla çalışır; doğrudan salsa'ya sarmak büyük refactor ister. Kod kopyalanmaz. |
| `ty` (MIT; `repolar/ty.md:16-21,30-33`) | `ruff_db` + salsa **0.29.0** CLI, LSP ve IDE arasında ortak; ince taneli artımlı analiz; pull diagnostic modern editörlerde push'tan hızlı; kural seviyeleri/suppression/baseline. `ty*` crate'leri 433 dosya / 408 bin satır, Python'a özgü. | Aynı DB'yi CLI + LSP + Studio paylaşması güzel hedef; ama ölçüm kapısı olmadan DB'yi taklit etmek 0.x API riskini çekirdeğe taşır. Pull diagnostic, LSP push maliyetini azaltan bağımsız bir aday. Kod kopyalanmaz. |
| `papyrus-tools` (Apache-2.0; `repolar/papyrus-tools.md:17-19,41`) | `papyrus-hir`: salsa girdileri `SourceFile` (metin) + `Project` (kompozisyon); türetilmiş önbellek: dosya ağacı, bildirimler, proje indeksi. "Gövde düzenlemek yalnız o dosyayı yeniden ayrıştırır; indeks yalnız betik adı değişince kurulur." Açık belge metni DB'ye işlenir. | En yakın küçük-dil örneği: sorgu taneleri `parse_file`, `file_decls`, `project_index`, `diagnostics`; açık buffer'ın DB'ye yazılması bizim "kaydetmeden anlamsal tanı yok" sorununun mimari cevabı. Kod alınmadı. |
| `sourcepawn-studio` (lisans çelişkili: `LICENSE` MIT, `Cargo.toml` GPL-3.0; `repolar/sourcepawn-studio.md:3,17-18,42-48`) | rowan + salsa 0.17 HIR, `ide-diagnostics`, INCREMENTAL sync, semanticTokens delta/range, call hierarchy. Salsa/rowan tabanlı HIR'e geçiş rapor tahmini 15–30+ gün. | **Kod alınamaz** (çelişki netleşene kadar). Yalnız yetenek/fikir: semanticTokens delta/range ve INCREMENTAL sync. |
| `salsa` (Apache-2.0 OR MIT, 0.29.0; `repolar/salsa.md:11-20,35-48`) | Girdi + saf memoize sorgu grafiği; değişince yalnız etkilenen türetilmişler yeniden hesaplanır; erken kesme, durability, iptal, rayon, accumulator, isteğe bağlı kalıcılık. 20+ transitif bağımlılık; `rust-version = "1.95"`, edition 2024; upstream testler yalnız `ubuntu-latest`; 0.29.0 16.12.2026'da çıktı, bellek/yarış düzeltmeleri yoğun. | Salsa yalnız "memo + bağımlılık grafiği" sağlar; dosya G/Ç, alt süreç, atlas yükleme ve karesel line_col hesabını kendiliğinden düzeltmez. Uzun ömürlü LSP'de bellek/tahliye siyaseti gerekir. |

**Lisans ve atıf:** Bu görevde hiçbir üçüncü taraf kodu kopyalanmadı, bağımlılık eklenmedi; bu yüzden `THIRD_PARTY_NOTICES.md` değişmedi. Gelecekte Salsa (Apache-2.0 OR MIT), rowan (MIT OR Apache-2.0), rust-analyzer (MIT OR Apache-2.0) ya da `papyrus-tools` (Apache-2.0) kodu/crate'i alınırsa atıf + lisans metni `THIRD_PARTY_NOTICES.md`'ye işlenir (B03 `cargo-about`). GPL/MPL/lisansı çelişkili kaynakların (sourcepawn-studio, Stylua, oraide vb.) kodu alınmaz; yalnız fikir okunur.

## 5. Salsa benzeri sorgu mimarisi UW'ye ne kazandırır?

**Model (öneri taslağı, kod yok):** Girdiler: `FileText(FileId, Arc<str>)` (açık buffer veya disk), `Atlas`, `SlotLock`/`FlowsLock`, proje dosya listesi. Türetilmiş sorgular: `parse_file(FileId) -> Result<Arc<ast::File>, Arc<[Error]>>`, `doc_symbols(FileId)`, `line_starts(FileId)`, `imports(FileId)`, `project_index` (ad → dosya/konum), `check_file(FileId)` / `project_diagnostics`. `didChange` yalnız o `FileText`'i değiştirir; Salsa değişmeyen dosyaların parse/sembol/tanılarını memo'dan döndürür; bağımlı sorgular ancak çıktı gerçekten değişince (erken kesme/backdating) yeniden koşar.

**Ölçüme dayalı beklenti:**
- Bugünkü `didChange` zaten 0.2–16.4 ms (yalnız parse) → Salsa'nın `parse_file` memo'su tek başına **en fazla ~16 ms/74 KB** kazandırır; küçük dosyada <1 ms. Değmez.
- `didOpen`/`didSave` 1.8–8.6 s; bunun parse payı 8–29 ms, sabit taban 1.48 s, lower+checker 0.38–3.92 s. Alt süreç korundukça Salsa hiçbir şey kazandırmaz. **Önce süreç-içi check + atlas/lock'un bir kez yüklenmesi gerekir**; bunun kazancı Salsa'sız da alınır.
- Salsa'nın gerçek katkısı, çok dosyalı projede **tek dosya değişince değişmeyen dosyaların pahalı türetimlerini** (tanı, indeks, sembol) atlamaktır. Bunun bugünkü `uw check` süresinden ne kadarı olduğu **ölçülmedi**; `lower_with` tüm projeyi tek geçişte indirdiği için dosya başına bağımsız sorguya ayırmak asıl iştir. Tahmin: company gibi 11 dosyalı projede bir dosya değişince lower+checker'ın bir kısmı (ör. 0.5–2 s) atlanabilir; **tahmin**, deney gerekir. `deney_ui` gibi tek büyük dosyada dosya yine değiştiği için Salsa'nın kazancı ~0'dır; orada çözüm `line_col`/line index ve checker maliyetidir.
- Yol boyunca gelen yan kazanç: CLI (`uw check`) + LSP + Studio aynı DB'yi paylaşırsa `uw check` tekrarları da hızlanır; ama `uw build`'in %85–87'si Python kiti olduğundan derleme süresine etkisi sınırlıdır (`DERLEME_SURESI.md`).

**Geçiş maliyeti ve riskler (rapor + gözlem):**
1. Salsa 0.29.0 **kararlı değil** ("experimental", 1.0 yok, kırıcı sürümler); yerel `rustc 1.100.1` uygun, ama CI "stable" kuruyor ve MSRV 1.95/edition 2024 varsayımı sürüm anında doğrulanmalı; Windows testleri upstream'de yok.
2. 20+ transitif crate (`rayon`, `parking_lot`, `boxcar`, `hashbrown`…) `Cargo.lock`'a girer; lisans bildirimleri ve tedarik zinciri büyür; derleme süresi artar.
3. `uw_core::ast::File` kaynak metni sahipleniyor; `lower_with`/`check_file_with` saf sorgu değil (kilit/modül ataması, `CoreData::builtin`, akış no'su). Sorguya sarmak ya `Arc`'lı yeni API ya ikiz model demek; golden testlerin **iki kez lowering bayt-özdeşliği** korunmalı.
4. Import döngüleri/`cycle_initial` yanlış tanı üretebilir; uzun ömürlü LSP oturumunda memo belleği büyür (tahliye/sınır siyaseti şart); iptal/paralellik (`rayon`) sıra ve belirlenimcilik sınavından geçmeli.
5. Rapor tahminleri: ayrı crate Salsa prototipi **5–8 gün**, üretim entegrasyonu **15–25+ gün**; rowan/CST pilotu ayrı **15–25 gün**. Bu iş için 0 gün kod (yalnız araştırma).

## 6. Daha basit iyileştirmeler ve beklenen kazanç

| # | İyileştirme | Kanıt / neden | Beklenen kazanç | Risk / emek (tahmin) |
|---|---|---|---|---|
| A1 | **Satır dizini (`LineIndex`) + `line_col`'u ikili aramayla değiştir**: belge başına satır başları bir kez hesaplanır; `semantic.rs` `positions` (273-282) ve `lsp.rs` `span_to_lsp` (529-532) bunu kullanır. | line_col her çağrıda baştan tarıyor (`error.rs:70-86`); 74 KB'de semanticTokens 15.5 s, 19→74 KB 1.85→16.59 s (süper-doğrusal). | semanticTokens **tahmin** 15.5 s → <0.2 s; hover/completion/documentSymbol/workspaceSymbol/definition 0.4–0.8 s → onlarca ms (tahmin). | Düşük risk, bağımlılıksız; ~0.5–1 gün; LSP birim testleri + konum eşdeğerlik testi. |
| A2 | **Belge başına memo**: içerik özeti/sürüm anahtarlı `Arc<ast::File>` + `Vec<DocSym>` + `LineIndex`; `extract_document_symbols`, `import_bindings`, `parse_only` sonucu tekrar kullanılır; import hedefleri için de küçük LRU. | Aynı belge için her istekte `extract_document_symbols` + import dosyaları yeniden okunuyor (`lsp.rs:2157-2187`); süreç-içi parse 8–29 ms. | Sembol çıkarma/parse tekrarı kalkar; A1'den sonra kalan ~10–50 ms'lik istekler ve her kayıtta 8–29 ms parse (tahmin). | Düşük–orta; ~1–2 gün; bellek sınırı (LRU) gerekir. |
| A3 | **didOpen/didSave'da erken çıkış + debounce**: proje dosyalarının (içerik özeti, atlas/lock) parmak izi değişmediyse önceki tanıları yayınla, `uw check` alt sürecini başlatma; hızlı art arda kayıtlarda (L09'un 250/120 ms debounce'u ile) tek check'e indir. | `didOpen`/`didSave` her seferinde tam alt süreç (2735/2741 ms alex); aynı içerik yeniden check ediliyor. | Değişiklik yoksa kaydetme ~0'a iner; art arda kayıtlarda CPU/t, tek kayıt gecikmesi değişmez (tahmin). | Düşük risk; ~0.5–1 gün; parmak izi eksik kalırsa bayat tanı riski (test: dosya/lock/atlas değişince yine koş). L09 ile uyumlanmalı. |
| A4 | **`project_checker_problems`'a hazır AST'leri geçir**: `lower_project`'ın parse ettiği `parsed`/`kept` dosyaları checker'a verilir; ikinci `read_project` + parse kaldırılır (`core_build.rs:720-740` vs `:874-888`). | Her `uw check` tüm dosyaları iki kez parse ediyor; parse 8–29 ms ×2. | Her check'te 8–29 ms + dosya okuma (tahmin); davranış aynı kalmalı (import filtresi/`left_out` farkı testli). | Düşük–orta; ~0.5 gün; golden/check JSON eşdeğerlik testi. |
| A5 | **didChange'de yorum/boşluk önbelleği**: düzenleme yalnız yorum/boşluk token'ına düştüyse tanıları koru, parse'ı atla (token sınırı için lex gerekir). | didChange zaten 0.2–16.4 ms; yorumlar lexer'da atılıyor (parse `parse.rs:20`). | En fazla ~16 ms (74 KB), küçük dosyada <1 ms — **düşük kazanç**. | Emek/risk değmez; istenirse yalnız dev dosya için sonra. |
| A6 | **Pull diagnostic / semanticTokens delta-range / INCREMENTAL sync**: istemci tanıyı istediğinde hesapla; tokenlarda yalnız değişen aralığı yolla. | ty modern editörlerde pull'u daha hızlı buluyor; sourcepawn-studio delta/range kullanıyor; bizim sunucu Full sync (`textDocumentSync: 1`) ve `full: true`. | Ağ yükü ve gereksiz tetiklemeler azalır; tek başına line_col problemini çözmez (A1 şart). | Orta; ~2–4 gün + istemci uyumu (Studio/VS Code/Zed); ayrı iş. |
| A7 | **Süreç-içi check**: `check_core` mantığını kütüphane fonksiyonuna çıkar (`check_core_with_buffers(dir, atlas, lock, &open_buffers) -> Vec<Diag>`); LSP atlas/lock'u bir kez yükler, alt süreç başlatmaz, açık buffer metinlerini kullanır. | Sabit taban 1.48 s (süreç + 6.56 MB atlas) her açma/kayıtta tekrar; bugünkü alt süreç diskteki dosyayı okuyor (`lsp.rs:334-344`). | Her open/save'de ~1.2–1.5 s (tahmin; sabit tabanın süreç+atlas payı) + kaydedilmemiş buffer tanıları doğru; deney_ui 5.5→~3.6 s, company 5.8→~4 s, alex 2.7→~1.2 s (tahmin). Lower/checker süresi kalır. | Orta; ~2–4 gün; iki yolun aynı JSON'u üretmesi testli; L09 workspace işçisiyle birleştirilmeli. |
| A8 | **Yalnız ölçüm sonrası: Salsa'sız basit memo ya da Salsa prototipi**: dosya başına AST/tanı/sembol tablosu + proje parmak izi; yetmezse ayrı crate'te Salsa 0.29. | Bkz. §5; tek büyük dosyada kazanç yok, çok dosyalıda değişmeyen dosya payı ölçülmedi. | Çok dosyalı projede kaydetme başına tahmin 0.5–2 s (tahmin, ölçülmeli). | Yüksek; 5–8 gün prototip + 15–25+ gün üretim (rapor tahmini). |

## 7. NET karar önerisi ve adım planı

**Karar: Salsa bağımlılığı bu aşamada eklenmez (P2, ölçüm kapısı).** Ölçülen darboğazlar sırasıyla (1) her açma/kaydetmede tekrarlanan `uw check` alt süreci + 6.56 MB atlasın yeniden yüklenmesi (sabit ~1.48 s + lower/checker), (2) `line_col` kaynaklı karesel semanticTokens/sembol konumu hesabı (74 KB'de 15.5 s/0.65 s). Salsa bunların ikisini de doğrudan çözmez; parse zaten 8–29 ms, didChange 0.2–16 ms. Salsa ancak A1–A4 + A7'den sonra, çok dosyalı projelerde kaydetme gecikmesi hâlâ yüksekse ve ölçümle kanıtlanırsa ayrı crate prototipine girer.

**Kademeli yol (mevcut LSP'yi bozmadan; her adım bağımsız test edilir ve geri alınabilir):**
0. **Ön koşul — L09 ile çakışmama:** L09 `lsp.rs`/`lsp/workspace.rs`'ı yoğun değiştiriyor (bu ölçümde değişiyordu). Adım 1–2'ye başlamadan önce L09 birleşmeli ya da değişiklikler yalnız ayrı dosyalarda (`lsp/line_index.rs`, `lsp/semantic.rs`, `uw_core` yardımcı) yapılmalı. L09 bitince bu belgedeki ölçümler tekrarlanmalı.
1. **A1 — Satır dizini (~0.5–1 gün):** `uw_core::error` yanına saf `LineIndex::new(text)` + `line_col(offset)` (başlangıçta satır başları, ikili arama); `lsp/semantic.rs:273-282` ve `lsp.rs` `span_to_lsp` (HEAD 529-532) bunu kullansın; `extract_document_symbols` ve diğer `line_col` çağrıları aynı dizini paylaşsın. **Kabul:** mevcut LSP testleri yeşil; aynı girdi için semantic token/konum çıktıları bayt-özdeş (yeni birim testi); `deney_ui` semanticTokens hedefi <0.5 s, documentSymbol <50 ms (hedef; ölçümle doğrulanır).
2. **A2+A3 — Memo ve erken çıkış (~1–2 gün):** Belge sürümü/içerik özetine bağlı `parse` AST + `Vec<DocSym>` + `LineIndex` memo'su; `didChange` içerik değişmediyse aynı tanıları yayınla; `didSave`/`didOpen`'da proje parmak izi (tüm `.uw` içerik özetleri + `slots.lock` + `uw.toml` + atlas sürümü) aynıysa önceki tanıları kullan. **Kabul:** dosya/lock/atlas değişince check yeniden koşar (negatif test); mevcut 29 LSP testi yeşil. L09'un workspace debounce/parmak izi altyapısı varsa onunla birleştir.
3. **A4 — Çift parse'ı kaldır (~0.5 gün):** `project_checker_problems` hazır AST'leri alsın (`core_build.rs:720-740`); `uw check --json` ve golden çıktıları bayt-özdeş. (Ayrı commit; `core_build.rs` dokunulacaksa önce raporla.)
4. **A7 — Süreç-içi check (~2–4 gün, tahmin):** `check_core` gövdesini kütüphane fonksiyonuna ayır; LSP `Atlas`/`SlotLock`/`settings`'i süreç ömrü boyunca bir kez yüklesin, `check_core_with_buffers` ile açık belge metinlerini kullansın; `uw check --json` CLI yolu değişmeden kalsın. **Kabul:** aynı proje + aynı buffer için süreç-içi çıktı `uw check --json` ile birebir eşdeğer (eşdeğerlik testi: tüm örnek projeler, açık buffer'lı ve kaydedilmiş senaryo); didOpen/didSave'de alt süreç yok; LSP testleri + L09 workspace testleri yeşil.
5. **A8 — Ölçüm sonrası karar:** Adım 1–4 sonrası yeniden ölç (aynı betikler). `deney_ui` kaydetme hâlâ >~1 s ise lower/checker profili çıkar; çok dosyalı projelerde değişmeyen dosya payı ölçülür. Yalnız bu ölçüm Salsa'yı haklı çıkarırsa ayrı crate'te (özellik arkasında) `parse_file`, `doc_symbols`, `check_file`, `project_index` sorgularıyla 5–8 gün (tahmin) prototip; golden eşdeğerliği + Windows + bellek sınırı testleri geçmeden üretime alınmaz. Aksi hâlde Salsa'sız dosya-başına memo yeterlidir.

**Neden rowan/tree-sitter şimdi değil:** Kayıpsız CST `uw fmt` (L07) için anlamlı; LSP hızı için gerekli değil (parse 8–29 ms, asıl sorun line_col + alt süreç). `uw_core` hattına dokunmadan A1–A4 + A7 ile kullanıcının hissedeceği gecikme büyük ölçüde kapanır.

## 8. Açık kalanlar / doğrulanamayanlar

- **Aşama ayrımı:** `uw check` içinde lowering ile checker ayrı ölçülemedi (ayrı CLI yolu yok; `--debug-counters` yalnız ilk parse'ı sayıyor, `Phase::Check` yalnız gated build'de). Tablodaki "kalan" fark çıkarımıdır; ikinci parse'ın ilk parse kadar sürdüğü varsayıldı. Ayrıntılı bölünme için `debug_counters`'a ungated checker ölçümü eklenmeli (ayrı iş).
- **Release farkı ölçülmedi:** Yerelde güncel release ikili yok (self-update ikilisi uw 0.2.0); kural gereği release derleme yapılmadı. Debug ikilide sabit taban 1.48 s; release'te süreç+atlas payı daha düşük olabilir (tahmin, doğrulanamadı).
- **Atlas yükleme payı:** 1.48 s sabit tabanın ne kadarı süreç açılışı, ne kadarı `Atlas::from_path` (6.56 MB JSON), ayrı ölçülmedi.
- **Salsa kazancı:** Çok dosyalı projede değişmeyen dosyaların lower/checker payı ölçülmedi; §5/§6'daki kazançlar tahmindir. Salsa/rowan crate'leri bu oturumda derlenmedi/denenmedi (rapor bulguları aktarıldı).
- **Ortam:** Paralel ajanların derleme yükü ve commit edilmemiş L09 değişiklikleri ölçümleri etkiledi; medyanlar sakin koşudan, aralıklar diğer koşulardandır. Ölçüm ikilisi SHA-256 `9ED6C00B45D97D0D2D5BA14C005B72C40068AADDC389D1B6681373F9F2F8B447`; L09 birleşince ölçüm tekrarlanmalı.
- **Oyunda denenecek bir şey yok:** Bu görev yalnız editör/derleyici içi hız araştırmasıdır; oyun deneyi gerekmez.
