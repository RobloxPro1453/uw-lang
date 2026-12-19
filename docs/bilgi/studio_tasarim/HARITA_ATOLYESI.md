# Harita Atölyesi tasarımı (S14 — Thorgrim paritesi)

> **Görev:** S14 [T] P0 — tasarım/öneri belgesi (ONAY). **Bu belge kod yazmaz, yapım görevi değildir.** Kod değişmedi, commit yok.
> **Tarih:** 2026-12-19 · **Kaynak denetim:** `docs/bilgi/studio_denetim/harita.md` (S2) + `genel_yapi.md`; mevcut kod salt okunur incelendi.
> **Kapsam:** parti seç/taşı/döndür/ikon/ad; yükseklik fırçası (boyut, hassasiyet, yükselt, alçalt, düzle); doku boyama; statik su; tel kafes; kasabaları gizle; mini harita; geri al/yinele; `map.txt` güvenli yazım (yedek, atomik, byte-byte roundtrip); prosedürel harita üretimi (mapgen4, FastNoiseLite / noise-rs).
> **Kanıt etiketleri:** `[KOD]` bu oturumda okunan depo kodu (dosya:satır); `[KİT]` `Module_system 1.171/` kaynağı (salt okuma); `[DENETİM]` S2 denetim belgesi; `[RAPOR]` `docs/acikkaynakarastirma/repolar/*` incelemesi; `[WEB]` denetimdeki Wayback/canlı URL; `[DOĞRULANAMADI]` bu oturumda kanıtlanamayan iddia.
> **Lisans sınırı:** TME kapalı/eski, cartographer lisanssız → yalnız özellik/iş akışı/kısayol/yerleşim referansı; kod kopyalanmaz. MIT/Apache kaynaklar (mapgen4, fastnoise-lite, noise-rs, symbios-ground) atıf kurallarıyla kullanılabilir (§4.15.5).

---

## 0. Kısa hüküm

- **Studio bugün bir arazi (terrain) editörü değildir.** `map.txt` yalnız okunur: 2B hillshade PNG'si ve 3B renkli mesh üretilir `[KOD] studio/src-tauri/src/map_terrain.rs:138-363,368-535`; derleyici proje `map.txt`'sini doğrular/kopyalar, asla yazmaz `[KOD] crates/uw_cli/src/core_build_map_preset.rs:3-5,273-293,330-339`. Studio'da veya UW'de `map.txt` yazan kod yolu yoktur.
- **Studio bugün bir yerleşim/bölge/rota aracıdır:** 2B'de proje partisi sürükleme (taslak → "Kaydet"), Native'i "Projede Ez" ile `override party` üretme, yeni `new party` ekleme/silme, 4 sekmeli yerleşim denetçisi, poligon/daire/rotalar, `.uw-studio/map_zones.json` ve saf UW (`import std.geo`) dışa aktarımı `[KOD] studio/src/panels/map/index.tsx:46,1393-1435,1503-1606,1633-1729`; `[DENETİM] harita.md:10,89-95`.
- **Ölçülen maddeler (S2):** parti seç **Var**; taşı **2B'de var, 3B'de yok**; döndür **Yok**; ikon **Yarım** (alan yazılır, haritadaki iğne değişmez); ad **Var**; yükseklik fırçası boyut/hassasiyet **Yok**; yükselt/alçalt **Yok**; doku boyama **Yok**; karışım **Yok**; tel kafes **Yarım** (yalnız 3B anahtar); kasabaları gizle **Var** (katman gözü); geri al **Yok**; mini harita **Yok**; statik su **Yok** `[DENETİM] harita.md:11,103-138`.
- **Hedef:** aynı belgeyi 2B ve 3B'de düzenleyen **Harita Atölyesi**: kayıpsız `map.txt` oturumu + tam katılımlı araç seti (TME'nin Height/Terrain/Fill/Smooth/Selection + S16'da P0 çekirdek, Vertex/Face/OBJ gibi ileri seviye P1) + her adımda geri al + yedekli/atomik/TOCTOU korumalı kayıt + S17'de prosedürel üretici.
- **Üç yapım dalgası:** **S15** parti araçları (döndürme, 3B taşıma, ikonun görünür olması, ad, "Ez ve Düzenle", güvenli parti yazımı); **S16** `map.txt` kayıpsız oku/yaz + güvenli kaydetme + geri al + yükseklik/doku/doldur/yumuşat fırçaları + statik su + 2B tel kafes + mini harita; **S17** prosedürel üretici. Ek TME özellikleri P1/P2'ye ayrılır (§5.3) — hiçbiri sessizce atlanmaz.
- **S2 raporuna üç düzeltme/keskinleştirme:** (1) Önerilen `T` kısayolu hem "Doku Boya" hem "kasaba gizle" için kullanılmış (`harita.md:264,287`) → bu belgede `T`=Doku Boya, kasaba gizle=`Y`. (2) `direction` birimi: kit kaynağı **derece** der `[KİT] Module_system 1.171/module_parties.py:25`, kit bunu `parties.txt`'e yazarken radyana çevirir `[KİT] .../process_parties.py:53-56`; UI **derece** göstermeli, radyan yazmamalı. (3) WSE2 varyantlı ham yüz değeri (`terrain + 256*variant`) ve kit dışı kod `15` (deep water) bizim derleyicinin `validate_map_text` süzgecinden geçmez `[KOD] crates/uw_cli/src/core_build_map_preset.rs:45-55,206-215` → yazıcı bunları varsayılan olarak üretmez; dosyada varsa dokunulmayan yüzlerde ham korunur, kullanıcı açıkça isterse uyarıyla yazılır (`[DOĞRULANAMADI]` oyun/WSE2 davranışı).

---

## 1. Kaynaklar, kanıt yöntemi, doğrulanamayanlar

**Bu oturumda okunan yerel kaynaklar (salt okuma):**
- Denetim: `docs/bilgi/studio_denetim/harita.md` (S2, TME/cartographer/Bloodpass karşılaştırması, §6 güvenlik sözleşmesi, §7 tasarım önerisi), `docs/bilgi/studio_denetim/genel_yapi.md` (panel envanteri, kabuk, palet/kısayol, global geri al eksikliği #22).
- Mevcut kod: `studio/src/panels/map/index.tsx` (2.434 satır), `MapTerrain3D.tsx` (578), `MapLayersPanel.tsx` (1.055), `PartyInspectorCard.tsx` (1.347) — toplam **5.414 satır** (ölçüm: `wc -l studio/src/panels/map/*.tsx`); `studio/src-tauri/src/map_terrain.rs` (630), `map_zones.rs` (1.953), `platform.rs`, `table_records.rs`, `lib.rs`; `studio/src/api.ts`; `crates/uw_cli/src/core_build_map_preset.rs`; `crates/uw_cli/tests/docs_map.rs`; `crates/uw_decomp/src/txt/records_b.rs`, `records.rs`; `kit-meta/records/parties.toml`; kit dosyaları `module_parties.py`, `process_parties.py`.
- Bilgi/araştırma: `docs/bilgi/harita.md`; `docs/acikkaynakarastirma/repolar/{mapgen4,fastnoiselite,noise-rs,cartographer,symbios-ground}.md`; `docs/acikkaynakarastirma/notlar/03-map.md`; `docs/acikkaynakarastirma/ozet_studio_varlik.md` §7/c).

**TME/cartographer birincil kaynakları (denetimden; oturumda yeniden çekilmedi):** TME resmî yardım sayfaları Wayback kopyaları (Basics 2011-10-01, Editing Modes 2009-07-14, Features 2009-07-14, Hotkeys 2013-08-01, Settings 2009-07-14); TaleWorlds forumu 2016-04-03 Wayback kopyası (canlı sayfa otomatik GET'e 403); Nexus Mods TME 0.9.0 ve Bloodpass sayfaları canlı okundu `[DENETİM] harita.md:19-34`. Ayrıntılı URL'ler aynı tabloda K1–K12'dir.

**Doğrulanamayanlar (bu belgede "kesin" sayılmaz):**
1. TME ikilisi indirilip çalıştırılmadı; davranışları resmî yardım/sürüm notlarına dayanır. Statik su kısayolu kaynaklarda F3/F4 çelişir (K5 vs K6 yorumu; denetimde K5 baskın kabul edildi) `[DENETİM] harita.md:34(d)`.
2. `map.txt` ikinci alanının anlamı ve Native'de hep 0 olması; WSE2 `terrain + 256*variant` bitlerinin oyunda bizim tarafımızdan görülmesi; kit dışı kod `15` (deep_water) `[RAPOR] cartographer.md:21`; `[DENETİM] harita.md:191,199` → **oyun CHECKUP'ı ister**.
3. TME `ForestWarning >4990 orman karo` eşiği TME'nin **karo** sayımıdır; bizim `map.txt` **üçgen** ağıdır (Native 20.791 köşe / 41.387 yüz `[DENETİM] harita.md:198`) → eşik birebir taşınamaz; Warband'da bizim için doğrulanmadı.
4. "Bir kenara >2 yüz oyunu çökertir" TME notudur (K3/K7); bizim haritamızda oyunla doğrulanmadı → doğrulayıcı yalnız **uyarı** verir, CHECKUP'a yazılır.
5. Sahibinin gönderdiği iki ekran (parti seçim modu, yükseklik modu) S2 oturumunun bağlamında yoktu; bu belge de onları görmedi → yerleşim mevcut Studio dili + S2 krokisine dayanır.
6. `tableSaveRecordFields`'in bir alanı **silme**yi destekleyip desteklemediği bu oturumda kod okumadan doğrulanmadı → S15'te `direction`'ı temizleme istenirse önce sınanır; desteklenmiyorsa "0 yaz" yeterlidir (kit yoklukta `0.0` radyan yazar `[KİT] process_parties.py:53-56`).
7. `direction`'ın `.uw` kayıt katmanından kit Python'una hangi ölçekle düştüğü: şema `number_milli` der `[KOD] kit-meta/records/parties.toml:134-138`, kit yorumu **derece** der `[KİT] module_parties.py:25`; decompiler derece yazıp okur `[KOD] crates/uw_decomp/src/txt/records_b.rs:882-894`. S15'te `direction = 90` içeren küçük bir kayıt derlenip kit çıktısı denetlenmeli (birim testi).

---

## 2. Bugünkü durum

### 2.1 Özellik matrisi (S14 kapsamı + dayanak)

| # | Özellik | TME / olgun araç | Bugün | Kanıt (dosya:satır) | S14 kararı / hedef |
|---|---|---|---|---|---|
| 1 | Parti seçme | TME sol tık; cartographer sağ tık [DENETİM K3,K10] | **Var** | `index.tsx:1393-1435`; `MapTerrain3D.tsx:266-283`; `MapLayersPanel.tsx:444-515` | Korunur; 2B/3B ve katman listesi aynı seçimi paylaşır. |
| 2 | Parti taşıma | TME sürükle/sağ tık; cartographer `G` | **Yarım:** yalnız 2B, yalnız proje partisi, taslak→Kaydet; 3B'de taşıma yok; Native önce "Projede Ez" | `index.tsx:1393-1415,1462-1465,1523-1528`; `MapTerrain3D.tsx:266-283` (yalnız seçim); `MapLayersPanel.tsx:810-848` | **S15:** 2B korunur + 3B zemine oturtmalı sürükleme + `G` + yakalama (snap). |
| 3 | Parti döndürme | TME 0.8.5 ikon döndürme; cartographer `R` | **Yok:** şemada `direction` var, Studio hiç okumaz/yazmaz | `kit-meta/records/parties.toml:134-138`; `rg direction studio/src/panels/map` → yalnız yorumdaki "directional" | **S15:** derece UI, `[`/`]`, tutamaç, 3B ok; `new`/`override` yazımına `direction`. |
| 4 | İkon değiştirme | TME `+/-`; Bloodpass ikon türü | **Yarım:** `icon` alanı yazılır/özel `new map_icon` üretilir; haritadaki iğne türden bağımsız nokta/koni/silindir | `PartyInspectorCard.tsx:428-430,480-517,804-911`; `index.tsx:1100-1104`; `MapTerrain3D.tsx:378-435`; `map_zones.rs:1303-1350` | **S15:** ikon değişince iğne sınıfı/glyph ve adı anında değişir; özel ikonda belirgin işaret; gerçek BRF mesh görünümü P1. |
| 5 | Ad değiştirme | TME `Enter`; cartographer `parties` | **Var:** Genel sekmesi `name` yazar | `PartyInspectorCard.tsx:422-424,730-741`; `map_zones.rs:990-1009` | **S15:** `Enter`/çift tık ile hızlı adlandırma; aynı kanonik kayıt yolu; Native'de "Ez" onayı. |
| 6 | Yükseklik fırçası (boyut, hassasiyet) | TME `+/-` boyut (30 boy), `Shift+/-` hassasiyet | **Yok:** "Yükseklik" sürgüsü yalnız 3B görüntü abartması (`scale.y`), veri değil | `MapTerrain3D.tsx:77,351-359,533-547`; `map_terrain.rs:138-363` salt okuma | **S16:** fırça halkası, boyut/hassasiyet sürgüsü + kısayollar, düşüş çekirdeği. |
| 7 | Arazi yükselt/alçalt/düzle | TME Height (standart, dikey sürükle, yatay kaydır) + seviye tavanı | **Yok:** hiçbir arazi verisi değişmez | `map_terrain.rs:368-535` salt okuma; `core_build_map_preset.rs:3-5` | **S16:** Yükselt, Alçalt (Shift), Düzle; P1: dikey sürükle, yatay kaydır, otomatik kıyı. |
| 8 | Doku boyama | TME Terrain + Fill + otomatik dokulama; Bloodpass kara/su | **Yok:** 2B/3B renkler sabit `biome_rgb`; yüz türü `& 0x0F` ile maskelenir | `map_terrain.rs:84-131,224-225,455-456`; `index.tsx:1078-1104` | **S16:** Boya (fırça), Doldur (BFS), 13 kit türü + 1–9 hızlı palet; WSE2 varyantı açık isteğe bağlı; orman sayacı. |
| 9 | Statik su | TME yalnız kara/su/ikisi + statik su | **Yok:** su yalnız renk/z=0 görüntüsü; editör kilidi yok | `map_terrain.rs:84-90,249-251,508-510` | **S16:** `Statik su` kilidi + `Su kapsamı (F3)`; varsayılan güvenli: kilit açık, yalnız kara. |
| 10 | Tel kafes | TME `W` + vertex/face; Bloodpass gizle-göster | **Yarım:** yalnız 3B `MeshBasicMaterial.wireframe` anahtarı; 2B'de ağ yok | `MapTerrain3D.tsx:78,193-197,548-556` | **S16:** 3B korunur; 2B üçgen kenar ağı `W` ile aynı anahtar; seçili yüz/köşe vurgusu. |
| 11 | Kasabaları gizle | TME `T`; Bloodpass gizle | **Var:** Native Şehir/Kale/Köy/Sistem + proje partileri + bölgeler katman gözüyle gizlenir | `index.tsx:266-271,320-330`; `MapLayersPanel.tsx:639-643,687,705` | **S16:** korunur + hızlı `Y` (tüm yerleşim iğneleri/etiketleri; arazi kalır). |
| 12 | Mini harita | TME 0.7.5: 4 boy, 2 mod, `Space`, +/- | **Yok:** yalnız ekrana sığdır + yakınlaştırma düğmeleri | `index.tsx:753-784,2044-2107` | **S16:** sağ üst katlanabilir mini harita; 4 boy (küçük/büyük/tam ekran/kapalı), dokulu/dokusuz, tıkla-git. |
| 13 | Geri al / yinele | TME `Ctrl-Z`/`Ctrl-Shift-Z`, `MaxUndos=10` (~1 MB/adım) | **Yok:** taslaklar yalnız state'te; kaydetmeden çıkışta onay var | `index.tsx:460-469,640-649,1704-1709`; `rg undo/redo/history studio/src/panels/map` boş | **S16:** belge geneli tek Geçmiş (arazi + parti/ikon/ad + bölge); fırça darbesi = 1 adım; seyrek delta, 128 adım/128 MB sınırı. |
| 14 | `map.txt` güvenli yazım | cartographer `.OLD-…` yedeği + `F5`; TME doğrudan yerinde yazar (0.8.2'ye kadar `parties.txt` bozma hatası) | **Yok (yazıcı yok):** okuyucu gevşek (sessiz `0.0`, bozuk yüz atma, `& 0x0F`, ikinci alan atma, su z'sini görüntüde 0'lama); CLI yalnız kopyalar/tek düğüm yazar | `map_terrain.rs:162-165,219-241,224-225,394-397,450-472,455-456,508-510`; `core_build_map_preset.rs:3-5,258-292,326-339` | **S16:** §4.13 sözleşmesi: satır/token korumalı kayıpsız model, katı ayrıştırıcı, proje kökü hedefi, SHA-256 TOCTOU, `.uw-studio/backups` yedeği, atomik yazma, özet/doğrulama diyaloğu, roundtrip + kesinti testleri. |
| 15 | Prosedürel harita üretimi | TME'de yok (heightmap BMP içe alma var); mapgen4/FastNoiseLite/Noise-rs fikir/kod | **Yok:** yalnız boş taban için tek düğümlü ön ayar | `core_build_map_preset.rs:57-60,125,258-292`; `notlar/03-map.md:13-20,58` | **S17:** seed'li ızgara üretimi (noise + erozyon fikirleri + mapgen4 kısıt/yağış/akış/biyom fikirleri) → düzenlenebilir taslak → aynı güvenli yazıcı. |
| 16 | Karışım (blending) | TME `F4`; cartographer `Tab` | **Yok** (düz tepe rengi) | `MapTerrain3D.tsx:193-197` | **P1 (S16 sonrası öneri):** gerçek 14 doku/karışım shader'ı; P0'da sabit palet + doku renkleri. |
| 17 | 3B doku/ışık/BRF ikon | TME `Alt+sağ` güneş, `P`, BRF ikon | **Yok:** sabit kuzeybatı ışığı, düz renk | `map_terrain.rs:209-212`; `MapTerrain3D.tsx:378-435` | **P1:** ayarlanabilir güneş, karışım, gerçek `map_icon` mesh/sprites. |

### 2.2 Mevcut komutlar ve yazma yolları (S15/S16'nın dokunacağı yüzey)

`studio/src-tauri/src/lib.rs:52-114` içindeki 61 komuttan harita ile ilgili olanlar `[KOD]`:
- `read_map_terrain`, `read_map_terrain_mesh` (`lib.rs:101-102`; `map_terrain.rs:537-567`): `find_map_txt` sırası önce çalışma klasörü `map.txt` → `build/map.txt` → `Modules/Native/map.txt` → kardeş `Native` → sabit Steam/GOG yolları + `libraryfolders.vdf` (`map_terrain.rs:17-82`). DTO'da `source_path` döner (`dto.rs:398,481`; `api.ts:772,871`) ama panel bunu göstermez `[DENETİM] harita.md:193`.
- `map_zones_load/save/export_uw`, `map_sync_main_imports`, `map_upsert_party_uw`, `map_delete_party_uw`, `map_scaffold_location_asset` (`lib.rs:103-109`; `map_zones.rs:634-666,970-1217,1298-1660`). CLI tarafında `table_save_record_fields` (`api.ts:437`; `table_records.rs:1322-1403`) parti ad/krallık/ikon/koordinat yazımında kullanılan **en güvenli** yol: aday yeniden ayrıştırılır, TOCTOU için kaynak yeniden okunup karşılaştırılır (`table_records.rs:1390-1401`), sonra atomik yazılır (`:1402`).
- Atomik yazma kalıbı mevcut: `platform::write_file_atomically` (`platform.rs:198-235`) aynı klasörde `create_new` geçici dosya, `write_all`, `sync_all`, `rename`; hata olursa geçici silinir. **S16 yazıcısı bu kalıbı yeniden kullanır.**

### 2.3 Bugünkü yazma yollarında veri kaybı/bozulma riskleri (S15/S16'da kapatılacak)

| Risk | Kanıt | Bugünkü sonuç |
|---|---|---|
| Gevşek `map.txt` okuyucu | `map_terrain.rs:162-165,219-241,224-225,394-397,450-472,455-456,508-510` | Sessiz `0.0`, atlanan yüz, yüz 2. alanı ve WSE2 üst bitleri kaybı, çokgenlerin ilk 3 indekse kırpılması, su z'sinin görüntüde 0'lanması. **Yazıcıda kullanılamaz.** |
| `source_path` gizli, hedef proje dışı olabilir | `map_terrain.rs:17-82`; `platform.rs:133-172` yalnız kit klasörünü engeller | Kullanıcı Native/Steam/GOG `map.txt`'sini gördüğünü bilmez; naif yazıcı oyun kurulumunu bozabilir. |
| Studio yazımlarında yedek/geri yükleme yok | `map_zones.rs:325-335,445-484,970-1100,1104-1178,1298-1648`; `index.tsx:1523-1548,1583` | Eski sürüme dönüş yalnız kullanıcının Git'ine bağlı. |
| TOCTOU koruması yalnız `table_save_record_fields`'ta | `table_records.rs:1390-1401`; `map_upsert/delete/scaffold` ve `map_zones_save` okur-sonra-yazar (`map_zones.rs:1027-1032,1104-1178,325-334`) | Dış düzenleyici (VS Code/başka panel) aynı anda yazarsa son yazan diğerini ezer. |
| Bozuk `map_zones.json` ezilebilir, `version` denetlenmez | `map_zones.rs:312-335`; `index.tsx:444-455` | Yükleme hata verince `zones=[]` kalır; yeni kayıt bozuk dosyayı ezer. |
| Panel açılışı `main.uw`'yu kendiliğinden değiştirir; hatalar yutulur | `index.tsx:419-427` (`catch(() => {})`); `map_zones.rs:476,1092,1639` (`let _ =`) | Yalnız bakmak için açılan projede beklenmeyen dosya değişikliği; import hatası sessiz. |
| Silme tüm dosyada üçlü boş satırları sadeleştirir | `map_zones.rs:1165-1168` | İlgisiz kullanıcı biçimlendirmesi değişir. |
| Çoklu dosya kaydında kısmi başarı | `index.tsx:1515-1548`; `map_zones.rs:470-476` | Partiler yazılıp bölgeler yazılamayabilir; kullanıcı hangi dosyanın yazıldığını satır satır okur. |

---

## 3. Ölçü: TME ve diğer araçlar — alınanlar ve bilinçli farklar

### 3.1 TME'nin yedi düzenleme modu `[DENETİM] harita.md:40-50` `[WEB] K3`

| Mod | Yapar | Bizde karşılığı |
|---|---|---|
| **Height** | Yükselt/alçalt; 3 tip: standart tıkla-sürükle (Shift=alçalt), dikey sürükle seviye, yatay sürükle kaydırma; su kapsamı (yalnız kara/su/ikisi); seviye tavanı (F5 mod, F6/F7 değer); fırça boyutu `+/-`, hassasiyet `Shift+ +/-`; statik su açıkken su oynamaz | **S16 P0:** boyut, hassasiyet, yükselt, alçalt, düzle, yumuşat (Smooth ayrı mod), seviye tavanı, statik su, su kapsamı. **P1:** dikey sürükle, yatay kaydır. |
| **Smooth** | Tıklayıp tutarak civar yükseklikleri ortalamaya yaklaştır | **S16 P0:** `S` aracı (aynı fırça altyapısı). |
| **Terrain (doku boyama)** | 1–9 veya listeden tür seçip boya; orman karoları ağaç; ~5000 orman karosu uyarısı; nehir yönü tek eksene hizalı | **S16 P0:** fırça boyama, 1–9 + açılır liste, orman yüzü sayacı/uyarı (eşik bizde bilgi amaçlı; `[DOĞRULANAMADI]`). |
| **Terrain Fill** | Bitişik aynı türü seçiliyle doldur | **S16 P0:** `F` (kenar komşuluğu BFS, önizleme + onay). |
| **Selection (kasaba/spawn)** | Seç, sürükle taşı, `Enter` ad, `+/-` ikon, `TAB` bırak, kamera sınır düzlemleri, `Z` konum kopyala; sağ tık taşıma (0.7.6); geçitsiz karoya yakın spawn çökertir (0.9.0 SSS) | **S15 P0:** seç/taşı (2B+3B)/döndür/ad/ikon, `G`, `[ ]`, `Enter`, `+/-`, `TAB`, `Z` (P1 kopyala). Kamera sınır düzlemleri/`module.ini` P1. |
| **Vertex** | 1–4 eksen seç, tek/çoklu köşe taşı; `Ctrl+sürükle`/`Ctrl-V` weld; `F8` ölçek; `TAB` bırak | **P1** (§5.3). |
| **Face Edit** | Yüz seç/taşı, çift tık aynı dokudan bitişikleri seç, `Ctrl+sürükle` klonla, `Delete` sil, ölçekle, `Ctrl-T` incelet | **P1** (§5.3). |

### 3.2 TME'nin diğer yetenekleri ve farklar `[DENETİM] harita.md:52-60`

- Görünüm: 3B, ayarlanabilir güneş (`Alt+sağ`), `W` tel kafes, `B` sınırlar, `F4` blending, `F12` ağaçlar, `P` gölgeleme, `T` kasaba/spawn gizle-göster, `F3` statik su, `Ctrl-A` otomatik güncelleme.
- Mini harita (0.7.5): 4 boy (küçük, büyük, tam ekran, küçültülmüş), 2 mod (dokulu/dokusuz), `Space` veya köşedeki +/- ile aç/kapa.
- Geri al/yinele: `Ctrl-Z`/`Ctrl-Shift-Z`; `MaxUndos=10` (~1 MB/adım).
- İçe/dışa: Heightmap BMP (0=siyah … 38.25=beyaz), `-c.bmp` renk haritası, OBJ, boş şablon (`MapWidth/Height/Density`).
- Kolaylık: `Ctrl-F` otomatik kara/su, `Ctrl-S` kıyı yumuşatma, `Ctrl-T` inceletme, otomatik dokulama, `BorderSize`, kısayol atama.
- Kaydetme: `map.txt`, `parties.txt`, `map_icons.txt`, sınırlar için `module.ini`'yi doğrudan yerinde günceller; belgelenmiş ayrı otomatik yedek yok. 0.8.2 öncesi kaydetme çökmesi `parties.txt`'i bozabiliyordu (0.9.0 sürüm notu).
- **Warband gerçeği:** TME orijinal M&B içindir; Warband'da topluluk dosyaları M&B modül klasörüne kopyalayıp geri kopyalar; `module.ini` `map_size` elle eşlenir `[DENETİM] harita.md:59-60`.

**cartographer** (lisans yok, yalnız davranış): 3B harita + `module_parties`; `R` döndür, `G` zemine taşı, `Tab` faceted/smooth; `F5` `map.txt` kaydet (önce `.OLD-YYYY.MM.DD-HH.MM.SS` yedeği, `%.6f` köşeler, `"%d 0 3 %d %d %d"` yüzler), `F6` yeniden yükle, `F7/F8` OBJ içe/dışa, `F9/F10` partileri kaydet/yükle; WSE2 materyal adı `map_<terrain>_<variant>` `[RAPOR] cartographer.md:16-22`.

**Bloodpass Map Editor (Alpha 5, 2011):** Warband uyumlu kısmi araç: yerleşim konumu/yönü/adı/ikonu, yalnız kara/su temel doku boyama; yükseklik/vertex yok; 3 render modu + gölge/yerleşim/tel kafes gizle-göster `[DENETİM] harita.md:65`.

### 3.3 Bilinçli farklarımız (kısayol çakışması nedenleriyle)

1. **`R` rota aracı olarak kalır** (mevcut Studio `V/P/C/R/N`, `index.tsx:727-746`). Cartographer'ın `R` döndürmesi yerine seçili partide `[`/`]` + döndürme tutamacı + Özellikler'de derece alanı kullanılır.
2. **`T` Doku Boya aracıdır** (TME'de kasaba gizleme); kasaba/yerleşim gizleme **`Y`** olur (Yerleşim) + katman gözleri korunur.
3. **`P` poligon aracı olarak kalır** (TME'de shading); gölgeleme yalnız görünüm şeridi düğmesi/palet komutu (P1).
4. **`B` Vertex aracıdır (P1)** (TME'de bounds); sınır çerçevesi yalnız görünüm şeridi düğmesi.
5. **`F5` yalnız `map.txt` kaydet**; TME'nin F5–F7 seviye tavanı tuşları kullanılmaz — seviye tavanı fırça çubuğu seçicileridir (istede kısayol atanabilir).
6. **`Ctrl+S` Studio genelinde Kaydet'tir**; TME'nin `Ctrl-S` kıyı yumuşatması, `Ctrl-F` otomatik kara/su, `Ctrl-T` inceletme gibi otomasyonlar kısayol **almaz** (S16 sonrası P1 menü/palet komutu; kullanıcı ataması S04 altyapısına bırakılır).
7. **Yedekler** proje dosyasının yanına `.OLD-` saçmak yerine `.uw-studio/backups/` altında SHA-256'lı manifest ile tutulur (gizli klasör derleyici tarafından taranmaz `[KOD] KARARNAMELER.md:354-355`; `.uw-studio/map_zones.json` zaten orada `map_zones.rs:312-335`). Böylece yedek dosyaları oyun/mod paketine karışmaz.
8. **`direction` derece** olarak yazılır; radyan dönüşümünü kit yapar `[KİT] process_parties.py:53-56`.

---

## 4. Hedef tasarım

### 4.1 İlkeler ve bağlayıcı kararlar

1. **Tek belge, iki görünüm, tek kaynak:** Terrain oturumu Rust'ta bir `MapDocument`'tir; 2B canvas ve 3B sahne aynı köşe/yüz verisini, aynı seçimi ve aynı geçmişi kullanır. Bugünkü gibi 3B "salt görüntüleme" değil, düzenlemenin birinci sınıf yüzüdür.
2. **Kayıpsız veri, en ağır hata veri kaybıdır:** `map.txt` ham metin modeliyle okunur/yazılır; değişmeyen satır/token bayt bayt korunur; bozuk girdi sessizce tahmin edilmez, sert hata verir (AGENTS.md kural 1; KARARNAMELER 2026-12-18 maksimum kapsam).
3. **Her düzenleme geri alınabilir:** Fırça darbesi, doldurma, parti taşıma/döndürme/ad/ikon, bölge köşesi aynı Geçmiş yığınındadır; kaydetme yığını silmez.
4. **Güvenli yazım tek kapıdır:** `map.txt`, `.uw-studio/map_zones.json`, `map_parties/overrides/icons/scenes/locations.uw`, `main.uw` yalnız **hedef kuralı + TOCTOU + yedek + atomik yazma + doğrulama** akışından geçer. `main.uw` panel açılışında değişmez; açık "Importları Eşitle" eylemi olur.
5. **Mevcut Studio dili korunur:** `uw-pill`, `uw-btn`, `uw-input`, mevcut renk değişkenleri, koyu/açık tema, dockview paneli; yeni tasarım teması uydurulmaz (KARARNAMELER 2026-12-14 (3)).
6. **Derleyiciye dokunulmaz:** Harita ham motor verisidir; bölge/parti/ikon/menü/sahne çıktıları bugünkü gibi saf UW kalır; derleyiciye mekanik sözcük eklenmez. `uw build` sözleşmesi (`validate_map_text`, `apply_map_preset`) değişmez; istisnalar açıkça raporlanır.
7. **Maksimum kapsam ama tek belgede:** S15–S17'de TME paritesinin çekirdeği ve mapgen4 sınıfı üretim tamamlanır; TME'nin ileri seviye Vertex/Face/OBJ/BMP/otomatik araçları ile oyun görünümü P1/P2 olarak tasarlanır, gerekçeleriyle listelenir (§5.3). "Önce basit sonra genişletiriz" diye kapsam daraltılmaz; her madde ya iş paketinde ya gerekçeli listede yer alır.

### 4.2 Yerleşim krokisi (ASCII)

```text
+------------------------------------------------------------------------------------------------------------+
| [Kalradya ▾]  Hedef: proje/map.txt  [● Değişti]   [Ara: parti, bölge, ikon...]   48 Native · 12 proje · 3 bölge |
|        [İçe Al ▾] [Dışa Ver ▾] [UW Üret] [Importları Eşitle]  [↶ Geri Al: Yukselt] [↷ Yinele] [Kaydet (3) Ctrl+S] |
+--------+----------------------------------------------------------------------------------+-----------------+
| ARAÇ   | Görünüm şeridi: [Tel kafes W] [Statik su F3] [Yerleşimleri gizle Y] [Işık ▾]     | KATMANLAR|ÖZELLİK|
|        |   [Karışım F4] [Ağaçlar F12] [Sınırlar] [Gölgeleme] [2B | 3B] [Kamerayı Sıfırla]  |---------+-------+
| V Seç  | +------------------------------------------------------------------------------+ | v Arazi         |
| H Yük  | |                                                                              | |   Yükseklik     |
| T Doku | |                              2B / 3B ANA SAHNE                                | |   Doku + Varyant|
| F Dold | |        Orbit / pan / zoom · fırça halkası · sürükle · seçim · ölçüm           | |   [x] Statik su |
| S Yum  | |                                                       +--------------------+  | | v Su / Deniz    |
| N Yer  | |                                                       | MİNİ HARİTA [Space]|  | | v Bölge/Rotalar |
| P Pol  | |                                                       | [dokulu|dokusuz]   |  | | v Proje Yerleşim|
| C Dair | |                                                       | kucuk|buyuk|tam|kapali|  | | v Kalradya (Native)|
| R Rota | |                                                       +--------------------+  | |   [x] Şehirler  |
| ------ | |                                                                              | |   [x] Kaleler  |
| B Köşe*| +------------------------------------------------------------------------------+ |   [x] Köyler   |
| E Yüz* |                                                                                  | v Izgara/Sınır  |
| ------ |                                                                                  +-----------------+
| [Yedekler]                                                                                                   |
+--------+----------------------------------------------------------------------------------+-----------------+
| FIRÇA: Mod [Yükselt ▾]  Boyut [------o-----] 24  Hassasiyet [---o--------] 0.35  Seviye tavanı [Yok ▾]      |
|        Su kapsamı [Yalnız kara ▾] (F3)   Düşüş [Yumuşak ▾]   [x] Statik su                                    |
| X 12.40  Y -45.60  Z 3.82  | Yüzey: Orman (11) · Varyant 0  | Hedef: proje/map.txt · 20.791 köşe · 41.387 üçgen |
+------------------------------------------------------------------------------------------------------------+
  * B (Köşe) ve E (Yüz) P1 araçlarıdır; S16 P0'da araç çubuğunda kapalı/ipuçlu görünür veya "Gelişmiş" altındadır.
```

- **Üst çubuk:** proje/çalışma alanı, `Hedef` dosya + `● Değişti` rozeti; kaynak Native'den ödünçse turuncu `Native'den ödünç — düzenlemek için Projeme Kopyala` bandı + düğme. Arama, 2B/3B, İçe/Dışa Al (P1 alt menüsü; P0'da yalnız ilgili P1 öğeleri kapalı), UW Üret (bölgeler), "Importları Eşitle" (eski otomatik davranışın açık hali), Geri Al/Yinele (etiketli), Kaydet (N).
- **Sol dikey araç çubuğu (~44 px):** V/H/T/F/S/N/P/C/R + (P1 B/E) + "Yedekler" düğmesi. Her düğme ikon + kısayol harfi + ipucu; mevcut `uw-pill`/`uw-btn` görünümü.
- **Orta sahne:** 3B (OrbitControls + fırça halkası + seçim + raycast sürükleme) veya 2B (Canvas: hillshade/doku raster'ı + vektör katmanları + 2B tel kafes + fırça dairesi). Sağ üstte katlanabilir mini harita.
- **Sağ panel:** `KATMANLAR` (görünürlük + kilit) ve `ÖZELLİK` (seçili parti/bölge/araç seçenekleri) sekmeleri; dar kenar çubuğunda dikey sekme yazıları.
- **Alt fırça çubuğu:** seçili araca göre değişir (Yükseklik: mod, boyut, hassasiyet, seviye tavanı, su kapsamı, düşüş, statik su; Doku: tür paleti, boyut, varyant, orman sayacı; Seç: parti koordinatı/yönü/ikon hızlı alanı). **Durum satırı:** canlı X/Y/Z, yüzey türü + varyant, hedef dosya, köşe/yüz sayacı, kaynak yolu.
- **Erişilebilirlik:** her düğmede `aria-label`/`title`, klavye ile odaklanabilir kontroller, kısayollar yalnız harita paneli odaktayken ve `INPUT/TEXTAREA/SELECT/contentEditable` dışında etkin (mevcut kalıp `index.tsx:699-705`).

### 4.3 Araç çubuğu ve düzenleme modları

| Mod | Kısayol | Sol tık / sürükle | Shift+Sol / sağ tık | Seçenekler / not |
|---|---|---|---|---|
| **Seç** (S15) | `V` | Yerleşim/bölge seç; proje partisini 2B/3B sürükle; boş alanda 2B pan; 3B OrbitControls | Shift+tık: çoklu seçim (P1); sağ tık: bağlam menüsü (P1) | Seçili partide: `[`/`]` 15° döndür (Shift 1°), sürükleme tutamacı, `G` imlece taşı (zemine oturt), `Enter` ad, `+/-` ikon döngüsü, `Z` konum kopyala (P1), `TAB` bırak. Native için "Projede Ez ve Düzenle" |
| **Yükseklik** (S16) | `H` | Fırçayla yükselt (yumuşak düşüş) | Shift+Sol: alçalt | Mod: Yükselt / Alçalt / Düzle / Yumuşat (P0); Dikey sürükle, Yatay kaydır (P1); boyut, hassasiyet, seviye tavanı (Yok/Üst/Alt/Sabit), su kapsamı (F3), statik su |
| **Doku Boya** (S16) | `T` | Seçili arazi türünü fırçayla boya | Shift+Sol: yalnız imlecin altındaki tek yüzü boyar (ince rötuş) | 1–9 hızlı tür + açılır listeden 13 kit türü; WSE2 varyant seçici (varsayılan 0/kapalı); boyut; orman sayacı |
| **Doku Doldur** (S16) | `F` | Bitişik aynı türdeki yüzleri seçili türle doldur | — | Hover önizlemesi "N yüz"; 5.000+ yüzde onay; BFS kenar komşuluğu; geri alınabilir |
| **Yumuşat** (S16) | `S` | Civardaki yükseklikleri ortalamaya çek | — | Fırça boyut/hassasiyet; kıyı yumuşatma otomasyonu P1 menüde |
| **Yerleşim** (mevcut) | `N` | Yeni yerleşim noktası seç, kart aç | Mevcut davranış | Ad, UW kimliği, `like` şablonu veya sıfırdan; Esc iptal; decompile'da kapalı |
| **Poligon / Daire / Rota** (mevcut) | `P` / `C` / `R` | Sırayla köşe / merkez+yarıçap / durak ekle; Enter veya çift tık bitir | Alt+sürükle pan; Backspace son noktayı sil | Mevcut Studio davranışı korunur; seçimde köşe/yarıçap sürükleme |
| **Köşe (Vertex)** (P1) | `B` | Köşe seç/taşı (eksen 1–3) | Shift çoklu seçim; Ctrl+sürükle kaynak (weld) | `F8` göreli/mutlak ölçek; `TAB` bırak; kenar >2 yüz uyarısı |
| **Yüz (Face)** (P1) | `E` | Yüz seç/taşı; çift tık aynı dokudan bitişikleri seç | Shift çoklu; Ctrl+sürükle klonla; Delete sil | Yüz ölçekle, inceletme (P1 menü); yüz sayısı değişimi yazıcıda satır ekle/sil gerektirir |

> Tüm araçlar 2B ve 3B'de çalışır; bugünkü "3B'de kısayol yok / araç seçince 2B'ye dön" kısıtı kaldırılır `[KOD] index.tsx:725,1782-1787` (mevcut sınır).

### 4.4 Görünüm şeridi ve katmanlar

**Görünüm şeridi (sahnenin üstü):** Tel kafes (`W`), Statik su (`F3`), Yerleşimleri gizle (`Y`), Işık/Güneş (P1), Karışım (`F4`, P1), Ağaçlar (`F12`, P1), Sınırlar (P1), Gölgeleme (P1), `2B | 3B` geçişi, Kamerayı Sıfırla. P1 öğeleri P0'da gizlenmez; pasif ipuçlu düğme olarak "P1 — sonraki dalga" etiketiyle görünür (kullanıcı yanılsaması olmasın).

**Katmanlar (sağ panel):**
1. **Arazi — Yükseklik** (düzenlenebilir; fırça önizleme katmanı).
2. **Arazi — Doku** (13 kit türü + dosyada varsa ham varyant; boyama maskeleri; orman/yüz dağılımı özeti).
3. **Su / Statik Su** (su kilidi rozeti; `Su kapsamı F3`; statik su on/off).
4. **Bölgeler ve Rotalar** (mevcut; tek tek göz + kilit + analitik).
5. **Proje Mekânları** (mevcut; ad, tür, ikon, yön; kaydedilmemiş ●).
6. **Kalradya (Native)** (Şehirler / Kaleler / Köyler / Sistem Noktaları ayrı göz; "Projede Ez"; `Y` bu grubu topluca gizler).
7. **Izgara ve Sınırlar** (koordinat ızgarası; P1 kamera sınır düzlemleri/BorderSize).
8. **İçe Aktarılan Referanslar** (P1: heightmap/OBJ önizleme, opaklık).

### 4.5 Kısayollar (mevcutlar korunur; yeniler öneri)

| Kısayol | İş | Dayanak / çakışma notu |
|---|---|---|
| `V`, `H`, `T`, `F`, `S`, `N`, `P`, `C`, `R` | Araçlar: Seç, Yükseklik, Doku Boya, Doku Doldur, Yumuşat, Yerleşim, Poligon, Daire, Rota | Mevcut `V/N/P/C/R` `[KOD] index.tsx:727-746`; yeni H/T/F/S. **`R` rota kalır; `T` doku; `P` poligon.** |
| `B`, `E` | Köşe (Vertex), Yüz (Face) — P1 | B ileri seviye; sınır çerçevesi tuşsuz |
| `1–9` (Doku modunda) | Hızlı arazi türü: 1 Su(0), 2 Dağ(1), 3 Ova(3), 4 Kar(4), 5 Çöl(5), 6 Nehir(8), 7 Orman(11), 8 Bozkır Ormanı(10), 9 Kar Ormanı(12) | TME K3/K5; kalan türler (Bozkır 2, Köprü 7, Dağ Ormanı 9, Çöl Ormanı 13) açılır listede. 15 (deep water) kit türü değildir, listede yoktur. |
| `+` / `-` | Fırça boyutunu bir kademe büyüt/küçült; Seç modunda seçili partinin ikonunu aynı tür içinde ileri/geri al | TME K5; bağlama duyarlı |
| `Shift` + `+`/`-` | Fırça hassasiyetini artır/azalt | TME K5; mantıksal tuş (`=`/`+` farkı gözetilir) |
| `[` / `]` | Seçili partiyi 15° döndür (Shift ile 1°) | Yeni; `R` rota çakışması nedeniyle |
| `G` | Seçili proje partisini imlecin zemindeki konumuna taşı (z yüzeyden) | cartographer `G` |
| `Enter` / `Esc` / `Backspace` / `TAB` | Bitir-onayla (çizim/ad) / iptal-seçimi bırak / son noktayı sil / seçimi bırak | TME K3 + mevcut Studio `index.tsx:706-724` |
| `Y` | Tüm yerleşim iğnelerini/etiketlerini gizle-göster (arazi kalır) | TME `T`'nin karşılığı; **`T` doku boyası olduğu için Y** |
| `W` | Tel kafes aç/kapa (3B + 2B aynı anahtar) | TME K2/K5 |
| `F3` | Statik su aç/kapa; Statik su açıkken su yüzeyi z=0'da sabit, kilit rozeti | TME K5 (K6'daki F4 yorumuyla çelişki → K5 baskın `[DENETİM] harita.md:34(d)`); P0 |
| `Space` | Mini haritayı büyüt/küçült (küçük → büyük → tam ekran → kapalı); yalnız sahne odağındayken | TME 0.7.5 K7; input odakta işlenmez |
| `Ctrl+Z` / `Ctrl+Shift+Z` (ve `Ctrl+Y`) | Geri al / yinele (tüm harita işlemleri) | TME K5/K6; S28'e kadar panel kapsamlı, sonra paylaşılan komut yığınına bağlanır |
| `Ctrl+S` | Kaydet: önce doğrulama/özet diyaloğu, tüm kirli harita dosyaları | Mevcut Studio Kaydet; diyalog §4.13'te |
| `F5` | Yalnız `map.txt`'yi kaydet (kirliyse; özet + yedek) | cartographer `F5`; seviye tavanı tuşu değildir |
| `F6` | `map.txt`'yi diskten yeniden yükle (kaydedilmemiş arazi varsa onay; geçmişi temizler) | cartographer |
| `F9` / `F10` | Yalnız parti/bölge değişikliklerini kaydet / diskten yeniden yükle (onaylı) | cartographer; `Ctrl+S`'nin harita alt kümesi |
| `F7` / `F8` | OBJ içe al / dışa ver — **P1** (bu projede P0'da kapalı) | cartographer/TME; çakışma yok |
| `F4`, `F12`, `Z` (basılı) | Karışım görünümü, ağaçlar (P1); imleç dünya konumu + panoya kopyala (P1) | TME K2/K5 |
| `Wheel`, orta/`Alt+Sol` sürükle, `2B|3B` | Mevcut yakınlaştırma/kaydırma/geçiş korunur `[KOD] index.tsx:1297-1308,1491-1500` | Yeni değil |

> **Odak kuralı:** Harita kısayolları yalnız panel etkinken ve form alanı dışında çalışır; `Ctrl+S`, `Ctrl+K`, `Ctrl+B`, `Ctrl+Shift+P/B/F` gibi kabuk kısayolları ezilmez. Kullanıcı atanabilir kısayollar (TME `Ctrl+harf`) S04 kısayol omurgasına bağlanır (P1).

### 4.6 Parti araçları (S15): seç, taşı, döndür, ikon ve ad

**Model:** Proje partileri `drafts: Record<partyKey, PartyDraft>` içinde tutulur (mevcut `drafts` genişletilir): `{ x, y, direction?: number (derece), name, iconId, faction, menu, scene, dirtyFields }`. Native yerleşimler `baseParties` olarak salt okunurdur; "Projede Ez" `map_overrides.uw`'ya `override party.<id> { ... }` yazar. Konum birimi dünya birimidir; mevcut yorum `[KOD] index.tsx:62-63` ("`read_record_value` world units directly (`[-95, 25]`), never thousandths") ve kaydetme 3 ondalığa yuvarlar (`Math.round(draft[0] * 1000)` + `fmtMilli`, `index.tsx:91-98,1523-1528`). S15 aynı biçimi korur.

**Seçim (2B/3B/katman listesi):** Tek seçim (P0); mevcut `selectedKey`/`baseSelectedId` + sağ panel otomatik `Özellik` sekmesi korunur `[KOD] index.tsx:1393-1435`; 3B iğne tıklaması `MapTerrain3D.tsx:266-283`. Seçili proje partisinin etrafında 2B'de döndürme tutamacı (partiden çıkan ok + tutamaç noktası) ve 3B'de dikey işaret + yön oku (ok `direction` derecesini gösterir) çizilir. Seçim değişince fırça araçlarından seçime geçilmez; tam tersine Seç aracı dışındayken iğneye tıklamak aracın işini yapar (yanlışlıkla taşımayı önler; 3B'de pin seçimi yalnız Seç modunda).

**Taşıma:**
- **2B:** Bugünkü sürükleme korunur; ek olarak yakalama (snap) seçeneği (grid adımı, varsayılan öneri 0.25 dünya birimi; kapatılabilir) ve arazi sınırlarına kırpma (min/max X/Y). Sürükleme yalnız taslağı günceller; `●` rozeti; kaydetmeden çıkış onayı (mevcut `registerGuard`, `index.tsx:641-650`) sürer.
- **3B:** Pointer `raycaster` ile arazi mesh'ine çarpar; seçili proje partisi basılıp sürüklendiğinde her hareket yeni (x, y) taslağı üretir; z, isabet eden üçgenin barycentric yüksekliğidir (görüntüde `rawZ * elevScale` değil, **ham z** modele yazılır; `elevScale` yalnız görüntü abartmasıdır `[KOD] MapTerrain3D.tsx:351-359`). Kamera OrbitControls sol tıkla döndürmekle çakışmamalı: iğne üzerine basılı tutunca OrbitControls devre dışı kalır; boş alanda sürükleme kamerayı döndürür. Sürükleme boyunca dünya koordinatı durum satırında canlı görünür. Bırakınca tek Geçmiş adımı.
- **`G`:** Seçili proje partisini imlecin en son zemin (x, y) noktasına taşır; 3B'de z yüzeyden; 2B'de yalnız XY (z görüntüde yüzeyden türetilir `sampleElevation`).
- **Native:** Sürükleme/taşıma kapalıdır (mevcut gibi); seçili Native partide "Projede Ez ve Taşı" düğmesi (veya taşımaya kalkışınca onay) `override party.<id> { initial_coordinates = (...) direction = ... }` üretir; kullanıcı önce onay diyaloğunda hangi alanların yazılacağını görür. Bugünkü `map_upsert_party_uw_inner` override'da yalnız `initial_coordinates` yazar `[KOD] map_zones.rs:1013-1016` → S15'te `direction: Option<f64>` parametresi eklenir, `new` şablonuna da (varsa) yazılır (`map_zones.rs:997,1006`).

**Döndürme (`direction`):**
- **Birim:** UI ve `.uw` kaydı **derece**; ekran `0–360°` (negatifler normalize), Özellik panelinde sayısal alan (1° adım) + sıfırlama. Kit dereceyi alıp `bearing = (pi/180) * direction` ile radyana çevirip `parties.txt`'e yazar `[KİT] process_parties.py:53-56`; şema alanı `direction` / `number_milli` / opsiyonel `[KOD] kit-meta/records/parties.toml:134-138`; decompiler de derece okur/yazar `[KOD] records_b.rs:882-894`. Studio asla radyan yazmaz.
- **Etkileşim:** 2B'de seçili partinin tutamacı sürüklenince açı = `atan2(pointer - party)`; canlı önizleme; bırakınca 1 Geçmiş adımı. 3B'de iğne seçiliyken yön oku + `[`/`]`; döndürme tutamacı P0'da mevcut ok yönünde ±15° adımlarla (sürüklemeli 3B ring P1). `[`/`]` = ±15°, `Shift+[`/`]` = ±1°.
- **Yazma:** Proje partisinde `tableSaveRecordFields` alanı `{ name: "direction", text: "<derece>" }` (mevcut `initial_coordinates` yolu, `table_records.rs:1390-1401` TOCTOU + atomik). Değer kullanıcı değiştirmediyse alan **yazılmaz** (opsiyonel alan; dosya diff'i küçük kalır). "Yönü Temizle" istenirse: alanı kaldırma desteği doğrulanana kadar `0` yazılır; bu 0° ile aynı sonucu verir `[KİT] process_parties.py:53-56`; S15'te alan silme desteği sınanır.
- **Işın değil gerçek alan:** `direction` kayıt şemasında mevcut olduğu için yeni derleyici sözcüğü gerekmez; `.uw` kaydı `new party.id like ... { direction = 90 }` veya `override party.id { direction = 90 }` biçiminde bugünkü kayıt diliyle yazılır. S15 birim testi: `direction = 90` içeren kayıt derlenir, kit çıktısındaki `bearing` ≈ `1.570796` olur.

**İkon değiştirme (görünür sonuç):**
- Özellik panelindeki mevcut Atlas/proje `map_icon` listesi ve özel `new map_icon` üreticisi korunur `[KOD] PartyInspectorCard.tsx:428-430,480-517,804-911`; `icon` yazımı `party_flags` bit alanına gider (`parties.toml:19-32`).
- **P0 görünürlük:** Harita iğnesi artık yalnız "proje = silindir" değildir; çözülen `icon` kimliğinden (ör. `town_steppe`, `castle_snow_a`, `village_a`, `camp`, özel `*_icon`) bir **aile** (şehir/kale/köy/kamp/özel) ve renk/glif türetilir; 2B ve 3B iğne biçimi + rengi + ipucu etiketi anında değişir (ör. `town_steppe → Şehir (Bozkır)`). Özellik panelinde seçili ikonun önizleme kartı (ad, aile, mesh adı) görünür. `+/-` Seç modunda seçili partinin ikonunu aynı aile içindeki sıradaki ikona çevirir (liderin yanlışlıkla kampa dönüşmemesi için; panelden tüm liste seçilebilir). Her değişiklik Geçmiş'e girer.
- **P1:** `new map_icon` mesh'ini `parse_brf_summary`/`parse_brf_mesh` ile yükleyip 3B'de gerçek BRF mesh'i, 2B'de önbellek sprite'ı çizmek; oyun içi görünümle karşılaştırma CHECKUP ister. P0'ın aile/glif görünümü kabul ölçüsünü ("ikon değiştirince haritada görünür değişim") karşılar.

**Ad değiştirme:** Mevcut Genel sekmesi alanı korunur `[KOD] PartyInspectorCard.tsx:422-424,730-741`. Ek: Seç modunda `Enter` veya etikete çift tık → küçük satır içi ad kutusu (veya sağ panelde odaklanmış alan); `Enter`/odak kaybı onaylar, `Esc` iptal; boş/yalnız boşluk reddedilir; `name` kit metin tırnak biçimiyle yazılır (`quoteKitText`, `PartyInspectorCard.tsx:423`). Türkçe karakterler UTF-8 korunur.

**Native düzenleme sınırı:** Native yerleşimler doğrudan değiştirilemez; herhangi bir alan (konum, yön, ad, ikon, krallık, menü) değiştirilecekse "Projede Ez ve Düzenle" onayı `override party.<id> { <değişen alanlar> }` üretir. `map_upsert_party_uw_inner` bugün yalnız koordinat kabul eder `[KOD] map_zones.rs:970-1022` → S15'te (a) `direction` + isteğe bağlı `name`/`party_flags` alanları, (b) yazım öncesi `uw_core::parse` yanında **kayıt katmanı/Atlas doğrulaması**, (c) TOCTOU (kaynak yeniden okuma), (d) yedek zorunlu hale getirilir; `new`/`override` seçimi açıkça `mode` ile ayrılır.

---

### 4.7 Yükseklik fırçası (S16): boyut, hassasiyet, yükselt, alçalt, düzle (+ yumuşat)

**Veri:** `MapDocument` köşeleri `(x, y, z)`; fırça yalnız `z` değiştirir (x/y sabit). Etkilenen küme: fırça merkezinin XY düzlemindeki izdüşümüne uzaklığı `r`'den küçük köşeler — bu yüzden 3B'de eğimli arazide halka yüzeye yapıştırılır (raycast isabet noktası + yüzey normali), değişim XY yarıçapına göredir (dikey sütun hissi; TME fırçasının 2B dünya yarıçapıyla tutarlı). Hız için köşe XY ızgarası/BVH uzamsal indeksi; her adımda yalnız kirli köşelerin z'si hesaplanır.

**Düşüş (falloff):** `d = dist_xy / r`; `w(d) = (1 - d²)²` (C1 sürekli, kenarda 0); P1'de sert/yumuşak seçici. **Hassasiyet/güç:** `s ∈ [0.01, 1.0]` (öneri varsayılan 0.35); adım başına değişim `dz = yön * s * w * stepScale`, `stepScale` sürükleme mesafesi/zamanından bağımsız sabit bir katsayıdır (ör. dünya birimi cinsinden; kare hızına bağlı değil — her pointer hareketinde değil, birleştirilmiş olayda sürükleme mesafesine göre uygulanır; S16'da kalibre edilir, bu bir "ölçüldü" iddiası değildir). **Boyut:** `r` dünya birimi (öneri 1–150, varsayılan 24; TME'nin 30 boyu yerine sürgü + `+/-` kademeli logaritmik adım). **Seviye tavanı:** `Yok / Üst (z ≤ üst) / Alt (z ≥ alt) / Sabit (z = sabit)`; fırça çubuğunda açılır seçiciler + iki sayısal alan; her köşe güncellemesinden sonra uygulanır. **Zemin güvenliği:** tüm sonuçlar sonlu `f32`; taşma/NaN üretilemez (girdi sonlu ve sınırlar sayısal).

**Dört P0 modu:**
- **Yükselt (`H`, Sol tık):** `z += s * w * step`.
- **Alçalt (`Shift+Sol` veya mod=Alçalt):** `z -= s * w * step`.
- **Düzle (mod=Düzle):** hedef `T` = ilk tıklanan noktanın yüzey z'si (veya fırça çubuğunda kilitli sayısal değer); `z += (T - z) * s * w`. TME'deki "flatten" karşılığı; başlangıçta hedef z'yi gösteren yatay kılavuz halka. `Su kapsamı` ve `Statik su` kuralına uyar.
- **Yumuşat (`S` aracı veya mod=Yumuşat):** komşu köşe ortalaması `avg` (üçgen komşuluğundan); `z += (avg - z) * s * w`. Kullanıcı S'yi `H` içinden Shift+Sol gibi değil, kendi aracıyla da çağırabilir (TME Smooth modu).

**Su kapsamı ve statik su:** `Su kapsamı (F3)` üç durum: `Yalnız kara` (varsayılan), `Yalnız su`, `İkisi`. Su yüzü tanımı bugünkü `is_water` ile aynı: kod `0, 7, 8, 15` `[KOD] map_terrain.rs:84-86` (7 köprü, 8 nehir, 15 deep water dâhil). Bir köşe en az bir su yüzüne aitse "su köşesi" sayılır. **`Statik su` (varsayılan AÇIK):** tüm su yüzü köşeleri ve su yüzü türleri hiçbir fırça/doldurma tarafından değiştirilmez; su 3B'de z=0 düzleminde sabit çizilir (bugünkü görüntü kararı `map_terrain.rs:508-510`). Kullanıcı `Statik su`'yu kapatırsa su köşeleri gerçek z'leriyle görünür ve `Su kapsamı` seçimine göre düzenlenebilir (ör. deniz tabanı çukuru). `Statik su` açıkken `Su kapsamı = Yalnız su` seçilirse işlem yapılmaz ve "Statik su kilitli (F3)" uyarısı çıkar. **Görüntü z=0 asla veriye yazılmaz;** hassas z değerleri yalnız kullanıcı su köşesini gerçekten düzenlerse değişir. P1: "yalnız su" düzenlemesini kolaylaştıran deniz seviyesi yardımcı düzlemi/gölge.

**P1 ekleri (S16 sonrası öneri):** Dikey sürükle modu (yalnız seçili bölgeyi yükselt/alçalt), yatay sürükle (kıyı kaydırma), `Ctrl-S` kıyı yumuşatma (kısayolsuz, menü), `Ctrl-F` otomatik kara/su, otomatik dokulama, seviye tavanı hızlı tuşları kullanıcı atamasıyla. Bunlar aynı `EditDelta`/fırça altyapısını kullanır.

**Akış (tek doğruluk kaynağı):** Pointer aşağı → `map_doc_brush_begin` (araç, mod, r, s, merkez, seçenekler) → hareketler tek-uçuş birleştirmeli `map_doc_brush_step` (son istek kazanır; front-end yeni istek gelirse tekrar gönderir — mapgen4 deseni `[RAPOR] mapgen4.md:20`) → Rust etkilenen köşe indeksleri + yeni z'leri döner, front-end `BufferGeometry` `position` ve 2B rasterını yalnız kirli bölgede günceller → pointer yukarı `map_doc_brush_end` (tek `EditDelta` = Geçmiş adımı). Hesaplama `spawn_blocking`/async komut içinde; UI donmaz. Ölçek: Native 20.791 köşe / 41.387 yüz `[DENETİM] harita.md:198` — tek fırça adımı yüzlerce köşe; S16'da hedef kare bütçesi ölçülüp raporlanır (bu belgede sayı iddiası yok).

---

### 4.8 Doku boyama, doldurma, orman sayacı (S16)

**Veri:** Her yüzün ham alanları: `terrain_raw` (ilk alan, tamsayı; bugün `t_raw & 0x0F` temel tür + üst bitlerde WSE2 varyantı olabilir `[DENETİM] harita.md:191,198`), `second_raw` (anlamı bilinmiyor, Native'de 0; **asla değiştirilmez, ham korunur**), `nverts_raw`, `indices`, `line_raw`. Temel tür = `terrain_raw & 0x0F` (0–15); `varyant = (terrain_raw >> 8) & 0xFF` yalnız WSE2 varyant kipi açıksa anlamlıdır (cartographer `terrain + 256*variant`, variant 1–127 `[RAPOR] cartographer.md:21`; `[DOĞRULANAMADI]`).

**Palet:** 13 kit türü `[KOD] core_build_map_preset.rs:45-50`: Su 0, Dağ 1, Bozkır 2, Ova 3, Kar 4, Çöl 5, Köprü 7, Nehir 8, Dağ Ormanı 9, Bozkır Ormanı 10, Orman 11, Kar Ormanı 12, Çöl Ormanı 13. Kit türü olmayan `15` (deep water) ve negatif/tanınmayan kodlar yeni boyamada **seçilemez**; kaynak dosyada varsa dokunulmayan yüzlerde ham korunur, üzerine boyanırsa seçili kit türü yazılır. `6` hiç yoktur `[KOD] core_build_map_preset.rs:48-49`. **Varyantlar:** Varsayılan "Kapalı (varyant 0)" → boyanan yüz `terrain_raw = yeni_kod` olur (üst bitler temizlenir). Kullanıcı "WSE2 varyantı" açarsa 0–127 seçer ve boyanan yüz `yeni_kod + 256 * varyant` yazılır; bu kip açıkken kaydetme özeti "UW derleyicisi WSE2 varyantlı haritayı doğrulamaz (`validate_map_text` kit kodlarını bekler)" sert uyarısı verir ve kullanıcı onayı ister `[DOĞRULANAMADI]` oyunda görünüm. P0 varsayılanı güvenli: varyant üretilmez.

**Fırça:** `T` aracında seçili türü uygular; 2B'de imleç dairesi içindeki yüzler, 3B'de imleç ışınının zemine değdiği noktadan XY yarıçapıyla aynı küme (merkez noktası yüzeyin içinde kalan yüzler = üçgen ağırlık merkezinin daire içinde olması; sınırda kalanlar için P1 "tam kapsama" kipi). Boyut `+/-`/sürgü; `Shift+Sol` **ince rötuş**: yalnız imlecin tam altındaki tek yüzü boyar. Boyanan yüz sayısı ipucu/rozet ("12 yüz boyandı"); yüz türü değişir, diğer yüz alanları ham kalır; her boya darbesi tek `EditDelta` (yüz indeksi + eski/yeni `terrain_raw`).

**Doldur (`F`):** İmlecin altındaki yüzün temel türü (`& 0x0F`) ile aynı türden, **kenar paylaşan** komşu yüzlerin bağlı bileşenini bulur (kenar komşuluğu, köşe komşuluğu değil; komşuluk yüz indeksleri üçlüsünden komşuluk tablosuyla bir kez kurulur, `(a,b)` sıralı çift). Bileşendeki tüm yüzler seçili türle boyanır (varyant kipine göre ham değer). Uygulamadan önce hover önizlemesi hedef yüzleri vurgular ve "N yüz doldurulacak" gösterir; `N > 5000` ise onay ister (güvenlik sınırı; sayı öneridir). Tek `EditDelta`; geri alınabilir. Boş/büyük tüm-harita doldurmasında önce tüm yüzlerin eski değerleri delta için ayrılır (bellek sınırı §4.11).

**Orman sayacı:** Durum çubuğunda/sağ panelde orman ailesi yüzleri (kod 9, 10, 11, 12, 13) sayısı ve yüzdesi; boya önizlemesinde yeni sayı. Eşik önerisi: bilgi amaçlı sarı uyarı `> 4990` (TME'nin karo eşiği; bizim üçgen sayımıyla **doğrulanmadı**, engellemez) `[DOĞRULANAMADI]`.

---

### 4.9 Statik su ve su görünümü

- **Amaç:** Kullanıcı kara üzerinde çalışırken deniz/göl/nehir yüzeylerinin yanlışlıkla kabarması/çökmesi ve su kenarlarında z çelişkileri önlenir; su seviyesi önizlemesi oyundaki düz deniz hissini korur.
- **Kontroller:** Görünüm şeridi ve fırça çubuğunda `Statik su` anahtarı (`F3`); eps sade; katman panelinde su grubunda kilit rozeti + "Su kapsamı: Yalnız kara / Yalnız su / İkisi" seçici. `Statik su` açıkken: (1) su köşeleri fırça/düzle/yumuşat tarafından atlanır; (2) `T` doku boyası su yüzüne kara türü yazamaz (su yüzeyini değiştirmek için önce statik suyu kapatmak; `F3` Yalnız su/İkisi ile su üstünde çalışmak serbest); (3) 3B render su yüzlerini z=0'da çizer (bugünkü görüntüyle aynı), 2B'de su gölgesiz düz renk.
- **Veri dokunulmazlığı:** Statik su açıkken hiçbir su köşesinin ham token'ı değişmez; kaydetme sonrası dosya `diff`'inde su satırları yoktur. Kapatıldığında düzenleme gerçek z'ye yazar ve 3B su yüzeyi düzenlenen z'den çizilir; oyunun su yüzeyini nasıl işlediği (z'yi kullanıp kullanmadığı) `[DOĞRULANAMADI]` → CHECKUP.
- **P1:** Deniz seviyesi yardımcı düzlemi, kıyı çizgisi vurgusu, `Ctrl-F` otomatik kara/su, nehir yatağı göstergesi.

---

### 4.10 Tel kafes, kasabaları gizle, mini harita, görünüm

**Tel kafes (`W`):**
- 3B: mevcut `MeshBasicMaterial({ vertexColors, wireframe })` anahtarı korunur `[KOD] MapTerrain3D.tsx:78,193-197,548-556`; artık düzenlenebilir belge geometrisinden beslenir; seçili yüz/köşe ve fırça bölgesi vurgu rengiyle çizilir.
- 2B: yeni `Map2DWires` geçişi — aynı yüz indekslerinden Canvas 2D'de üçgen kenar çizgileri (düşük alfa, yakınlaştıkça netleşen çizgi genişliği); büyük yakınlaştırmada yalnız görünür dikdörtgendeki üçgenler çizilir (pencereleme); su/arazi renklerinin üstünde ince çizgi. Seçili partinin etrafındaki tel kafes değil, bölge poligonları ayrı katmanda kalır.
- P1: düzenleme modunda köşe noktaları/kenar seçimi, `Face Edit` klonu/silme; `W` yerine otomatik açılış.

**Kasabaları gizle (`Y` + katman gözleri):**
- Mevcut katman gözleri (Native Şehirler/Kaleler/Köyler/Sistem Noktaları; Proje Mekânları; bölgeler) aynen kalır `[KOD] MapLayersPanel.tsx:639-643,687,705`.
- Yeni `Y` kısayolu: tüm yerleşim iğnelerini ve ad etiketlerini (Native + proje) tek seferde gizler/gösterir; bölgeler ve terrain görünür kalır; durum çubuğunda "Yerleşimler gizli (Y)" rozeti. 2B ve 3B'de aynı bayrak. Veri değişmez, kaydedilmez (oturum görünüm durumu; istenirse `localStorage`). "Projede Ez" gibi seçim gerektiren eylemler gizliyken sağ panelden sürer.
- P1: seçili parti dışındakileri soluklaştırma (mevcut arama `dimmed` davranışı `index.tsx:1095-1099` genişletilir).

**Mini harita:**
- **Yer:** Sahnenin sağ üstünde yüzen, sürüklenebilir/katlanabilir panel; 4 boy: Küçük (~180 px), Büyük (~320 px), Tam ekran (sahneyi kaplayan saydam katman), Kapalı; `Space` veya köşedeki `+`/`-` ile döngü (TME 0.7.5 `[DENETİM] harita.md:55`).
- **İçerik:** Tek offscreen Canvas: (a) 2B raster'ın küçültülmüş hali (dokulu: hillshade/biyom PNG — `map_terrain` çıktısı veya belge raster'ı; dokusuz: yalnız su/arazi sınırları düz renk); (b) bölgeler/rotalar; (c) yerleşim noktaları (katman görünürlüğüne uyar; `Y` ile gizlenir); (d) asıl kameranın görünür dikdörtgeni (3B'de yaklaşık zemin izdüşümü).
- **Etkileşim:** Tıkla/sürükle → kamerayı o dünya noktasına ortala (2B `view.cx/cy`; 3B OrbitControls target); tekerlek mini haritada yakınlaştırma değil (yanlışlıkla kaçmamak için) — P1.
- **Güncelleme:** Yalnız kirli bayrakta yeniden çizilir (fırça adımında 60 ms'de bir birleştirilerek); küçültme görüntüsü belge yüklendiğinde bir kez üretilir; bellek tavanı sabit (tek offscreen bitmap boyutu ekranla sınırlı). P1: tam ekran mini haritada tıkla-yeni-konum, ölçek çubuğu.

**Görünüm (P1, tasarım notu):** Gerçek 14 doku/karışım (`F4`) için Three.js `ShaderMaterial` + doku atlası; ağaçlar (`F12`) orman yüzlerinde basit instanced billboard; ayarlanabilir güneş (`Alt+sağ`) yön vektörü hillshade + 3B ışığı sürer; `P` gölgeleme geometrik normalle düz renk arasında geçiş. P0'da sabit renk paleti (`biome_rgb`) ve 3B düz renk korunur.

---

### 4.11 Geri al / yinele (S16, tüm harita işlemleri)

**Kapsam:** Tek Geçmiş yığını harita panelinin bütün düzenlemelerini sırayla sarar: yükseklik fırçası darbesi, yumuşatma darbesi, doku boya darbesi, doldurma, parti taşıma (2B/3B/`G`), döndürme, ad/ikon/krallık/menü/sahne alan değişikliği (onaylanmış tek değişiklik), yeni parti/override/silme (P0'da silme/ekleme onay sonrası tek adım olarak geri alınabilir: silinen kaydın yeniden yazılması; dosya yoksa yeniden oluşturma), bölge köşesi/yarıçapı sürükleme, prosedürel üretimi uygulama (S17'de tek adım). Kaydetme Geçmiş'i temizlemez; `F6`/yeniden yükleme temizler (onayla).

**Veri yapısı:**
- **Arazi (Rust `MapSession`):** `EditDelta { label, kind, changes }`; `VertexDelta { index: u32, old_raw: String, new_raw: String, old_z: f32, new_z: f32 }` (eski ham token korunur → geri alınca dosya bayt bayt eski haline dönebilir), `FaceDelta { index: u32, old_raw: String, new_raw: String, old_terrain: u32, new_terrain: u32 }`. Fırça darbesi `brush_begin` anında dokunulacak köşelerin `old_raw`'ını tamponlar; `brush_end` tek `EditDelta` üretir. `undo_stack: Vec<EditDelta>`, `redo_stack: Vec<EditDelta>`; **sınır:** varsayılan 128 adım ve 128 MB (hangisi önce dolarsa en eski adım düşer, kullanıcıya bir kez bilgi verilir; ayarlanabilir). TME `MaxUndos=10` (~1 MB/adım) `[DENETİM] harita.md:56` referans; seyrek delta + 128 adım belirgin üstün.
- **Ön yüz (parti/bölge taslakları):** `MapHistory` yığını girişleri `{ id, label, kind: "terrain" | "frontend", apply(), revert() }`; arazi girişleri Rust'taki delta kimliğine (`seq`) işaret eder. Yeni bir düzenleme olduğunda (arazi ya da değil) Rust `redo_stack` de kapsamlı temizlenir; böylece iki yığın kilitli kalır. Test senaryosu zorunlu: `[arazi1, parti1, arazi2, geri×3, yeni parti, yinele]` sırası iki tarafta tutarlı olmalı. (Alternatif "tüm belgeyi Rust oturumunda tutmak" S15'te mevcut React taslak/`.uw` yazıcılarını ikizlememek için ertelenir; S28 global komut yığını gelince arazi delta girişleri paylaşılan yığına taşınır `[DENETİM] genel_yapi.md:246 #22`.)
- **Sınırlar:** Kaydetme sonrası `saved_revision` işaretlenir; `dirty = current_revision != saved_revision`. Kaydet → geri al → "değişti ●" doğru kalır (diskteki hâlden fark var). Kaydetmeden yıkıcı işlem (yeniden yükle, dosya değişikliği kabul, pencere kapatma) mevcut `registerGuard` + onay diyaloğuyla kullanıcıyı uyarır.
- **UI:** Üst çubukta `↶ Geri Al: <etiket>` / `↷ Yinele: <etiket>` (boşken pasif); `Ctrl+Z`/`Ctrl+Shift+Z`/`Ctrl+Y`; komut paletinde "Geri Al"/"Yinele"; yığın sınırı bilgisi yardım ipucunda. Yedekten geri yükleme (§4.13) Geçmiş'ten ayrı bir eylemdir; öncesinde mevcut hâl yedeklenir ve oturum yeniden yüklenir.

---

### 4.12 Veri modeli, dosya düzeni, komutlar

**A. `MapDocument` (yeni Rust modülü, öneri: `studio/src-tauri/src/map_doc.rs` + `map_io.rs` + `map_brush.rs`; S17: `map_gen.rs`)** — kavramsal:

```rust
struct MapDoc {
    source: SourceInfo,          // path, kind: Project | Borrowed, sha256, size, mtime
    format: TextFormat,          // BOM?, satır başı/sonu, dosya sonu son satır sonu bilgisi (satır bazında raw korunur)
    vertices: Vec<MapVertex>,    // x, y, z (f32) + x_raw, y_raw, z_raw (özgün token metni)
    faces: Vec<MapFace>,         // terrain_raw, second_raw, nverts_raw (u32) + indices: Vec<u32> + raw_line: String + eol: String
    vertex_count_line: RawLine,  // başlık satırları özgün metin
    face_count_line: RawLine,
    stats: MapStats,             // min/max z, tür dağılımı, orman yüzü sayısı, kenar-aşırı yüz uyarıları
}
struct MapSession { doc: MapDoc, undo: Vec<EditDelta>, redo: Vec<EditDelta>, revision: u64, saved_revision: u64, busy: bool }
// Protokol: open → snapshot(buffers) ; brush_begin/step/end ; paint ; fill ; undo/redo ; preflight_save → SavePlan ; save_commit ; reload ; backups/restore ; generate (S17)
```

- **Snapshot DTO (yeni):** Mevcut `read_map_terrain_mesh` üçgen başına 3 köşe (non-indexed) + 64×64 yükseklik ızgarası döner `[KOD] map_terrain.rs:368-535`; düzenleme için **indeksli** köşe dizisi (`x,y,z` f32; base64) + yüz dizisi (`terrain_raw: u32`, üç köşe indeksi `u32`) + `source_path`/`kind`/`sha256` gerekir. Yeni `map_doc_open` bunları döner; eski okuma komutları (dış görüntüleyen yoksa) geçiş boyunca korunur.
- **Oturum sahipliği:** Rust `AppState` içinde çalışma alanı başına tek `MapSession` (Mutex); tüm düzenleme komutları `spawn_blocking`/async ve oturum kilidi altında; aynı anda tek yazma. Front-end oturum kimliği (`doc_id`/`workspace`) eşleşmezse komut reddedilir.

**B. Öneri backend komutları (S15–S17):**

| Komut | İş | Dalga |
|---|---|---|
| `map_doc_open(root)` | Proje `map.txt` varsa aç; yoksa `Borrowed` kaynağı oku; SHA-256, format, istatistik; indeksli buffer'lar; geçmişi sıfırla | S16 (okuma S15'te de kullanılabilir) |
| `map_doc_snapshot(root, doc_id)` | Yeniden yükleme/geri yükleme sonrası tam buffer + durum | S16 |
| `map_doc_brush_begin/step/end` | Yükseklik/yumuşat/düzle fırça adımı; yalnız değişen köşe z'leri döner; `end` tek Geçmiş adımı | S16 |
| `map_doc_paint(root, doc_id, req)` / `map_doc_fill` | Doku boya adımı; doldur (isteğe bağlı `dry_run` önizleme sayısı) | S16 |
| `map_doc_undo/redo` | Arazi Geçmiş adımı; değişen köşe/yüz tampon parçaları + `revision` | S16 |
| `map_doc_clear_redo` | Ön yüz yeni düzenlemesinde Rust redo yığınını temizle | S16 |
| `map_doc_preflight(root, doc_id, plan)` | Kaydetmeden önce doğrulama + `SavePlan` (hedef, yedek yolu, fark özeti, uyarılar); hiçbir şey yazmaz | S16 |
| `map_doc_save(root, doc_id, plan_token)` | Planı uygula: TOCTOU → yedek → atomik yaz → doğrula → `saved_revision`; `plan_token` preflight'tan | S16 |
| `map_doc_reload/backups_list/backup_restore` | Diskten yeniden yükle; yedek listesi (tarih, boyut, SHA-256, köşe/yüz); atomik geri yükleme | S16 |
| `map_doc_generate_preview/commit` | Prosedürel önizleme (tek-uçuş birleştirmeli) / üretilen taslağı oturuma al (S17) | S17 |
| `map_upsert_party_uw` (genişletilmiş) | `direction` + değişen alanlar; canonical doğrulama + TOCTOU + yedek | S15 |
| `map_delete_party_uw`, `map_scaffold_location_asset`, `map_zones_export_uw`, `ensure_main_import_inner` | Aynı güvenli yazma hattı (yedek, TOCTOU, yedekli silme); `main.uw` yalnız açık "Importları Eşitle" ile | S15/S16 |

**C. Ön yüz durumu (`index.tsx` + yeni alt modüller):**
- `session`: `docId`, `sourceKind`, `sourcePath`, `dirty`, `revision`, `savedRevision`, `history` etiketleri, `stats`.
- `tool`: `select | height | paint | fill | smooth | place | polygon | circle | route` (+ P1 `vertex | face`); `viewMode`: `2d | 3d`.
- `brush`: `{ radius, strength, mode, flattenTarget?, levelCap: {kind, value?}, waterScope, staticWater, falloff, terrainCode, variantMode, variant, brushActive }`.
- `view`: `{ zoom/scale, center, miniMap: { size, textured, open }, showWireframe, showSettlements, showZones, ... }`.
- Parti/bölge taslakları: mevcut `drafts`, `zones`, `savedZonesJson`, `selectedKey`, `baseSelectedId`, `selectedZoneId`, `rightTab` korunur; `drafts` parti başına `direction` ve `name/icon` değişikliklerini de taşır (ya da alan bazlı `dirtyFields`).
- **Massive panel bölünmesi:** 2.434 satırlık `index.tsx` çekirdek tuval kalır; `mapDoc.ts` (komut çağrıları/tipler), `useMapHistory.ts`, `useMapBrush.ts`, `MapMinimap.tsx`, `MapBrushBar.tsx`, `MapSaveDialog.tsx`, `MapBackupDialog.tsx`, `MapGenerateDialog.tsx` (S17) ayrı dosyalara önerilir. Mevcut `PartyInspectorCard`/`MapLayersPanel` genişletilir; `MapTerrain3D` düzenleme olayları ve seçim/tutamaç çizer.

**D. Çalışma alanı dosya düzeni:**
```text
<proje>/
  map.txt                              # hedef (yalnız kök; S16 yazıcısının tek yazma hedefi)
  features/map_parties.uw              # mevcut yeni partiler
  features/map_overrides.uw            # mevcut override'lar (direction dâhil)
  features/map_icons.uw ...            # mevcut iskeletler
  .uw-studio/
    map_zones.json                     # mevcut (version denetimi + yedek + bozuk dosya koruması eklenir)
    map_recipe.json                    # S17 üretim tarifi (seed, boyut, parametreler, sürüm)
    backups/
      manifest.json                    # [{ id, originalRel, kind, createdAt, sha256, bytes, reason, vertices?, faces? }]
      map/20261219-153012-map.txt      # map.txt yedekleri (varsayılan son 10)
      files/20261219-153012-map_parties.uw   # diğer harita dosyaları (varsayılan son 10/dosya)
```

---

### 4.13 `map.txt` güvenli yazım sözleşmesi (S16 — zorunlu)

#### 4.13.1 Kayıpsız model ve katı ayrıştırıcı
- **Biçim (kanıt):** İlk satır köşe sayısı; her köşe `x y z`; yüz sayısı; her yüz altı sayı `arazi_türü ? 3 k1 k2 k3` `[KOD] docs/bilgi/harita.md:4`; Native 1,6 MB / 20.791 köşe / 41.387 yüz `[DENETİM] harita.md:198`; `nVerts` alanı nedeniyle çokgen satırı teorik olarak mümkündür `[DENETİM] harita.md:190`.
- **Satır-token koruması:** Her satır `raw` (özgün baytlar, satır sonu dâhil) + ayrıştırılmış alanlar + her token'ın ham metni olarak saklanır. Değişmeyen satır **hiç yeniden biçimlenmez**. Değişen satırda yalnız değişen token yeniden yazılır; özgün ayırıcılar (boşluk/tab) ve diğer token'lar korunur. Böylece `yaz(oku(x)) == x` her geçerli dosyada bayt-bayt garantidir; düzenle→geri al→kaydet de özgün token'lar geri yüklendiği için bayt-bayt aynıdır.
- **Değişen sayı biçimi:** Yeni z / yeni `terrain_raw` için `f32`'nin en kısa birebir-geri-okunur ondalık gösterimi (Rust `f32::to_string` / `ryu` benzeri; örn. 3.25 → `3.25`); bilimsel gösterim üretilmez; `-0.0` → `0` normalize; ayrıştırınca aynı `f32`'ye döndüğü test edilir. Yüz türü tamsayı ondalık yazılır.
- **Hata = sert hata (asla tahmin/atla yok):** UTF-8 değilse `from_utf8_lossy` yok, hata; başlık sayısı geçersiz/çok büyük (güvenlik tavanı, örn. 5.000.000 köşe / 10.000.000 yüz; makul ölçüde ayarlanır); köşe satırında 3'ten az/çok token ya da ayrıştırılamayan/NaN/sonsuz sayı; yüz satırında eksik/fazla token, `nverts < 3`, indeks sayısı `nverts`'ten farklı, `indices` köşe aralığı dışında, `terrain_raw`/`second_raw`/`nverts_raw` negatif veya tamsayı değil, yüz sayısı başlıkla uyuşmuyor (EOF erken), son yüzden sonra boş olmayan artık bayt → **satır numaralı Türkçe/İngilizce hata, düzenleme kapalı**. (Eski gevşek okuyucu yalnız görüntüleme için yedek yol olarak kalır; yazma asla ondan beslenmez.)
- **Çokgenler (`nverts > 3`):** Ayrıştırılır, tüm indeksleri ve ham satırı korunur; yükseklik fırçası köşe z'sini güncelleyebilir (biçim değişmez); doku boyası tüm yüzün `terrain_raw`'ını değiştirir; kenar komşuluk tablosu tüm kenarlar için kurulur. `nverts != 3` yüzler için "üçgen olmayan yüz" bilgi rozeti. P0'da yeni çokgen eklenmez/silinmez (satır sayısı sabit kalır → biçim garantisi basitleşir).
- **İkinci alan:** `second_raw` ham saklanır, hiçbir düzenleme onu değiştirmez; bilinmeyen anlamı yazıcıyı bağlamaz.
- **Biçim sonu:** BOM (varsa) korunur; her satır kendi satır sonunu (CRLF/LF/CR) korur; son satırdan sonra satır sonu yoksa yokluğu korunur; karışık satır sonları bile korunur (P0'da satır eklenip silinmediği için mümkün). P1'de satır ekleme gerekirse dosyanın baskın satır sonu kullanılır.

#### 4.13.2 Hedef kuralı — yanlış dosyaya asla yazma
- **Varsayılan ve tek yazma hedefi:** `<workspace>/map.txt` (kök). `find_map_txt`'in bulduğu `build/map.txt`, `Modules/Native/map.txt`, kardeş `Native`, Steam/GOG yolları **salt okunur ödünç kaynaktır** `[KOD] map_terrain.rs:17-82`.
- **Ödünç kaynak:** Üst çubukta kalıcı turuncu bant: `Native'den ödünç: <görünen yol> — düzenlemek için Projeme Kopyala`; arazi düzenleme araçları kapalıdır; [Projeme Kopyala] dosyayı bayt bayt `create_new` (hedef varsa hata, asla ezmez) ile `<workspace>/map.txt`'ye kopyalar, oturumu yeniden açar, kaynağı `Project` yapar. Kopyalama öncesi hedefte zaten `map.txt` varsa kullanıcıya hangisinin kullanılacağı sorulur (mevcut dosya ezilmez).
- **Yol güvenliği:** Hedef `canonicalize` edilir; çalışma alanı kökü dışına çıkan, `Module_system 1.171/`, `build/`, oyun kurulum yolları ve sembolik bağlantı/reparse noktalarıyla dışarı taşan yollar reddedilir (`platform::ensure_write_allowed` yalnız kiti engeller `[KOD] platform.rs:133-172`; harita yazıcısı ayrıca kendi kök-kapsama denetimini yapar). "Farklı Kaydet" P1'dir; eklenirse yine kullanıcının açıkça seçtiği, kit dışı ve yazılabilir yol olmalıdır.
- **Kaynak görünürlüğü:** Üst çubuk + durum satırı her zaman gerçek kaynak/hedef yolunu ve `Native'den ödünç` / `proje/map.txt` etiketini gösterir (bugünkü `source_path` gizliliği `[DENETİM] harita.md:193` kapanır).

#### 4.13.3 TOCTOU ve eşzamanlılık
- Açılışta dosya baytları okunur; `sha256`, boyut, `modified` saklanır. Kaydetme öncesi dosya yeniden okunur; `sha256` (ve boyut) eşleşmezse **yazma iptal**, diyalog: "Dosya dışarıdan değişti. Yeniden yükle (kaydetmediklerin kaybolur) / Yine de oku ve birleştir (P1; P0'da yok)". Kullanıcı zorla ezemez.
- Çalışma alanı başına tek yazma kilidi (`MapSession` `busy`); arka planda derleme `uw build` çalışırken `map.txt` yazımı engellenir/uyarılır (`build/map.txt`'ye yazılmadığı için çakışma proje kökünde olmaz; `uw build` proje kökünden okur). Yazma penceresi kısa; kontrol `rename`'ten hemen önce tekrarlanır. Süreç dışı bir düzenleyicinin tam kontrol-ile-rename arasında yazması OS kilidi olmadan tamamen elenemez — bu artık risk bilinçli kabul edilir ve kayıt sonrası hash doğrulaması yakalar.
- Kaydetme sonrası dosya yeniden okunur, `sha256` yeni içerikle eşleşir, katı ayrıştırıcıdan geçer; başarısızsa hata + yedekten geri yükleme önerisi. Başarıda `source.sha256` güncellenir, `saved_revision = revision`.

#### 4.13.4 Yedek ve geri yükleme
- **Yer:** `.uw-studio/backups/` + `manifest.json`; her yedek özgün baytların aynısıdır (yeniden biçimlenmiş metin değil). `map.txt` için son 10 yedek (ayarlanabilir), diğer harita dosyaları için dosya başına son 10. Ad: `<UTC zaman damgası>-<dosya adı>` (çakışmada `-1`, `-2`); manifest alanları: `id, originalRel, kind, createdAt, sha256, bytes, reason ("save" | "pre_delete" | "pre_restore" | "zones_corrupt_reset"), vertices?, faces?`.
- **Yazmadan önce:** Mevcut `map.txt` (varsa) aynı klasöre geçici dosyaya kopyalanır (`write_file_atomically` ile), `sha256`'sı okunan kaynakla karşılaştırılır; yedek yazılamaz/doğrulanamazsa **kaydetme başlamaz**. Yedek manifest'e eklenir (manifest de atomik yazılır; manifest yazımı başarısızsa yedek dosyası yine durur, sonraki açılışta taranabilir).
- **Geri yükleme UI'si ("Yedekler"):** Sol çubuktaki Yedekler düğmesi / menü: liste (dosya, tarih, boyut, köşe/yüz, neden, SHA-256 kısaltması); seçilince "Bu yedeği geri yükle" → mevcut hâl önce `pre_restore` yedeği alınır → yedek atomik yazılır → oturum yeniden yüklenir (Geçmiş temizlenir, kullanıcı bilgilendirilir). Diskteki dosya dışarıdan değiştiyse onay diyaloğu farkı söyler. `map_zones.json` ve `.uw` harita dosyalarının yedekleri de aynı listede görünür; geri yükleme atomik + TOCTOU kontrolüyle yapılır.
- **Silme:** P0'da parti silme önceden `pre_delete` yedeği alır (dosya düzeyinde); silme yalnız hedef kaydın satırlarını çıkarır, global `\n\n\n` sadeleştirmesi kaldırılır `[KOD] map_zones.rs:1165-1168`. Kullanıcının ilgisiz biçimlendirmesi korunur.

#### 4.13.5 Atomik yazma
- `platform::write_file_atomically` kalıbı (`platform.rs:198-235`): aynı klasörde `create_new` benzersiz geçici dosya (`.map.txt.uw-studio-<pid>-<n>.tmp`), `write_all`, `sync_all`, `close`, `rename` hedefin üzerine; herhangi bir adım hata verirse geçici dosya silinir, özgün dosya hiç değişmez. Hedef asla yerinde kısaltılmaz/açılmaz. Başarıda ek doğrulama okuması (§4.13.3). Windows'ta dizin girdisi fsync'i `std` ile garanti edilemez; dosya içeriği `sync_all` + rename atomikliği ile korunur (mevcut Studio yazımlarıyla aynı sınır).
- **Neden kendi başına yetmez:** `write_file_atomically` TOCTOU/yedek/doğrulama içermez; bunlar yazıcı sarmalayıcısında `map_io.rs` `safe_write_text` içinde sırayla uygulanır (`preflight → hash kontrol → yedek → atomic → post-verify → manifest`).

#### 4.13.6 Kaydetme öncesi doğrulama ve özet diyaloğu
- **Aday metin bellekte üretilir**, disk yazılmadan önce katı ayrıştırıcıyla yeniden okunur: köşe/yüz sayıları başlıkla eşit; tüm indeksler `0 <= i < vertex_count`; tüm koordinatlar sonlu; `nverts >= 3`; `terrain_raw` her yüzde kit kodlarından (0–5, 7–13) ya da **kaynak dosyada aynı yüzde zaten var olan** ham değerden (varyantlı / 15) geliyor. Yeni boyanmış yüzde kit dışı değer = sert hata.
- **Anlamsal fark (eski model ↔ yeni model):** değişen köşe sayısı (z), en düşük/en yüksek z ve değişimi, değişen yüz sayısı (tür geçiş tablosu örn. "142 Ova → Orman"), orman yüzü sayısı, arazi türü dağılımı. Parti değişiklikleri: taşınan/döndürülen/adı-ikonu değişen parti sayısı; bölgeler: eklenen/değişen bölge. Dosya listesi ve her biri için hedef yol + yedeklenecek mi.
- **Uyarılar (onayla geçilir; sert hata değil):** aynı kenara 2'den fazla yüz (oyun çökmesi iddiası TME'den, `[DOĞRULANAMADI]`), sıfır alanlı üçgen, çokgen yüz (bilgi), kit dışı/`15`/varyantlı ham değer içeren dokunulmamış yüzler (bilgi + derleyici doğrulamasının bunları reddedeceği notu), orman yüzü > 4990 (bilgi, `[DOĞRULANAMADI]`).
- **Diyalog:** "Kaydedilecek dosyalar" + özet + yedek yolu + "İptal" / "Kaydet" (F5 yalnız `map.txt` için aynı diyaloğun dar hâli). P0'da her kayıtta özet gösterilir; S16 sonrası istenirse "bir daha gösterme (yalnız değişiklik yoksa)" ayarı — veri kaybı riski taşıyan durumlarda asla gizlenmez.
- **Çoklu dosya kaydı:** Önce tüm kirli hedeflerin aday metinleri hazırlanır ve doğrulanır (hiçbiri yazılmaz); hepsi geçerse dosya başına sırayla `preflight/hash/yedek/atomic/verify`. Sıra: `.uw` kayıtları (`tableSaveRecordFields` / upsert), `map.txt`, `map_zones.json` (mevcut davranış korunur). Bir dosya hata verirse öncekiler yazılmış olabilir; sonuç listesi dosya dosya "yazıldı ✓ / hata ✗" olarak gösterilir, başarısızların taslakları kirli kalır; hiçbir dosya yedeksiz/doğrulamasız yazılmaz. `UW Üret` (bölge UW) yalnız kullanıcının açık eylemiyle JSON + `.uw` yazar; `main.uw` import'u ayrı "Importları Eşitle" düğmesine taşınır (`ensure_main_import_inner` hataları artık görünür, kendiliğinden çalışmaz).

#### 4.13.7 Test matrisi (S16 kabul kapısı; bu belgede yalnız plan)
- **Birim/golden:** sentetik fixtures: LF, CRLF, karışık satır sonu, BOM'lu/BOM'suz, satır sonu olan/son satır sonu olmayan; bilimsel gösterim (`1e-3`), `+1.0`, `-0.0`, baştaki sıfırlar; ikinci alan ≠ 0; WSE2 varyantlı ham değer; `nverts = 4` çokgen; bozuk satırlar (eksik token, NaN/inf, indeks taşması, `nverts=2`, sayı uyuşmazlığı, geçersiz UTF-8) → hepsi sert hata ve satır numarası. **Değiştirmeden yaz = bayt bayt aynı**; düzenle → geri al → yaz = bayt bayt aynı; bir köşe z değiştir → yalnız o token değişir, diğer tüm baytlar aynı; yüz boya → yalnız `terrain_raw` token'ı değişir, ikinci alan ve diğerleri aynı.
- **Gerçek dosya:** `Modules/Native/map.txt` varsa yerel testte (yoksa atlanır, CI'ya gömülmez) oku → yaz → bayt eşitliği ve sayılar (20.791 köşe / 41.387 yüz) raporlanır; Native dosyası asla değiştirilmez.
- **Kesinti/TOCTOU/yedek:** rename öncesi hata benzetiminde özgün dosya bayt bayt aynı, geçici dosya silinmiş; yedek yazımı başarısızken kaydetme hiç başlamamış; kaydetme sırasında dosya dışarıdan değiştirilince iptal; yedek içeriği özgünle bayt bayt aynı ve manifest SHA-256 eşleşiyor; `restore` öncesi `pre_restore` yedeği var; izin hatasında hedef bozulmamış/geçici temiz.
- **Oyun (CHECKUP, bu görevin parçası değil; S16 sonunda sahibine):** kaydedilmiş düzenlenmiş harita Warband'da açılıyor mu; yükseltilmiş/alçaltılmış z görünüyor mu; boyanmış arazi türü görünüyor mu; `direction` döndürülen parti doğru yöne bakıyor mu; statik su açık/kapalı su köşeleri; WSE2 varyantı (yalnız WSE2 ile) `[DOĞRULANAMADI]`.

---

### 4.14 Güvenlik ve veri kaybı risk kaydı (özet)

| Risk | Nerede / kanıt | Önlem | Kanıt testi |
|---|---|---|---|
| Native/Steam/GOG `map.txt` üzerine yazma | `find_map_txt` zinciri `map_terrain.rs:17-82`; `ensure_write_allowed` yalnız kiti engeller `platform.rs:133-172` | Yalnız `<workspace>/map.txt`; ödünç bant; `Projeme Kopyala` `create_new`; kök-kapsama + symlink ret | Reddedilen hedefler birim testi + gerçek Native yolu salt okuma |
| Gevşek okuyucuyla haritayı bozma | `map_terrain.rs:162-165,224-225,455-456` | Satır/token korumalı katı model; sert hata; eski okuyucu yazıcıda kullanılmaz | §4.13.7 fixture + Native roundtrip |
| İkinci alan / WSE2 bitleri / çokgen kaybı | `map_terrain.rs:225,226-241,456` | Ham `second_raw`, `terrain_raw`, `nverts`+tüm indeksler, satır ham metni | Değişmeyen token bayt eşitliği |
| Görüntüde su z=0'ının veriye sızması | `map_terrain.rs:508-510` | Su z yalnız açık kullanıcı düzenlemesiyle değişir; Statik su varsayılan açık; görüntü kararı ile model ayrı | Su köşesi düzenlemeden kaydet → su satırları aynı |
| Yarım yazma / güç kesintisi | mevcut `platform.rs:198-235` | Geçici dosya + `sync_all` + rename; hata geçici silme; post-verify | rename öncesi hata benzetimi |
| Yedek yok / yedek bozuk | bugün hiç yok `[DENETİM] harita.md:200` | Yazmadan önce yedek + SHA-256 doğrulama; yedek başarısızsa yazma yok; manifest; Yedekler UI | Yedek hash eşitliği, restore testi |
| TOCTOU (dış düzenleyici) | yalnız `table_save_record_fields`'ta var `table_records.rs:1390-1401` | Oturum SHA-256; yazma öncesi yeniden oku/karşılaştır; oturum kilidi; tüm harita yazımlarına yay | Araya yazma simülasyonu → iptal |
| Bozuk `map_zones.json` ezilmesi / `version` | `map_zones.rs:312-335`; `index.tsx:444-455` | Yükleme hatasında `zones` yazılamaz; istenirse bozuk dosya `pre_restore` ile arşivlenip yeni boş belge başlatılır; `version != 1` uyarı/ret | Bozuk JSON + kaydet denemesi → dosya aynı |
| Panel açılışında `main.uw` değişmesi, yutulan hatalar | `index.tsx:419-427`; `map_zones.rs:476,1092,1639` | Otomatik import kaldırılır; "Importları Eşitle" açık eylem + yedek + hata görünür | Panel aç → `main.uw` değişmez testi |
| Silmede geniş `\n\n\n` etkisi | `map_zones.rs:1165-1168` | Global sadeleştirme kaldırılır; yalnız hedef blok çıkarılır; silme öncesi yedek | İlgisiz üçlü boş satırlar korunur |
| Çoklu dosya kaydında kısmi durum | `index.tsx:1515-1548` | Önce tüm adaylar doğrulanır; dosya dosya yedekli atomik; sonuç raporu; başarısızlar kirli kalır | İkinci dosya hatası simülasyonu |
| Geri al belleği şişmesi | bugün yok | Seyrek delta; 128 adım/128 MB; büyük değişimde uyarı; oturum kapanınca serbest | Sınır aşımı testi |
| Prosedürel üretimin mevcut haritayı ezmesi | `core_build_map_preset` yalnız stil başlangıcı | Üretim taslaktır; kaydet = §4.13; mevcut `map.txt` varsa açık onay + yedek | Mevcut harita varken üret+dene → dosya değişmez |
| WSE2 varyantı / `15` / çokgen doğrulayıcı reddi | `core_build_map_preset.rs:45-55,206-215` | Varsayılan üretilmez; açık kip + uyarı; dokunulmayan ham değer korunur; CHECKUP | `uw build` doğrulama testi + WSE2 oyun deneyi |
| Kenar >2 yüz, orman >4990 | TME notu `[DOĞRULANAMADI]` | Sert hata değil uyarı; oyun CHECKUP'a | Uyarı testi |
| Motor sınırı iddiası | AGENTS kural 5 | "Oyun kabul eder/etmez" denmeden önce CHECKUP | Oyunda deney |

---

### 4.15 Prosedürel harita üretimi (S17, P2)

#### 4.15.1 Amaç ve sınır
- **Amaç:** Boş bir dünyadan ya da mevcut haritayı ezmeden (açık onay + yedek) başlayıp **düzenlenebilir bir `MapDocument` taslağı** üretmek: adalar/kıtalar, dağ sıraları, vadiler, nehirler, göller, biyom/arazi türleri. Üretilen şey doğrudan dosya değil, S16 oturumuna giren kirli bir belgedir; kullanıcı fırçayla düzeltir, Geri Al kullanır, sonra güvenli yazıcıyla kaydeder.
- **Sınır:** mapgen4 yerleşim/krallık/yol/isim üretmez `[RAPOR] mapgen4.md:15-16,41,54`; biz de S17'de yerleşim/krallık/yol önermeyiz (Filroden/Azgaar veri modeli ayrı P2 araştırması, `[RAPOR] notlar/03-map.md:16-17`). Şehirler kullanıcı tarafından Seç/Yerleşim araçlarıyla yerleştirilir.
- **Çıktı ızgarası:** Düzenli `N × N` köşe ızgarası (`N` seçenekleri öneri: 65×65 = 8.192 üçgen, 97×97 = 18.432, 145×145 = 41.472 ≈ Native 41.387 yüz ölçeği `[DENETİM] harita.md:198`, özel 17–257). Satır-sıralı köşeler; hücre başına iki üçgen (tutarlı sarım yönü; hangi yönün Native ile aynı olduğu kıyas testi + oyun CHECKUP'ı ister). Dünya sınırları `(min_x, max_x, min_y, max_y)` sihirbazda girilir; varsa yüklü harita sınırları ön doldurulur. Yüzey kodları yalnız kit kodları (0–13; köprü 7 otomatik üretilmez; 15/deep water/varyant 0). Z ölçeği: deniz seviyesi 0 kabul edilir, kara `max_height` parametresine normalize edilir (oyun görünümü CHECKUP).

#### 4.15.2 Sihirbaz ve iş akışı (ASCII kroki)

```text
+-- Yeni Harita / Prosedürel Üret ---------------------------------------------+
| Tohum [12345] [🎲]   Boyut [145x145 ▼]   Dünya sınırları [X -.. ..] [Y -.. ..]|
| [x] Ada/deniz kısıtı  Deniz seviyesi [-----o----] 0.00                       |
| Kabartı [----o-----]  Dağ sıklığı [---o------]  Sırt keskinliği [---o-----]   |
| Yükselti gürültüsü: OpenSimplex2 FBm  Frekans [--o--]  Oktav [--o--] ...     |
| Nem/yağış [x] rüzgâr [---o--]  Nehir eşiği [---o---]  Erozyon [Yok ▼]        |
| [ ] Mevcut map.txt'nin üzerine üret (onay + otomatik yedek; varsayılan kapalı)|
|                                                    [Önizlemeyi Üret] [Kapat]  |
+--------------------------------------------------------------------------------+
| Önizleme: 2B / 3B düzenlenebilir taslak — fırça kısıtı: Okyanus, Sığ, Vadi, Dağ |
| [Kısıtları Temizle]  [Uygula: Taslağı Aç (düzenlenebilir)]   Seed/Parametreler kilitli |
+------------------------------------------------------------------------------------+
```

- **Akış:** Sihirbaz açılır → parametreler → "Önizlemeyi Üret" → tek-uçuş birleştirmeli async hesap (mapgen4 worker deseni `[RAPOR] mapgen4.md:20`: iş sürerken yeni parametre değişikliği tek istekte birleşir, sonuç gelince en son istek yeniden hesaplanır) → önizleme 2B/3B. Kullanıcı haritaya **kısıt fırçasıyla** müdahale edebilir (Okyanus/Sığ/Vadi/Dağ; mapgen4 araç değerleri `[RAPOR] mapgen4.md:19`): boya → yalnız kısıttan türetilen aşamalar yeniden hesaplanır; gürültü/mesafe alanı önbelleği korunur (seed değişmediyse). Kullanıcı boyadıktan sonra seed/boyut kilitlenir; "Sıfırla" kısıtları siler. "Uygula: Taslağı Aç" → üretilen belge S16 oturumuna kirli belge olarak girer (mevcut harita varsa ve üzerine yazma istenmişse ancak kayıt anında onay + yedekle dosyaya yazılır). Tarif `.uw-studio/map_recipe.json`'a kaydedilir: `{ version, seed, size, bounds, params, constraints_ref? }`; aynı tarif + aynı üretici sürümü aynı çıktıyı verir.
- **Önbellek/anahtarlar (mapgen4 dersleri):** `noise_key = (version, seed, noise params)`; `mountain_key = (seed, peak/jaggedness params)`; kısıt değişimi yalnız interpolasyon + iklim + akış + renk/biyom aşamalarını tazeler; parametre sliders'ında ağır aşamalar (gürültü, erozyon) sonuçları önbellekten gelir. `seed` ve büyük parametreler değişince eski önbellek atılır. Tüm RNG deterministik (`MapGenRng` seed'li PCG benzeri, sabit sürüm); `Math.random`/zaman yok; golden test pinli.

#### 4.15.3 Üretim hattı (Rust, öneri aşamalar)
1. **Kısıt ızgarası:** İsteğe bağlı kullanıcı boyaması (`Float32Array` benzeri `N×N` kısıt, `-1..0` su, `0..+1` kara; mapgen4 `painting.ts` fikri `[RAPOR] mapgen4.md:19`); fırça `innerRadius/outerRadius/rate` ile yumuşak karışım; kısıt yoksa nötr.
2. **Yükseklik — gürültü katmanı:** `fastnoise-lite` (MIT, öneri birincil) OpenSimplex2 + FBm: kıta/ada temeli; Ridged fraktal: dağ sıraları; Cellular/Value: plato/kıyı çeşitlemesi; isteğe bağlı domain warp. Örnekler dünya koordinatından `frekans`la ölçeklenir; `-1..1` → `0..1` normalize. `noise-rs` (MIT OR Apache-2.0) aynı parametrelerle aday/yedek sağlayıcı olarak karşılaştırılır (§4.15.5); üretimde tek sağlayıcı kalır.
3. **Kısıt harmanı + dağ mesafesi:** mapgen4 fikri: dağ tepe noktalarından (Poisson/ızgara+seed) öncelik kuyruklu mesafe alanı; `mountain_sharpness`, `hill_height`, `jaggedness`, `noisy_coastlines`, `ocean_depth` parametreleri `[RAPOR] mapgen4.md:21-24`; kullanıcı kısıtı bilinear yayılıp ağırlıkla harmanlanır. (mapgen4'ün dual-mesh/Voronoi'si kopyalanmaz; fikirler düzenli ızgaraya uyarlanır.)
4. **Erozyon (opsiyonel parametre):** Termal ve hidrolik erozyon fikirleri; aday crate `symbios-ground` (MIT, `=0.4.2`, 44 test, `libm` determinizm + FNV-1a golden kalıbı `[RAPOR] symbios-ground.md:21-27,30-40`) veya kendi Rust implementasyonu; benchmark + golden sonrası karar. Varsayılan P0/S17 çekirdeğinde kapalı olabilir; açıldığında deterministik ve önbellekli.
5. **İklim/yağış (mapgen4 fikri):** Rüzgâr yönüne göre sıralı nem taşıma, okyanustan buharlaşma, yükseltiyle orografik yağış/yağış gölgesi `[RAPOR] mapgen4.md:22`; sıcaklık = enlem + yükselti düşüşü + hafif gürültü.
6. **Akış/nehir/göl (mapgen4 fikri):** Okyanus hücrelerinden yukarı doğru öncelik kuyruğuyla aşağı-eğim ağacı; ters sırada akış biriktirme; eşik üstü akışta nehir yatağı oyar (komşu z düşürme) ve genişlik `sqrt(flow - min_flow) * spacing * width_factor` benzeri bir fonksiyonla hesaplanır `[RAPOR] mapgen4.md:23-24`; kapalı çanaklar göl sayılır (su kodu 0).
7. **Biyom → kit arazi kodu eşlemesi:** `elevation × moisture × temperature` + orman maskesi (nem/sıcaklık gürültüsü) → 13 kit türü. Öneri tablo (S17'de oyun görünümüyle kalibre edilir): deniz/göl → `0` Su; nehir hücresi → `8` Nehir; yüksek soğuk → `4` Kar (+orman `12`); yüksek soğuk değil → `1` Dağ (+orman `9`); kurak düşük → `5` Çöl (+orman `13`); yarı kurak → `2` Bozkır (+orman `10`); nemli/ılıman düz → `3` Ova; nemli/ılıman orman → `11` Orman. `7` Köprü asla otomatik değil. Yeni yüzlerde varyant yoktur (`terrain_raw = kod`).
8. **Izgara → `MapDocument` taslağı:** `N×N` köşe -> `2*(N-1)^2` üçgen; z = normalize yükseklik × `max_height`; tüm yüzler kit kodu; istatistik (min/max z, tür dağılımı, nehir/orman sayısı); oturuma kirli belge olarak aktarılır. Kaydetme yalnız §4.13 akışıyla.

#### 4.15.4 Test ve kabul (S17)
- **Determinizm golden'ı:** sabit `(seed, size, params)` → yükseklik ızgarasının FNV-1a/SHA özeti ve küçük örnek matrisi sabit; iki kez üretim aynı; farklı seed farklı. `fastnoise-lite`/`noise-rs` sürüm pinleri (`=1.1.1`, `=0.9.0`) golden'ları kırar; sürüm yükseltimi bilinçli golden güncellemesi ister (`[RAPOR] fastnoiselite.md:32,44`; `noise-rs.md:39,45`).
- **Özellik testleri:** köşe/yüz sayıları formülle uyumlu; tüm indeksler aralıkta; tüm koordinatlar sonlu; tüm yüz kodları kit kümesinde (0–5, 7–13; 15/6/varyant yok); `validate_map_text` üretilen metni kabul ediyor (bu, oyunun kabul ettiği anlamına gelmez — CHECKUP ayrı); kıyı/nehir eşikleri sayıları; kısıt boyama → yalnız beklenen aşama değişiyor (önbellek testi); aynı tarif → aynı harita.
- **Performans:** 145×145 grid için üretim süresi hedefi ölçülür ve raporlanır (donanım/bulut farkı belirtilir; bu belgede ölçüm yok).
- **CHECKUP:** üretilen harita oyunda açılıyor mu (üçgen sarım yönü, z ölçeği, nehir kodu 8 görünümü, deniz seviyesi, AI yol bulma performansı); üretilmiş dünya oynanabilir mi. Bunlar sahibinin oyun deneyine kadar "kesin" sayılmaz.

#### 4.15.5 Lisans, atıf ve bağımlılık kararı

| Bileşen | Lisans (kanıt) | S14/S17'de kullanım | Atıf / yükümlülük |
|---|---|---|---|
| **fastnoise-lite** (`fastnoise-lite` crate 1.1.1) | MIT — `[RAPOR] fastnoiselite.md:9,25-27`; `Rust/Cargo.toml` `license="MIT"`; `1.1.1` (2024-03-05) | **Öneri: birincil gürültü sağlayıcısı**; `fastnoise-lite = "=1.1.1"` sabit pin; varsayılan `std`+`f32` (f64 açılırsa `std`/`libm` ayrıca açılmalı `fastnoiselite.md:18,45`); OpenSimplex2/Perlin/Value/Cellular + FBm/Ridged/PingPong + domain warp; Rust crate'te test yok → kendi golden'ımız `fastnoiselite.md:20,44` | `THIRD_PARTY_NOTICES.md`'ye MIT telifi (Jordan Peck + contributors) ve kaynak bağlantısı; README Credits'teki OpenSimplex2 (KdotJPG) / CubicNoise (jobtalle) atıfları korunur `fastnoiselite.md:25-27` |
| **noise-rs** (`noise` crate 0.9.0) | MIT OR Apache-2.0 — `[RAPOR] noise-rs.md:9,24-28`; `LICENSE-MIT` + `LICENSE-APACHE`; son commit 2025-02-14 | **Aday/bake-off:** `noise = "=0.9.0"` pin; Fbm<OpenSimplex>/RidgedMulti/Worley/Billow + birleştiriciler; seçilmezse bağımlılık eklenmez. Kaynak `open_simplex.rs` Simplex/SuperSimplex'in patent yüklü olabileceğini not eder `noise-rs.md:18,48` → tercih OpenSimplex/Perlin/Value/Worley, hukuki görüş değil | Seçilirse `THIRD_PARTY_NOTICES.md`'ye çift lisans + "Copyright (c) 2017 The Noise-rs Project Developers"; `Cargo.toml` `"Apache-2.0/MIT"` SPDX uyumsuzluğu not edilir `noise-rs.md:47`; ikinci sağlayıcı üretimde tutulmaz `noise-rs.md:35` |
| **mapgen4** (redblobgames/mapgen4) | Apache-2.0 — `[RAPOR] mapgen4.md:9,28-33`; kök `LICENSE` + dosya başlıkları + README; `package.json`'da `license` yok (metadata boşluğu, kanıt LICENSE); son commit 2026-12-08; README `unmaintained` | **Fikir/referans:** kısıt boyama + tek-uçuş worker birleştirme + önbellek anahtarları + dağ mesafesi + yağış + aşağı-eğim/akış/nehir + biyom colormap. **Seçili kod portu (tercih: Rust'ta bağımsız yazım; saf fonksiyonlar doğrudan port edilirse):** Apache §4 yükümlülükleri: `LICENSE` kopyası taşınır, `Copyright 2017/2018/2023 Red Blob Games <redblobgames@gmail.com>` atfı kaynak/commit'te korunur, değiştirilen dosyalar belirtilir, NOTICE varsa taşınır (klonda NOTICE görülmedi). TypeScript/WebGL2 doğrudan Studio bağımlılığı olarak eklenmez; JS build çalıştırılıp referans üretilirse 3. taraf npm lisansları (Delaunator ISC vb.) ayrıca listelenir — bu tasarımda gerekmez `mapgen4.md:28-33` | `THIRD_PARTY_NOTICES.md`'ye Apache-2.0 + atıf + değişiklik notu (kod alınırsa; yalnız fikir alınsa da teşekkür notu önerilir) |
| **symbios-ground** (`=0.4.2`) | MIT — `[RAPOR] symbios-ground.md:9,30-33`; 44 test, `libm` determinizm, FNV-1a golden | **Opsiyonel erozyon adayı** (S17 `Erozyon` parametresi); benchmark + golden sonrası karar; yan bağımlılıkları (`libm`, `rand`, `rand_pcg`, `serde`) eklemeden önce `Cargo.lock` teyidi `symbios-ground.md:33` | Seçilirse `THIRD_PARTY_NOTICES.md`'ye MIT + "Copyright (c) 2026 TheJanusStream" |
| **cartographer** | Lisans yok [RAPOR] cartographer.md:9 | Yalnız davranış/format/kısayol referansı (bu belgede kod yok) | Kod kopyalanmaz/çevrilmez `cartographer.md:25-27` |
| **TME** | Kapalı/eski araç | Yalnız UX/özellik/kısayol referansı | Kod yok |
| **three.js** | MIT; zaten Studio bağımlılığı `^0.187` `[DENETİM] genel_yapi.md:93` | Mevcut 3B motor; yeni paket yok | Mevcut bildirim |
| **sha2** (öneri) | MIT OR Apache-2.0 (yaygın Rust crate) | S16 SHA-256 TOCTOU/yedek doğrulaması için `studio/src-tauri` bağımlılığı adayı; mevcut bağımlılıkta hash varsa o kullanılır | Eklendiğinde `THIRD_PARTY_NOTICES.md`/`cargo deny` kapsamına girer |

> **Uygulama notu (S14 dışı):** Bu görev yalnız bu belgeyi ve `docs/HARITA.md` satırını değiştirir; `THIRD_PARTY_NOTICES.md`, `Cargo.toml`/`Cargo.lock`, `studio/package.json` **değiştirilmedi**. Lisans girdileri S17 bağımlılık PR'ında (ve `sha2` S16'da) eklenmelidir; B03 `cargo-deny`/`cargo-about` işiyle uyumlu olmalıdır.

---

## 5. Geçiş planı (S15 → S16 → S17) — eski kullanıcı ne görür?

### 5.1 İş paketleri (görev bankası sırasına göre; banka değiştirilmedi)

**S15 [Y] P0 — Harita Atölyesi: parti düzenleme araçları (ALAN: studio-harita; ÖNCE: S14 onayı)**
1. **Ön koşul/belge:** `direction` birim testi (kayıt → kit `bearing ≈ radyan(90°)`); `.uw-studio/backups` yedek servisi + manifest + SHA-256 (map.txt dışındaki harita dosyaları için de); `map_zones.json` bozuk/`version` koruması; `main.uw` otomatik import'un kaldırılıp "Importları Eşitle" düğmesine bağlanması (hata görünür).
2. **Backend:** `map_upsert_party_uw` genişletme (`direction`, opsiyonel alanlar, canonical doğrulama, TOCTOU, yedek); `map_delete_party_uw` `\n\n\n` sadeleştirmesini kaldırma + `pre_delete` yedeği; `map_scaffold_location_asset` / `map_zones_export_uw` / `ensure_main_import_inner` aynı güvenli yazma hattı + TOCTOU + yedek; yeni yedek listele/geri yükle komutları (harita dosyaları).
3. **Frontend:** 3B zemine oturtmalı sürükleme + `G`; 2B yakalama; döndürme tutamacı + `[`/`]` + Özellik'te derece alanı; ikon ailesi/glif + renk + ipucu + panel önizlemesi + `+/-` aynı aile döngüsü; `Enter`/çift tık hızlı adlandırma; Native için "Projede Ez ve Düzenle" (konum, yön, ad, ikon, krallık, menü hangisi değiştiyse) onayı; `Y` yerleşim gizleme; `●` kirli rozeti ve "Yedekler" diyaloğu.
4. **Kabul:** Mevcut `tsc --noEmit` + `cargo test -p uw-studio` ilgili testleri; yeni Rust birim testleri: yönlü `new`/`override` üretimi ve `uw_core::parse`; TOCTOU iptali; silmede biçim korunması; bozuk zone JSON'un ezilmemesi; panel açılışının `main.uw`'yu değiştirmemesi. Gerçek Studio penceresinde parti taşı/döndür/kaydet ve oyunda bir partinin yönünün doğru görünmesi CHECKUP adayıdır (kod + oyun kanıtı ayrı).

**S16 [Y] P1 — Harita Atölyesi: arazi düzenleme ve `map.txt` yazımı (ALAN: studio-harita; ÖNCE: S15)**
1. **`map_io.rs`:** Kayıpsız satır/token modeli + katı ayrıştırıcı + satır-token yazıcı + fark/istatistik + SHA-256; §4.13.7 fixture/golden/kesinti testleri **önce** (AGENTS kural 1: kaydetme akışı değişiyorsa önce test).
2. **`map_doc.rs`:** `MapSession`, snapshot, oturum kilidi, `EditDelta`/Geçmiş sınırları, `preflight_save`/`save`, yedek/geri yükleme, ödünç kaynak + `Projeme Kopyala`.
3. **`map_brush.rs`:** XY uzamsal indeks, fırça çekirdeği (Yükselt/Alçalt/Düzle/Yumuşat), seviye tavanı, su kapsamı + statik su maskesi; doku boya + kenar komşuluk BFS doldurma + orman sayacı; tek-uçuş step birleştirme; kirli buffer güncelleme.
4. **Frontend:** 2B/3B ortak oturum bağlama; araç çubuğu H/T/F/S + fırça çubuğu; 2B tel kafes (`W`); mini harita (`Space`, 4 boy, 2 mod); Yedekler + Kaydet özet diyaloğu + `F5`/`F6`; geri al/yinele araç çubuğu + kısayollar; durum satırı + ödünç bandı + kaynak yolu.
5. **P1 adayları (ayrı yapım maddesi önerilir; S15–S17'nin çekirdeği değil):** gerçek doku/karışım shader'ı (`F4`), ağaç/ışık/gölgeleme, BRF ikon mesh'i, Vertex/Face Edit, heightmap BMP/renk haritası/OBJ, otomatik kara-su/kıyı/inceletme, kamera sınırı/`module.ini` eşleme, kullanıcı kısayolları, çoklu seçim/bağlam menüsü. Bunlar §5.3'te gerekçeli listelenir.
6. **Kabul:** §4.13.7 testleri yeşil; `cargo test` hedefli üniteler; `tsc --noEmit`; gerçek Studio'da `map.txt` düzenle-kaydet-yeniden yükle; Native roundtrip (yerelde Native varsa); oyun CHECKUP'ı S16 sonunda sahibine.

**S17 [Y] P2 — Harita Atölyesi: prosedürel harita üretici (ALAN: studio-harita; ÖNCE: S16)**
1. `map_gen.rs`: sabit sürüm, seed'li RNG, gürültü sağlayıcı sarmalayıcı (`fastnoise-lite = "=1.1.1"`, MIT atıf), dağ mesafesi, iklim/akış/nehir, biyom→kit kodu, erozyon (opsiyonel), kısıt harmanı, önbellek anahtarları; `map_gen_preview/commit` + tek-uçuş istek birleştirme.
2. Frontend: "Yeni Harita / Prosedürel Üret" sihirbazı, kısıt fırçası (Okyanus/Sığ/Vadi/Dağ), önizleme 2B/3B, `map_recipe.json`, "Uygula" → kirli taslak → §4.13 kaydı.
3. Lisans: `THIRD_PARTY_NOTICES.md` + (kod alınırsa) Apache atıf/değişiklik kaydı; `noise-rs` bake-off raporu tek sağlayıcı kararı; golden determinizm + özellik testleri.
4. **Kabul:** §4.15.4 testleri; aynı seed→aynı harita; üretilen metin `validate_map_text`'ten geçiyor; mevcut harita onaysız/yedeksiz değişmiyor; oyun CHECKUP'ı.

### 5.2 Eski panel kullanıcısı ne görür (geriye uyumluluk)

| Eski davranış | Yeni davranış |
|---|---|
| Harita paneli açılınca `main.uw`'ya eksik import'lar sessizce eklenir (`index.tsx:419-427`) | **Değişir (bilinçli):** panel açmak dosyaya dokunmaz; üst çubukta "Importları Eşitle" düğmesi hangi import'ların ekleneceğini söyler, hata görünür. |
| Proje partisini 2B'de sürükle → `Kaydet (N)` | Aynı; ayrıca 3B'de sürükleme, `G`, döndürme, yakalama, 3B/2B anında ortak seçim. `Kaydet` artık önce doğrulama/özet diyaloğu gösterir, her dosyadan önce `.uw-studio/backups` yedeği alır. |
| Native seçilince yalnız "Projede Ez" (koordinat) | "Projede Ez ve Düzenle": konum + yön + ad + ikon vb. değişen alanlar birlikte override'a yazılır; yine açık onay. |
| V/N/P/C/R, Enter/Esc/Backspace, 2B pan/zoom, 3B OrbitControls, sol panel katman gözleri, bölge analitiği, "UW Üret" | Aynen korunur (kısayollar 2B'ye ek 3B'de de çalışır; çakışan yeni tuşlar `T/Y/P/B/R` §3.3/§4.5'te çözüldü). |
| Bölge JSON bozuk → hata bandı → kaydet bozuk dosyayı ezebilir | Bozuk JSON yüklenince bölgeler kilitsiz açılmaz; kaydetme engellenir; "Bozuğu yedekle ve sıfırdan başla" açık seçenek (önce yedek). |
| Bölge silme/ekleme dışında geri al yok | Tüm harita düzenlemeleri `Ctrl+Z`/`Ctrl+Shift+Z` + araç çubuğu; kaydetme yığını silmez. |
| `map.txt`'yi yalnız arka plan görüntüsü/iğne zemini olarak görür; hangi dosyadan geldiğini bilmez | Üst çubuk gerçek kaynağı/hedefi gösterir; Native'den ödünçse turuncu bant + "Projeme Kopyala"; proje `map.txt`'si düzenlenebilir. |
| 3B "Tel Kafes" düğmesi | Aynı düğme + `W`; 2B'de de çalışır. Yeni mini harita sağ üstte; `Space`. Yeni araçlar H/T/F/S sol çubukta. |

### 5.3 Kapsam dışı bırakılanlar / sonraki dalga (yapılmadı, nedeni)

> Bu bölüm S15–S17'nin **yapmayacağı** değil, bu tasarımın S15–S17 çekirdeğine sığmayan TME/olgun araç özelliklerini gerekçesiyle listeler; her biri aynı veri modeli (`MapDocument`) ve fikirleri üzerine ayrı yapım maddesi olarak eklenebilir. "Basitlik için yapılmadı" değil; ya **motorun oyun deneyiyle kanıtlanması** ya **üçüncü taraf lisans/biçim işi** ya da **ayrı ürün yüzeyi** gerekir.

| Yapılmayan (bu dalgada) | Neden / gereken | Öneri |
|---|---|---|
| Karışım/blending (`F4`), gerçek 14 doku, ağaçlar (`F12`), ayarlanabilir güneş/gölgeleme | Warband arazi dokuları/DDS hattı ve render görünümü oyun deneyiyle kalibre ister; S16 P0 sabit paletle işlevsel düzenlemeyi sağlar | S16 sonrası P1: `ShaderMaterial` + doku atlası; DDS hattı (S24) ile birleşir |
| Vertex / Face Edit, weld, klon, sil, incelet, yüz ölçekleme | Yüz ekle/sil `map.txt` satır sayısı değiştirir (kayıpsız modelin ekle/sil kipe geçmesi) + kenar >2 yüz/çökme riski oyun CHECKUP'ı ister | P1 ayrı yapım: `MapDocument` satır ekle/sil + komşuluk indeksleri + weld/klon komutları; önce oyun deneyi |
| Heightmap BMP / `-c.bmp` renk haritası / OBJ-MTL içe-dışa | Biçim dönüştürücüler ayrı iş (renk paleti eşlemesi, OBJ materyal adı `plain_2`/WSE2, UV); P0'da map.txt güvenliği öncelik | P1: `F7/F8` + BMP içe/dışa; cartographer davranışı referans, kod yok |
| Otomatik kara/su (`Ctrl-F`), kıyı yumuşatma (`Ctrl-S`), inceletme (`Ctrl-T`), otomatik dokulama | Kısayollar Studio Kaydet (`Ctrl+S`) ve olası arama (`Ctrl+F`) ile çakışır; algoritmalar TME'de kapalı, bizde sıfırdan tasarlanır (kıyı yumuşatma, Laplacian/BFS) | P1 menü/palet komutları (kısayolsuz; kullanıcı atayabilir) |
| Kamera sınır düzlemleri / `module.ini` `map_min_x…` | Oyunun sınır davranışı ve `module.ini` yazımı ayrı dosya riski (yedek + açık onay ister); S16 P0 yalnız `map.txt` yazar | P1: `module.ini` fark diyaloğu + açık onaylı yazım; oyun CHECKUP'ı |
| Çoklu seçim, bağlam menüsü, kısayol özelleştirme, tarama/tema | Ergonomi; S04 kısayol omurgası ve tek komut kaydıyla birleşir | P1 (S04 sonrası) |
| Gerçek BRF `map_icon` mesh render'ı (3B) | BRF dokusu/malzemesi/ölçek eşlemesi ve performans; P0 aile/glif görünümü düzenleme geri bildirimini verir | P1: `parse_brf_mesh` önbelleği + iğne modeli; oyun görünümü CHECKUP |
| Yerleşim/krallık/yol/isim önerisi (Filroden/Azgaar) | mapgen4 kapsamaz; arazi uygunluğu + parti şablonları + kullanıcı kilidi veri modeli ayrı ürün kararı | P2 araştırma + ayrı tasarım; S17 yalnız arazi |
| `fastnoise-lite` dışı ikinci gürültü sağlayıcısını üretimde tutmak | Tedarik/derleme yüzeyi; golden test karmaşası | Bake-off sonrası tek sağlayıcı; `noise-rs` yalnız değerlendirme adayı |
| Native `.txt`/`parties.txt` doğrudan düzenleme | UW felsefesi: `.uw` kaydı/override üretimi; `parties.txt` motora derleme çıktısıdır (TME'nin aksine) | Yapılmaz; gerekçe: UW override + kayıt güvenliği |

---

## 6. Açık sorular, doğrulanamayanlar, oyun CHECKUP adayları

**Tasarım kararı bekleyen açık sorular (onay aşamasında netleşmesi iyi olur):**
1. **Yedek yeri/adı:** Öneri `.uw-studio/backups/` + manifest (mod paketine karışmaz, `git status`'u kirletmez mi? `.uw-studio` zaten proje-yerel; `.gitignore` dışıysa görünür). Alternatif cartographer gibi `map.txt.OLD-…` — bu belge `.uw-studio`'yu öneriyor.
2. **Geçmiş sınırı:** Öneri 128 adım / 128 MB; sahibi daha fazlasını isterse ayarlanabilir yapılır.
3. **Varyant/`15` kipi:** P0'da varsayılan kapalı ve üretilemez; WSE2 kullanıcıları için açık seçenek + uyarı yeterli mi, yoksa `validate_map_text`'in WSE2 varyantını kabul etmesi ayrı dil/derleyici işi mi (bu tasarım derleyiciye dokunmaz)?
4. **`map_zones.json` bozukken davranış:** Öneri "kaydetmeyi engelle + bozuğu yedekleyip sıfırdan başla seçeneği"; otomatik kurtarma (JSON repair) kapsam dışı.
5. **`main.uw` otomatik import'un kaldırılması:** Kullanıcı alışkanlığını değiştirir ama sessiz dosya değişikliğini bitirir; onay istenir.
6. **3B'de döndürme tutamacı:** P0'da `[`/`]` + ok + panel sayısal alanı; sürüklemeli 3B ring P1. Yeterli mi?
7. **S16 kapsamına Smooth + Fill + seviye tavanı + statik su dâhil mi?** Bu belge TME paritesi ve "maksimum kapsam" gereği S16 P0'a dâhil etti; S15–S17 banka tanımlarıyla çelişirse Claude'un onayı belirleyicidir.

**Oyun CHECKUP adayları (S15/S16/S17 yapımı bitince, bu görevde değil):**
- `direction = 90` yazılı bir parti (override veya yeni) oyunda doğru yöne (90°) mi bakıyor? (Derece→radyan dönüşümünün kanıtı.)
- Studio'nun yazdığı düzenlenmiş `map.txt` Warband'da açılıyor mu; z değişiklikleri, yeniden boyanmış arazi türleri görünüyor mu?
- Statik su açık/kapalıyken su köşeleri; nehir kodu 8 ile oyunda nehir görünümü.
- WSE2 varyantlı ham değer (`terrain + 256*variant`) yalnız WSE2 ile; temel Warband reddediyor mu?
- Aynı kenara >2 yüz / orman yüzü >4990 / üçgen olmayan çokgen yüz oyunda sorun çıkarıyor mu (TME iddiaları bizim ağımızda doğrulanmadı)?
- Prosedürel üretilmiş 145×145 harita oyunda makul açılış süresi, z ölçeği, kıyı/nehir görünümü ve AI yol bulmayla oynanabilir mi?
- `Projede Ez ve Düzenle` ile ad/ikon/ikon+krallık/yön birlikte yazılan Native partinin oyunda görünen adı, ikonu ve yönü doğru mu?

---

## 7. Kanıt dizini (hızlı erişim)

- **Bugünkü durum / denetim:** `docs/bilgi/studio_denetim/harita.md:9-13` (hüküm), `:40-60` (TME), `:71-95` (komutlar/ön yüz/3B), `:99-138` (özellik matrisi), `:168-217` (güvenlik + sözleşme), `:221-313` (tasarım önerisi), `:317-341` (eksik listesi); `genel_yapi.md:64` (map paneli 5.414 satır/15 bağ), `:246` (#22 global geri al yok).
- **Kod:** `studio/src/panels/map/index.tsx:46,62-98,267-271,320-330,415-458,641-650,696-752,753-784,843-1016,1084-1196,1297-1308,1393-1435,1462-1484,1503-1606,1633-1729,1782-1787,2044-2107,2366-2370`; `MapTerrain3D.tsx:77-78,119-207,229-283,351-359,378-436,533-569`; `MapLayersPanel.tsx:432-708,810-1050`; `PartyInspectorCard.tsx:36,103-117,213-244,286-333,408-466,480-554,599-604,730-741`; `studio/src-tauri/src/map_terrain.rs:17-82,84-90,93-131,138-363,368-535,537-567`; `map_zones.rs:187-250,312-336,340-440,445-484,512-607,634-666,970-1022,1023-1100,1104-1178,1298-1648`; `platform.rs:133-172,181-235`; `table_records.rs:1322-1403`; `lib.rs:52-114`; `api.ts:437,466-511`; `crates/uw_cli/src/core_build_map_preset.rs:1-55,125,132-215,258-340`; `crates/uw_decomp/src/txt/records_b.rs:864-894`; `records.rs:1075-1079`; `crates/uw_decomp/tests/records_t033.rs:21-64`.
- **Kit:** `Module_system 1.171/module_parties.py:9-25` (alan listesi; direction derece); `process_parties.py:43-56` (konum/ bearing = pi/180 × party[11]); `kit-meta/records/parties.toml:19-32,115-138`.
- **Bilgi:** `docs/bilgi/harita.md:3-5` (tür kodları, Native 20.791/41.387, ikinci alan bilinmiyor); `docs/bilgi/studio_denetim/genel_yapi.md:93` (three 0.187, dockview).
- **Raporlar:** `docs/acikkaynakarastirma/repolar/cartographer.md:3-27`; `mapgen4.md:3-12,14-33,35-41,50-61`; `fastnoiselite.md:3-27,32-53`; `noise-rs.md:3-35,37-55`; `symbios-ground.md:3-40`; `notlar/03-map.md:5-20`; `ozet_studio_varlik.md:72-103,163-180`.
- **Analiz belgesi bu görevde değiştirilmedi:** Bu belge yeni tek dosyadır; `docs/HARITA.md`'ye tek satır eklendi. Başka hiçbir dosya yazılmadı; commit/push yok.
