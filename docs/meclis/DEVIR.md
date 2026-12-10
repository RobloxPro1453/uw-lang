# Devir (2026-12-10 devrim dalgaları 6–7 sonrası)

Eski DEVIR blokları: `docs/arsiv/devir-2026-12-06.md`. Okuma sırası: bu dosya → `docs/BILGI_DIZINI.md`. Ölçüm standardı: `docs/bilgi/ilerleme-yuzdesi.md` (başlık **%32,9** yeniden teyit, çekirdek %61,3; ham kutu 43/119 — dalga 6–7 kutu kapatmadı, kanıt derinleştirdi; kanıt-seviyesi yeniden denetimi borcu açık).

## Nerede ne var
- Depo: dalga-6+7 birleşimi bu yazının commit'iyle `origin/main`'e pushlandı (taban `c5f6ce3`). Yerel `master` geri (`.claude/worktrees/claude-tur` işgal ediyor) — sabah ff ilerletme sahibi işi.
- **Dalga 6:** BRF panel lazy-three + dosya-ötesi malzeme çözümü; farewell sınavı (`examples/farewell`); fn-yerel liste (`let l: list[N]`); C5.4 kayıt-içi handler indirmesi; `uw_patch` ilk dilim (Patch tipleri); scale altın kasaları; alex cinema göçü; Diplomacy override betikleri (status/start-war/standing/translate çifti + golden `c8_diplomacy_overrides`); key.* dispatcher beklemeleri (W6-2, dalga-6 sonunda kapandı); B0.6 minting 2. denemesi STOP (kök nedenler W7-1 ile çözüldü).
- **Dalga 7 (50 şerit):** X5 bayt kapısı **32/32** (item_kinds1 sondaki-boşluk; `uw_decomp/src/txt/records_b.rs` `spaced_tokens`); regalloc canlılık tabanlı `need` (sahte E5'ler kalktı); checker `uw build` yolunda (`crates/uw_cli/src/build.rs` `run_core_checker`; company E2'si örnek düzeltmesiyle kapandı); tek hata kataloğu (`uw_diag::CATALOG`, kanonik E030x/W030x; kısa E1–E8 anlamları donuk); HUD keep-alive 49 Native sunumuna erteliyor + `std/ui.uw` `keep_alive`; dotted `new <kind>.<id>`; checker kayıt-handler gövdelerini yürüyor; `uw_patch` 2. dilim (Op/Value kanonik `uw_patch`'ta); `uw sim` 101→128 op; `uw why` +7 KNOWLEDGE tuzağı; `uw graph` script düğümleri (zincir artık kesik değil); `uw experiment` sertleştirme (7 delik); atlas yinelenen diyalog id'leri erişilebilir; uw_easy 2 sessiz veri-kaybı düzeltmesi; syntax bileşik-derinlik sınırı; slots 5 düzeltme; ilk 3 altın coverage hücresi; Studio: BRF önbelleği, dosya-çakışması store katmanı, panel filtre/ihracatları, Photocraft sürüm karşılaştırması (sessiz düşürme düzeltildi, entegratör bağladı).
- **Doğrulama (birleşim kapısı):** uw_core lib 128 + golden 119 vaka yeşil; uw_cli bin 202; determinism/build_json/coverage yeşil; uw_studio 77; src-tauri 43; frontend `tsc` temiz. Tek bilinen kırmızı `kit_identity` (E13 göçü digest bayatlatmış — setup: sakin ağaçta `UW_BLESS=1 cargo test -p uw_cli --test kit_identity`, diff okunarak, sahip kararı).

## Önce sahibinin cevabı / oyun işleri (CHECKUP.md)
- Veda sahnesi oyun maddeleri + BRF görsel/doku-yönü screenshot maddesi CHECKUP'ta eklendi (W7-49).
- Bekleyenler: S0, A6 (20), D8 W1–W5, B3.6 B-fnv probu, Photocraft ayrı-pencere dosya turu, menu_demo görünüm eşitliği, keep-alive +49 guard'ın oyun içi maliyeti (K2, W7-6).
- Flagship (tüccarlık modu): sahibi "yeterli düzeye gelince" 10 şeritli yazım deneyini tetikleyecek — compiler ana hatlarıyla hazır; entegratör her güvenli noktada sahibine haber verir.

## Açık maddeler (büyük başlıklar)
- B0.6 M2 minting 3. deneme (canlılık düzeltmesi + W6-1'in geri alınan patch'i `%TEMP%\w61-mint-reverted.patch` üzerinden; recorder'a mint canlılığı eklemek K1 spec'i W7-1 raporunda) · B1.2 kilit bağlama (`lock_declared_scales` hâlâ çağrılmıyor) · checker'ın `uw check`'e bağlanması.
- C6.3: alex stamina/stealth/headcount göçü (keep-alive hazır; çapraz-feature screen adı sorusu W7-6 K1'de — compiler `finish()` kancası seçenek) · D4k `after` şeker parser dilimi (spec W7-9 raporunda; company göç haritası `examples/company/README.md`'de) · D3k kalanları.
- E14 devamı: `patch_record_entry` çıkarımı (tangle + callback spec'i W6-8 raporunda) · G yazıcıları çekirdek biçime (yapısal lehçe G3/G4 göçü) · editor çakışma paneli bağlantısı (spec W7-19 raporunda) · `uw_core` parse/lowering'de bileşik-derinlik riski (W7-44 K1'e benzer şerit).
- Yapısal: T6/T7/T8/T11/T13 (`yeniduzen-tasari/09-tasima-plani.md`, klasör hâlâ taşınmayı bekliyor); `.gitignore` wishlist (sahibi); CI `ci.yml` ekleme (taslak W7-46 raporunda); kanıt-seviyesi yeniden denetimi (ilerleme başlığı borcu).

## Kurallar (kısa)
- Commit mesajları İngilizce. Push ajanın işi, test yeşilken (tek kırmızı `kit_identity` bilinen istisna).
- İlerleme yüzdesi yalnız `docs/bilgi/ilerleme-yuzdesi.md` standardıyla; tarihsiz yüzde bayattır.
- Dokunma: `docs/VISION.md`, `.evrim/config.json`, `Module_system 1.171/`, `crates/uw_lsp/`.
