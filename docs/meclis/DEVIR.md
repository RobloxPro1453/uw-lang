# Devir (`2026-12-08`: Wave 0, 1A, 1B, 2A/2B)

Eski DEVIR blokları: `docs/arsiv/devir-2026-12-06.md`. Okuma sırası: bu dosya → `docs/BILGI_DIZINI.md`.

## Nerede ne var
- Depo `origin/main` ve yerel bütünleşik dal `w12/int`: `1c6e1b3` Wave 1B son maddesi (`f.cancel_all()` + ilk `wait` öncesi yeniden başlatma hatası, renk sabiti) ve üstündeki CHANGELOG kaydı. `origin/main` = `39c1606` (İngilizce mesajlı Wave 0, 1A ve devir; İngilizce commit kuralı; `ilerleme.cmd` → `progress.cmd`).
- **Wave 1B:** 11 borcun 11'i kapalı: olay/renk, `--debug`, `menu.camp#x`, atlas-kit kontrolü, atomik+kilitli `uw rename`, ayrıştırıcı kenarları, iç içe `when`, `uw_decomp` elle incelemesi (CodeRabbit yerine).
- **Wave 2B:** `crates/uw_sim/tests/scenarios.rs` (21), `edges.rs` (44), `ops.rs` (9), `crates/uw_core/tests/sim_core.rs` (48; LCG 200 + 224). `try_for_range` üst sınırı her tur yeniden okur, `set_result_string` var. Deney S0 açık.
- **Doğrulama:** `w12/int` üzerinde `cargo build --workspace` ve `cargo test --workspace --no-fail-fast`: **1205 test, 0 hata**. Kit/atlas testleri bu makinede **çalışmadı** (kit yok): “kitsiz doğrulandı”. CodeRabbit CLI yok, kapı elle incelemeyle karşılandı.
- Yerel eski dalgaların yanı sıra `backup/wip-2026-12-08` (`db983f17`): ana çalışma kopyasındaki eski, yarım işlerin tamamı. `ROADMAP.txt` ve `za2` git dışı.

## Önce sahibinin cevabı
- `origin/main` `39c1606`ten `w12/int`e ileri sarma yayın onayı bekliyor. İlk 2 commit zaten uzak geçmişin üstünde; sonrasında force gerekmez.
- **Wave 3 açık onayı:** `ROADMAP.txt` 6. bölüm B0.4–B0.9 (`ty.rs`/`check.rs` → `uw_diag` → `uir.rs`/`regalloc.rs` → B2.1k → B0.9). Sahibi başlama dediyse aşama aşama, her aşama ayrı commit ve tam test.
- **Deney S0 (oyun, 2 dk):** 5 işlem `uw_sim` ile oyunda `display_message` karşılaştırması; risk kayıtlı, yapılmadan Wave 3 başlarsa raporda açık yaz.

## Açık maddeler
- B1.1–B1.4, C5.4, C6, E4 `new … before`, E6, E12, E14; Wave 3–9 büyük ölçüde açık.
- Oyun denemesi bekleyenler: A6, A8, B1.5, B2.8, B3.6, C6.1, E5, E11k; `ui_probe`; E13 (`menu_demo`) E4 `before` bekler.
- D kalanları → amiral gemisi orta-küçük meclisi (sahibiyle; `docs/amiral-gemisi/ON_RAPOR.md`).
- **UW Studio → Tauri (2026-12-10):** egui kabuğu atıldı (arşivde), uygulama `studio/` altında Tauri v2 + React (Monaco/xyflow/dockview); paneller (15 dosya, `panels/<ad>/index.tsx` klasörlerinde): Welcome/Explorer/Editor/Flow/Decompile/Forge/Photo/3B/Console/Problems + Oyna/Çeviri/Atlas/Ekip/Varlıklar — PanelKind 14 (Explorer kenar çubuğunda). Photo tam-ekran tezgâh (Photocraft paritesi + "Photocraft'ta aç" köprüsü, Esc ile koda dön); Forge/Çeviri decompile'siz UW projelerinden de kayıt okur. Arka uç dto/state/platform/commands modüllerinde. Sahibinin mührü ikon + Welcome'da. Belgeler: `docs/bilgi/UW_STUDIO_TEMEL.md` + `MODCU_EKIBI_IHTIYACLARI.md`. Release exe `studio/src-tauri/target/release/uw-studio.exe`.
- **12 şeritli temizlik turu (2026-12-10 bitti):** bütün kod tabanı tarandı, hatalar düzeltildi (+49 test); tam workspace yeşil (tek kırmızı önceden bilinen `kit_identity`). Taşıma listesi T1–T13: `yeniduzen-tasari/09-tasima-plani.md` — T5 (ölü layout/text silindi), T9 (arka uç bölündü), T10 (panel klasörleri) yapıldı; T6/T7/T8/T11/T13 bütünleştirici/sahip turuna kaldı.
- **Studio kullanılabilirlik dalgası (2026-12-10, 9 şerit bitti):** Flow'a seviye/küme/özet + kümeli görünüm/odak/sade detay; Çeviri 1-2-3 akış, Forge 3 bölge; üst menü çubuğu + Explorer'da yeni klasör/dosya (`create_dir`); Oyna ön-kontrol+cwd+güncel log (Steam kapalıyken oyun sessiz kapanır — panel artık söyler); Photo Photocraft-öncelikli ana ekran (exe bu makinede yok; mini editör ikinci sekmede; HWND gömme önerilmiyor); Decompile paneli "Moda genel bakış". Decompile çıktısı: .uw başlıkları + mod.uw manifesti + REPORT/manifest `uw/.decompile/` altında (storage iki düzeni de okur, X5 korundu). Entegrasyon düzeltmeleri: boş decompile kabuğu (0 blok+0 kayıt) mod sayılmaz; `<details>` onToggle currentTarget null çökmesi. Gece roadmap'i ikincil oturumda hazırlanıyor (sahibi onaylayacak); adaylar: T6/T7/T8/T11/T13, `uw build --json`, Çeviri/Forge yazma, BRF/3B, VC X5.
- **Decompile X5+X3c (2026-12-10 bitti):** Native bayt kapısı 31/34 EQUAL; X3c skaler alanlar 7 op tablosunda tamam (12.815 kayıt/27 tablo); rapor `docs/bilgi/decompile-x5-rapor.md`. Kalan: Viking Conquest bayt kapısı, item_kinds 1-bayt boşluk (temsil edilemez), aşamalı yayın. Derleyici %100: ~70+ oturum, ilk blokaj B0.4–B0.6 (ROADMAP B).
- Bilinen hazır hata: `kit_identity` testi bu makinede de kırmızı (temiz `main`'de de; Wave sonrası fixture'lar yeniden mühürlenmemiş — `UW_BLESS=1` + farkı oku).
- Gemini şeridi ana sohbette: G3.5 her an, G4 B0.5 sonrası, G5 Wave 3 sonrası.
- PR [RobloxPro1453/uw-lang#1](https://github.com/RobloxPro1453/uw-lang/pull/1) olduğu gibi; kapatma/birleştirme yalnız sahibiyle.
- `modyapcaz` Qwen denemesi: yeri sahibinden öğrenilecek.

## Kurallar (kısa)
- Tek fren 5 saatlik pencere (~%90); haftalık uyarı durdurmaz. Push ajanın işi, test yeşilken. Commit mesajları İngilizce.
- Worktree'lerin `target`'ı dal birleşince silinir; salt okur ajana worktree açılmaz.
- Dokunma: `examples/alex/*.uw`, `examples/merchant/`, `docs/VISION.md`, `.evrim/config.json`, `Module_system 1.171/`, `crates/uw_lsp/`, `editors/`.
