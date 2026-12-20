# Devir (2026-12-20: 0.4.0, `uw new` = okunaklı Native, silme ve editör desteğiyle — resmî v1 %57,1 · çekirdek %69,4 · `uw view` %95,3)

Okuma sırası: bu dosya → `docs/BILGI_DIZINI.md`. Ölçüm standardı: `docs/bilgi/ilerleme-yuzdesi.md`.

## Son biten iş (2026-12-20): yazı Module System'e benzemiyor

- `uw new` artık `native_text = 3` yazar: konuşma ağacı (`project/talk.rs`), numarasız harita olayları (`project/moments.rs`), UW adları (`uw_atlas/src/speech.rs`), `fn`/`mission` (`project::kind_said`), `spawn` satırları (`records/form.rs`). Kanonik metin ve `.uw/native.sums` eski adlarla (`script …`) kalır.
- Sürüm 2 projeler değişmeden okunur; yeni kelimeler yalnız `Atlas::speaks()` iken ayrılmıştır.
- 32/32, kitin kendi derlemesiyle karşılaştırıldı. Hâlâ numaralı yazmaç ataması: 4080, `require`: 1014 (kısaltılabilir).
- Konum yazmaçları: arayüzde `pos1.x/.y` + `ui(x).position = pos1` → `ui(x).position = (10, 700)` (612 satır; `write.rs` `placed`/`place_free`, okuyucu `read.rs` `place_at` boş `pos53..59`'u `init_position` ile kurar, `tidy::plain_place`). Bloğun kendi kurduğu konum (`…get_position`, `init_position`, `copy_position`) adlı: `tidy::Reg::Position`, `shape::nicknames`, parametre türü `Native::takes_position` (`kit-meta/easy/ops.json` `params`). Betiklerde ve başka bloğun andığı konumlarda ad yok; ad okunmazsa blok adsız yazılır. Kalan `posN` 3.356. **Sıradaki dil işi:** betiklerde konum adı (çağıranların sonra okuduğu konumları `Registers` hesaplamıyor), sonra `==0/1` ve `require`.
- `examples/merchant/main.uw` ve `docs/.assets/` bu işin değil, commit'leme.

## Şu an durum (2026-12-20: odak derleyici)

- **Studio rafta** (VISION 2026-12-19): `studio/` klasörüne dokunulmaz. Son hâli `a7c4c1df` (5 sayfa, eski editörler
  silindi); kalan hatalar CHECKUP'ta.
- **Yayın:** Studio değişiklikleri GitHub'a gitmez. Sonraki filtreli yayında `studio/` yerelden değil, `origin/main`'deki
  hâlinden alınır (bulut CI o klasörü derliyor). Son yayından beri yerelde kalan Studio commit'leri bu yüzden yayınlanmaz.
- **İlk öncelik (sahibi):** Native'in tamamı okunaklı UW, modcu yerinde değiştirir (VISION 2026-12-19).
- **Akış:** `uw new <mod>` → klasörde Native'in tamamı → Zed/VS Code'da değiştir → `uw build`. N2–N7 bitti (N1'in hız kısmı açık).
  Kod: `uw_core/src/native/` (dil), `uw_decomp/src/records/form.rs` (kayıt biçimi), `uw_cli/src/readable.rs` (yaz, kanıtla,
  oku). `uw.toml` `native_text = 3` (önceki: 2) yeni yazıyı belirtir; eski dökümler eski okuyucuyla derlenir. Ölçü: `uw view --measure`.
- **Sıradaki iş:** sahibinin oyun denemesi (CHECKUP üstü), sonra N8 (eski ön yüzü silme), başka modları bu yazıya çevirme.
  Silinen kayıt listede yer tutar, kullananlar satırıyla söylenir (`project/removed.rs`). Birleşik satırlar: `native/tidy.rs`.
  Editör: `lsp/native_text.rs` + `editors/tree-sitter-uw`. Yayın ağacı artık `python py/yayin.py` ile kurulur (dosya silmeden, yalnız git nesnesi; `origin/main` üstüne
  düz commit, force-push yok). Eski Studio'nun GitHub kopyasına yalnız derlenmesi için 2 satır + `Cargo.lock` uyduruldu. Sürüm 0.4.0 GitHub'da duruyor; **release alınmadı** (sahibi, 2026-12-20).
- Zed eklentisi: `960dcf82`; sahibinin Rebuild denemesi bekliyor.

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
