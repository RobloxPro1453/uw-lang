# Devir (2026-12-18: dal düzeni `main` + genel denetim — resmî v1 %57,1 · çekirdek %69,4 · `uw view` %95,3)

Okuma sırası: bu dosya → `docs/BILGI_DIZINI.md`. Ölçüm standardı: `docs/bilgi/ilerleme-yuzdesi.md`.

## Şu an durum (2026-12-19: Studio görünüş)

- **Studio görünüş:** Studio tarayıcıda açılıyor: `npm --prefix studio run dev:mock` → `http://localhost:1420/mock.html`
  (`.claude/launch.json` `studio-mock`; gerçek veri için önce `cargo test --manifest-path studio/src-tauri/Cargo.toml --lib
  dump_mock_fixtures -- --ignored`). Eleştiri `docs/bilgi/studio_gorunus/ELESTIRI.md`, kurallar `TASARIM_SISTEMI.md`
  (sahibi: Koyu/Açık sade kurumsal, UWLANG ortaçağ). Yazı ölçeği her yerde; Tablo Editörü örnek panel olarak yeniden düzenlendi.
  **Sıradaki:** diğer paneller aynı kalıba (bankada G08; en kötüler: Karakter Stüdyosu, Ekran Önizleme, Oyun Ayarları,
  Hikâye), Varlıklar/Ekran Önizleme `null` çökmeleri, filtreli yayın + bulut CI.
  **2. tur (aynı gün):** kurgu baştan: `NavSidebar` gezinme + belge kayıt sayfası (`TASARIM_SISTEMI.md` §5). Kalan: ItemForm,
  Genel bakış, Harita, Diyalog, Ekranlar, Oyun ayarları bu kalıba; üst menü çubuğu; `ActivityBar.tsx`/`SideBar.tsx` artık
  kullanılmıyor (silinebilir, komutlar `lib/commands` üzerinden).

## 2026-12-18 denetimi

- **Dal ve yayın:** Yerelde tek ana dal **`main`** (tam iç geçmiş; eski `gemini/buyuk-tur` buna yeniden adlandırıldı, eski `master`
  onun atasıydı, silindi; `main`'e birleşmiş 54 eski ajan/şerit dalı silindi). GitHub `origin/main` **ayrı, filtreli yayın
  geçmişidir** (iç belgeler/ajan klasörleri yok) — yerel `main` ona doğrudan push edilmez (geçmişler ilişkisiz, iç dosyalar
  sızar). Yayın yordamı aynı: taze klon → index-filter → `docs/bilgi/anlam`+`maden`+`ilerleme-yuzdesi.md` geri ekle → tek
  commit → force-push `HEAD:main`. Eski tek-commitlik yerel yayın artığı `backup/eski-yayin-main` etiketinde. `main`'e
  birleşmemiş 155 eski dal (`cv/T-*`, `wip/*`, `port/*`, `backup/*`, bir `worktree-agent-*`) dal listesinden kalktı ama
  kaybolmadı: `refs/arsiv/<eski ad>` altında (`git for-each-ref refs/arsiv`).
- **Disk:** `target/debug` ve `studio/src-tauri/target/debug` (~96 GB derleme önbelleği) silindi; ilk yerel derleme uzun sürer.
  Bayat `target/release/uw.exe` silindi (release yalnız bulutta).
- **Bu turda düzelenler:** (1) Menü `mesh_name` yuvasına `mesh_` öneki yazılıyordu → oyunda `get_object failed for mesh:
  mesh_pic_camp` (sahibinin Harita Editörü denemesi); `lower/items.rs` kaynak adını yazıyor, golden `menu_flags` yeşil;
  alex `map_locations.uw` arka planı `on enter { game.background_mesh = … }` ile kuruyor. (2) Studio'da silme artık Geri
  Dönüşüm Kutusu'na (`trash` crate, yalnız Windows; kutu reddederse hiçbir şey silinmez), test yeşil. Oyunda tekrar: CHECKUP üstü.
- **Denetimde kapananlar:** A6.0, C6.2, C6.3, D1k, L5 (kodla doğrulandı); B0.4, B0.6, D4k, L4 kısmi notlu. Studio `unwrap()`'ları
  hepsi testte (iş yok). README ölçüleri zaten güncel (%57,1 / %95,4).
- **Ertelenen küçük işler (sıradaki turda):** C1.1k (importsuz `features/` → hata; ön koşul tamam: alex ve company artık
  import ediyor; ama eski fikstürleri ve `core_build` "no import" testini kırar, birlikte göç), D4k rapor satırı, E5 deneyi
  (`s68+`/`pos64+`), L4 VS Code LSP istemcisi, `uw coverage` yeniden ölçümü (bulutta).
- **Sıradaki:** (1) Sahibinin oyun turu (A6 deneyleri, A8 saha hataları; altın hücre hâlâ 3) — v1'in asıl darboğazı;
  (2) yukarıdaki ertelenen küçükler; (3) G eski ön yüz emekliliği; (4) J `assets/`; (5) M; (6) amiral gemisi `examples/merchant`.

Eski bölümler (2026-12-11 → 2026-12-16 durumları, Tur 2–25 kayıtları, öncelik sırası): `docs/arsiv/devir-2026-12-16.md`.
