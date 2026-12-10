# Devir (2026-12-11 gece maratonu sonrası)

Eski DEVIR blokları: `docs/arsiv/devir-2026-12-06.md`. Okuma sırası: bu dosya → `docs/BILGI_DIZINI.md`. Gece bilançosu: `GECE-ROADMAP.md` > SABAH RAPORU.

## Nerede ne var
- Depo: `gemini/buyuk-tur` ≡ `origin/main`, HEAD `79b32c6` üstü gece commit'leri (10 iş commit'i + rapor). Yerel `master` geri (claude-tur worktree'sinde checkout'lu, 7b21b75) — sabah ff ilerletme sahibi işi.
- **Gece maratonu (2026-12-11, tek koşu):** Paket T (hızlı kapı scripti `py/hizli_kapi.ps1`; golden paralelleştirildi 84,8→7,5 sn, `uw_core` 164,5→67,3 sn), Paket W (Wave 3 = B0.4 ilk aşama: `crates/uw_core/src/ty.rs` + `check.rs` iskeleti, 10 test, derleme yoluna BAĞLI DEĞİL), Paket B (`uw build --json` NDJSON, `uw sim` başsız kapı, `uw why` trap açıklayıcı + eski cwd panic düzeltmesi), Paket UX (motion jetonları; Photocraft embed bozuk bulundu → ayrı-pencere + parmak iziyle otomatik tazeleme), Paket X (VC bayt kapısı koşulamaz — VC'de .py yok; item_kinds kökü KNOWLEDGE'da), Paket D/E2/S (CHECKUP uzlaştırması + S0/A6/D8 sayfaları), Paket C (B3.3k did-you-mean testleri).
- **Doğrulama:** tam workspace 1392 passed, 1 failed — tek kırmızı önceden bilinen `kit_identity` (sahibi `UW_BLESS=1` + diff incelemesi bekler). Studio tsc+vite yeşil. Denetim dalgası: uw_check/uw_syntax/uw_diag/uw_easy üretim `expect`'lerinin hepsi korumalı (kanıt rapora).
- Decompile X5+X3c geçti (2026-12-10): Native 31/34 EQUAL; kayıtlar 12.815/27. Rapor `docs/bilgi/decompile-x5-rapor.md`.

## Önce sahibinin cevabı / sabah işleri
- CHECKUP'taki yeni sayfalar: S0 (2 dk), A6 (20 deney), D8 W1–W5; Photocraft 2-dk kontrolü (aç→kaydet→dön→önizleme yenilendi mi?).
- `kit_identity` mühürleme: `UW_BLESS=1 cargo test -p uw_cli --test kit_identity` + diff'i oku (kitsiz bless yasak kuralı sürüyor — kit bu makinede var ama bless sahibi kararı).
- Yerel `master`'ı güncel HEAD'e ff ilerletme (claude-tur worktree kapanınca).
- Kararlar: UX k2 (ölü embed backend komutlarını silmek mi), `.gitignore` wishlist (sahibi), `yeniduzen-tasari/` akıbeti (T13).

## Açık maddeler (gece `k` listesi, ayrıntı GECE-ROADMAP sabah raporunda)
- Tk2 (uw_decomp atlas binary'leri), Tk1b (kit subprocess'li yavaş binary'ler), B1k (kitli done-ok testi), why folder-form faktörü, mtime backend komutu, dockview tokenları.
- Wave 3 B0.5/B0.6 zinciri (sahibi onayı gece için yalnız B0.4'tü); B1.1–B1.4, A6/A8 oyun deneyleri, C6, E14/G9 meclis kapılı.
- VC bayt kapısı (atlasız harness yok), item_kinds boş-token parserı (ayrı, tam X5 kapılı iş).
- Yapısal taşıma kalanı: T6/T7/T8/T11/T13 (`yeniduzen-tasari/09-tasima-plani.md`).

## Kurallar (kısa)
- Tek fren 5 saatlik pencere (~%90) — GECE maratonu sahibi beyanıyla bu koşuda kaldırıldı; kalıcı kural sürer.
- Push ajanın işi, test yeşilken (tek kırmızı `kit_identity` bilinen istisna). Commit mesajları İngilizce.
- Worktree'lerin `target`'ı dal birleşince silinir; salt okur ajana worktree açılmaz.
- Dokunma: `examples/alex/*.uw`, `examples/merchant/`, `docs/VISION.md`, `.evrim/config.json`, `Module_system 1.171/`, `crates/uw_lsp/`, `editors/`.
