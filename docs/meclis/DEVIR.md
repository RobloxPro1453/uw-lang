# Devir (2026-12-10 devrim dalgaları 6–9 sonrası)

Eski DEVIR blokları: `docs/arsiv/devir-2026-12-06.md`. Okuma sırası: bu dosya → `docs/BILGI_DIZINI.md`. Ölçüm standardı: `docs/bilgi/ilerleme-yuzdesi.md` (başlık **%34,6** W8-7 yeniden denetimiyle, çekirdek %64,1, aralık %30,4–%38,7; ham kutu 43/119 değişmedi — artış kanıt derinliği).

## Nerede ne var
- Depo: dalga-8 birleşimi bu yazının commit'iyle `origin/main`'e pushlandı (taban `2686219`). Yerel `master` hâlâ başka worktree'de eski commit'te — ff ilerletme sahibi işi; push `HEAD:main` ile yapılıyor.
- **Dalga 6:** BRF lazy-three + dosya-ötesi malzeme; farewell sınavı; fn-yerel liste; C5.4 handler indirmesi; `uw_patch` ilk dilim; scale altınları; alex cinema göçü; Diplomacy override betikleri; key.* beklemeleri.
- **Dalga 7 (50 şerit):** X5 bayt kapısı 32/32; regalloc canlılık; checker `uw build`'de; tek hata kataloğu (E030x); HUD keep-alive 49 Native sunumu; `uw sim` 128 op; ilk 3 altın hücre; sertleştirme turu (slots/atlas/syntax/experiment/uw_easy).
- **Dalga 8 (41 şerit):** B0.6 minting 3. deneme TUTTU (0 OK→ERRORS; 27 altın bless'lendi — 26 sayı-only + text_temp_calls ekstra kopya); UIR mint olayları (tüketim W8-1 ile canlı ama diagnostic-only); D4k `after` şekeri uçtan uca (AST+parser guard+E-M1-07 sert hataları, checker/flow-plan, desugar: gizli akış + cancel-first, `finish()` drain) ve company göçü (`var NAME: flow` ×11, cancel→handle); alex HUD göçü (stamina/stealth/headcount `screen`+keep-alive; çapraz-feature screen adı YOK kanıtlı); editor çakışma paneli canlı; `uw check` checker + scale kilidi build'de; sim NDJSON alanları + Seed kanalı; graph koşul kenarları + stub bir-adım; build --json 9 sözleşme testi; kanıt yeniden denetimi (%32,9→%34,6); CI `ci.yml`; kit bless filtresi (`UW_BLESS_PROJECTS`); atlas tablo faseti; BRF hızlı tarama (bağlandı, full-parse fallback'li) + origin cache; E14 kısmi (döngü kanıtlı engel, `uw_record_patch` crate kararı açık).
- **Dalga 9 (32 şerit):** L1 kervan probu OLUMLU (`examples/probes/party_ai`, golden `party_ai_probe`; runtime spawn reg0 boşluğu = SINAVLAR B3, workaround tanımlı-parti kaydı) · D3k-b `max N>1` kopyalar + D3k-c görev-bağı (`$uw_in_mission`, stale-1 iptali; max-1 altınları bayt-aynı, stage-3 guard sarmalı 11 vaka bless'lendi) · legacy checker dönüştürücüsü faz-0 (`legacy_conv.rs` 55/55, E2-only, skipped sayacı JSON'da) · uw_core parse derinlik koruması (lane7 varsayılan stack'te geçiyor) · spawn_records bütünlük doğrulaması · mint-death kesin canlılık tüketimi · gate atomikliği (checker+scale kilidi lowering içinde, hata kilit yazmıyor) · E14 `uw_record_patch` crate'i · sim parti/görev op'ları (148) + Seed NDJSON · J-lite `assets/` tarama + build kopyalama · K-lite std `list.uw`/`text.uw` + ui bileşenleri (`table_row`/`checkbox`/`slider_at`) · BRF hızlı tarama gerçek 386 dosyada eşit + summary doku DTO · flow diyalog-koşul kenarları + `via_condition`. Doğrulama: uw_core tam koşu yeşil (lane7 dahil), uw_cli bin 248, src-tauri 53, `tsc` temiz; tek kırmızı `kit_identity`.
- **Doğrulama (birleşim kapısı):** uw_core lib 142 + tüm test binary'leri yeşil (tek istisna bilinen `lane7_regressions` default-stack taşması — taban `2686219`'da da aynı, 16MiB'de 7/7 yeşil; pre-existing), golden 119+ vaka yeşil (bless sonrası), uw_cli bin 217, determinism/build_json/structured/coverage/check/words/docs_map/sim_cmd yeşil, uw_studio 84+ (brf testleri dahil tam koşuda yeşil), uw_sim/uw_check/uw_syntax/uw_decomp/uw_easy/uw_atlas/uw_diag/uw_patch/uw_lower/uw_emit yeşil, src-tauri 52, frontend `tsc`+build yeşil. Tek bilinen kırmızı `kit_identity` (E13 digest bayatı; bless filtresi hazır, bless sahibi kararı).

## Önce sahibinin cevabı / oyun işleri (CHECKUP.md)
- Veda sahnesi (5 madde) + BRF görsel/doku-yönü screenshot + B3.6 B-fnv + S0/A6/D8 + Photocraft turu + menu_demo görünüm eşitliği — hepsi CHECKUP'ta.
- `kit_identity` bless: `UW_BLESS=1` + `UW_BLESS_PROJECTS=menu_demo` (PowerShell `$env:` ile) — alex farkı ayrıca okunmalı; test alex yüzünden yine düşer, "blessed" satırlarını oku.
- Flagship denetimi (W8-38): **ALMOST** — dikey dilim için evet, tam şartname için hayır. Önerilen sıra L1 kervan probu (UW ile gönderilen yoldaş partisi yürüyor mu?) → farewell/diyalog CHECKUP → L2–L5 paralel; deney tetikleme sahibi kararı.
- text_color alfa kararı (O1 opak yeterli / O2 açık alfa), `.gitignore` wishlist, `yeniduzen-tasari/` kaderi, yerel `master` ff.

## Açık maddeler (büyük başlıklar)
- D3k-b (`max N>1` kopyalar: per-copy store tasarımı spec'i W8-19'da) · D3k-c görev-bağı (`flow.rs`+`time.rs` spec'i hazır) · D4k kalanları (load-cancel D4k-c, per-flow rapor satırı) · motor-nesnesi wait'leri (`for a in agent` + wait).
- B0.6 mint-death tüketimi (UIR Mint olayları hazır, regalloc tüketimi spec'li) · checker mirror Diagnostic dönüşümü (spec W8-29'da 7 adım) · `lock_declared_scales` atomikliği (gate'in `lower_project`'e taşınması K1 W8-16'da).
- Legacy checker dönüştürücüsü (tasarım W8-40'ta: `uw_cli` modülü, ~1,5 şerit, getiri E2-only) · E14 kalan adım (yeni `uw_record_patch` crate kararı) · G yapısal lehçe (attempt/for aileleri hâlâ eski dil; çift-okuyucu şekerleri yok).
- `uw_core` parse bileşik-derinlik koruması (lane7 default-stack taşması — W8-10'un uw_syntax karşılığı uw_core'da yok) · spawn_records kısmi-literal bütünlük doğrulaması (W8-21 bug'ı: kırpılmış tuple sessizce geçiyor).
- Amiral gemisi hazırlık şeritleri L1–L5 (W8-38 raporu) · CI faz-2 kit koşumu kararı.

## Kurallar (kıra)
- Commit mesajları İngilizce. Push ajanın işi, test yeşilken (bilinen istisnalar: `kit_identity`, lane7 default-stack).
- İlerleme yüzdesi yalnız `docs/bilgi/ilerleme-yuzdesi.md` standardıyla; tarihsiz yüzde bayattır.
- Dokunma: `docs/VISION.md`, `.evrim/config.json`, `Module_system 1.171/`, `crates/uw_lsp/`.
