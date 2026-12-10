# Devir (2026-12-11 devrim dalgaları sonrası)

Eski DEVIR blokları: `docs/arsiv/devir-2026-12-06.md`. Okuma sırası: bu dosya → `docs/BILGI_DIZINI.md`. Ölçüm standardı: `docs/bilgi/ilerleme-yuzdesi.md` (başlık **%32,9**, çekirdek %61,3; ham kutu 43/119).

## Nerede ne var
- Depo: `gemini/buyuk-tur` ≡ `origin/main`. Son güvenli nokta dalga-5 birleşim commit'i (bu yazının commit'i). Yerel `master` geri (claude-tur worktree'sinde) — sabah ff ilerletme sahibi işi.
- **Devrim dalgaları 1–5 (2026-12-11, 75 şerit):** B0.4 iskelet + B0.5 hata modeli (E1–E8/W1–W3) + B0.6 M0/M1 (UIR kaydedici + regalloc planı; M2 minting önkoşulları K1–K4 içeride, minting'in kendisi sonraki dalga) · B1.1 tür verisi (scales/types üretildi) · B1.2 ölçek çıkarımı checker'da (derleme hattına bağlı değil) · B1.4 slots.lock biçim 2 (v1 bayt-aynı) · C2.3 Named görev hedefi · C2.4k eski `while` göçü + hata + AST kaldırma · C4.1 [base] zeminli alanlar + C4.2 verisi · C5.2 şema default'ları (22 alan) · C5.3 kayıt literali + C5.4 iç içe alt kayıt · D5k-c import sırası · D5k-b `on … max N` · D5k-a olay bekleme (kullanıcı + mission + game + scene_prop; key.* açık) · D6 flows.lock uçtan uca (fid kilitten, gen/fingerprint) · E4 `new … before/after` · E6 kanal inişi · E13 menu_demo göçü · F9/F11/F12 düzeltmeleri · G çekirdeği `ms{}` · L5/L6/L7 araçlar (`why`, `tries`, `report`, `llm`, `graph --project`) · C8 Diplomacy dilimi (deny + alliance) · O0.1 kapsama (28 hücre, game ızgarası). Studio: motion, veri-kaybı korumaları, dirty register + kapatma vetosu, Çeviri/Forge yazma geri, BRF görüntüleyici (parser gerçek 386 dosyada doğrulandı; bayrak kuralı düzeltildi).
- **Doğrulama:** workspace kapıları dalga birleşimlerinde yeşil (tek kırmızı bilinen `kit_identity` — sahibi bless bekler). Golden sayısı 111+ vaka.
- Decompile X5/X3c (2026-12-10): Native 31/34 EQUAL; rapor `docs/bilgi/decompile-x5-rapor.md`.

## Önce sahibinin cevabı / sabah işleri
- CHECKUP: S0, A6 (20), D8 W1–W5, **B3.6 B-fnv probu** (`examples/probes/fn_value`, Q tuşu sokakta), Photocraft 2dk kontrolü, BRF'de bir `.brf` açıp görsel deneme (UV yönü kararı görsele bakıyor).
- `kit_identity` mühürleme (sahibi `UW_BLESS=1` + diff; menu_demo çekirdeğe geçtiği için özeti de değişecek).
- Yerel `master` ff ilerletme (claude-tur kapanınca).
- Flagship (tüccarlık modu): dil "yeterli" bulunca 10 şeritli yazım deneyi sahibiyle — compiler tarafı ana hatlarıyla hazır, kalanlar aşağıda.

## Açık maddeler (büyük başlıklar)
- B0.6 M2 minting (K1–K4 içeride, iki-pass kablolama deseni hazır) · B1.2'nin derleme hattına bağlanması (check hâlâ hattın dışında) · B1.5 O1 deneyi · B2.1k/B2.3k/B2.4k kalanları (fn-yerel liste, kind metin listesi) · B3.6 B-fnv sonucu → fn değeri tasarımı.
- C4.1 init'in kayıt-oluşunca yarısı · C4.2 tüketimi (expr `AspectSource` okuması) · C5.2 kalan 181 alanın default'u (kit ifadesi gerekir) · C5.4 handler indirmesi + `new mission_template.x` noktası biçimi · C6.3 UI parser kaldırma (C6.1 oyun deneyi bekler).
- D3k-a/b/c snapshot+kopya+görev-bağı · D4k after-şeker → D1k (company göçüyle) · D5k key.* · D7 `flow_*.rs` + özellik testi.
- E14/G emeklilik (uw_patch çıkarımı → LegacyFolder → silme; migrate_locks kapısı yeşil) · G yazıcıları çekirdek biçime · H kalan op/kanca kanıtları (kapsama altın 0) · I/J/K/M/N/O/P/R durakları.
- Yapısal: T6/T7/T8/T11/T13 (`yeniduzen-tasari/09-tasima-plani.md`); `.gitignore` wishlist (sahibi).

## Kurallar (kısa)
- Commit mesajları İngilizce. Push ajanın işi, test yeşilken (tek kırmızı `kit_identity` bilinen istisna).
- İlerleme yüzdesi yalnız `docs/bilgi/ilerleme-yuzdesi.md` standardıyla; tarihsiz yüzde bayattır.
- Dokunma: `docs/VISION.md`, `.evrim/config.json`, `Module_system 1.171/`, `crates/uw_lsp/`, `editors/`. (Bu dalgada sahip alex/company düzenlemelerini açıkça onayladı.)
