# Studio harita editörü denetimi (S2)

**Tarih:** 2026-12-19 · **Kapsam:** `studio/src/panels/map/*`, `studio/src-tauri/src/map_terrain.rs`, `studio/src-tauri/src/map_zones.rs` ve harita yazma yolundaki `table_records.rs` / `platform.rs` / `commands.rs` (yalnız okuma; kod değişmedi, cargo koşmadı).
**Ölçü:** Thorgrim's M&B Map Editor (TME) + doğrulanan diğer olgun harita araçları; sahibinin gönderdiği iki ekran (parti seçim modu, yükseklik modu) bu alt oturumun bağlamına eklenmediği için yalnız görev metnindeki adlarıyla anıldı, içerikleri bağımsız doğrulanamadı.
**Lisans notu:** TME kapalı/eski araç, cartographer'ın lisansı yok, Bloodpass kapalı alpha; hiçbirinden kod alınmadı/kopyalanmadı. Yalnız özellik, iş akışı, kısayol ve yerleşim referansı kullanıldı (UW lisansı PolyForm-Noncommercial-1.0.0; kural `docs/acikkaynakarastirma/README.md:22-33`).

## 0. Kısa hüküm

- **Studio bugün bir arazi (terrain) editörü değildir.** `map.txt` yalnız **okunur** (2B hillshade PNG'si + 3B mesh); Studio'da veya UW derleyicisinde `map.txt` yazan bir kod yolu yoktur (`studio/src-tauri/src/map_terrain.rs:138,368`; `crates/uw_cli/src/core_build_map_preset.rs:3-5,258-293`). Derleyici yalnız mevcut proje `map.txt`'sini doğrular/kopyalar; "asla `map.txt` yazmaz".
- **Studio bugün bir yerleşim/bölge/rota düzenleme aracıdır:** proje partilerini 2B sürükleme + kaydetme, Native yerleşimi "Projede Ez" ile `override party` üretme, yeni `new party` ekleme/silme, 4 sekmeli yerleşim denetçisi (ad, krallık, ikon, menü, sahne + özel `map_icon`/`menu`/`scene` iskeletleri), poligon/daire/devriye rotası çizimi, `.uw-studio/map_zones.json` kaydı ve saf UW (`import std.geo`) dışa aktarımı.
- **Ölçülen 11 maddeden durum:** parti seç (var), taşı (2B'de var, 3B'de yok), döndür (**yok**; kit şemasında `direction` alanı var ama Studio harita paneli kullanmıyor), ikon değiştir (özellik olarak var ama haritadaki ikon görseli değişmiyor → **yarım**), ad değiştir (var), yükseklik fırçası boyut/hassasiyet (**yok**), arazi yükselt/alçalt (**yok**), doku boyama (**yok**), tel kafes (yalnız 3B görüntüleme anahtarı → **yarım**), karışım/blending (**yok**), kasabaları gizle (katman gözü → var), geri al (**yok**), mini harita (**yok**), statik su (**yok**).
- **En büyük yapısal eksik:** TME'nin 7 düzenleme modu (Height, Terrain, Terrain Fill, Selection, Vertex, Smooth, Face Edit) Studio'da yok; Studio "Kaydet" yalnız parti alanlarını ve bölge JSON'unu yazar, araziye hiç dokunmaz. Harita yapmak isteyen modcu Studio'dan çıkıp Blender/GIMP/cartographer/TME'ye gitmek zorundadır.
- **Veri güvenliği:** `map.txt` hiç yazılmadığı için bugün `map.txt` kaybı riski yoktur, ama yazıcı eklendiğinde mevcut okuyucunun gevşek ayrıştırması (`unwrap_or(0.0)`, `& 0x0F`, ikinci alanın atılması) doğrudan kullanılamaz. Studio'nun yazdığı diğer harita dosyalarında atomik yazma vardır; **yedek/geri yükleme yoktur**, `map_upsert`/`delete`/`scaffold` ve `map_zones_save`'de TOCTOU koruması yoktur, bölge JSON'u bozuksa sonraki kayıt onu ezebilir ve harita paneli açılırken `main.uw` kendiliğinden değiştirilir (`index.tsx:419-427`; `map_zones.rs:325-335,970-1100,1104-1178`).

---

## 1. Kaynaklar ve web doğrulaması (erişim: 2026-12-19)

| No | Kaynak | Adres | Durum | Ne kanıtlıyor / not |
|---|---|---|---|---|
| K1 | TaleWorlds forumu: *Thorgrim's Map Editor v0.9.0 (Updated 20/06/2008)* | Canlı: <https://forums.taleworlds.com/index.php?threads/thorgrims-map-editor-v0-9-0-updated-20-06-2008.5646/> · Arşiv: <https://web.archive.org/web/20160403125735/http://forums.taleworlds.com:80/index.php?topic=5646.0> | Canlı sayfa otomatik GET'e **403**; Wayback 2016-04-03 kopyası açıldı | Resmî değişiklik listesi + SSS. 0.9.0 20/06/2008; Warband için dosya kopyalama geçici yolu; `parties.txt`'i bozan kayıt çökmesi 0.8.2'de düzeltilmiş; 0.8.5'te ikon döndürme + desert/ford + `module.ini` düzeltmesi. |
| K2 | TME resmî yardım: Basics | Canlı: `http://members.iinet.net.au/~dstent/mnb/help.html` · Arşiv: <https://web.archive.org/web/20111001031827/http://members.iinet.net.au:80/~dstent/mnb/help.html> | Canlı adres **ulaşılamadı** (transport error); Wayback 2011-10-01 kopyası okundu | Araç çubuğu + sayı tuşları + tıkla-sürükle temel akışı; kamera; Ctrl-Z Undo, W wire-frame, B bounds, F4 blending, F12 Trees. |
| K3 | TME resmî yardım: Editing Modes | Arşiv: <https://web.archive.org/web/20090714115345/http://members.iinet.net.au:80/~dstent/mnb/modes.html> | Wayback 2009-07-14 kopyası okundu | 7 mod: Height, Terrain, Terrain Fill, Selection, Vertex, Smooth, Face Edit. Height'un 3 tipi, su ayarı, seviye tavanları (F5/F6/F7), fırça boyutu (+/-) ve hassasiyet (Shift+/-); Selection'da taşıma, Enter ile ad, +/- ile ikon, TAB seçimi bırak, kamera sınırı sürükleme; Vertex'te 4 eksen, kaynak (weld), ölçekleme (F8); Face'te seçim, doldur-seç (çift tık), sil, Ctrl+sürükle klonla. |
| K4 | TME resmî yardım: Other features | Arşiv: <https://web.archive.org/web/20090714153742/http://members.iinet.net.au:80/~dstent/mnb/features.html> | Wayback 2009-07-14 kopyası okundu | Alt+fare sağ ile güneş; Ctrl-F otomatik kara/su; Ctrl-S kıyı yumuşatma; Ctrl-T inceletme (nehir/yol). |
| K5 | TME resmî yardım: Hotkeys | Arşiv: <https://web.archive.org/web/20130801025627/http://members.iinet.net.au:80/~dstent/mnb/hotkeys.html> | Wayback 2013-08-01 kopyası okundu | Ctrl-Z/Ctrl-Shift-Z; W/B/F3/F4/F12/T/P; +/- fırça veya ikon; Shift+/- hassasiyet; Enter ad; Z konum kopyala; q/e mod değiştir; Ctrl-F/Ctrl-S/Ctrl-R; F3 statik su, F4 blending (F3/F4 sırası K6'daki eski yorumla çelişiyor → sürüm farkı). |
| K6 | TME resmî yardım: Settings | Arşiv: <https://web.archive.org/web/20090714153748/http://members.iinet.net.au:80/~dstent/mnb/settings.html> | Wayback 2009-07-14 kopyası okundu | `settings.cfg`: `MaxUndos=10` (~1 MB/adım), `WaterStatic`, `WeldRadius`, `ForestWarning` (>4990 orman karo), `MapWidth/MapHeight/MapDensity`, `BorderSize`, `AutoUpdate`, `WaterDepth`, `SceneRotation`. |
| K7 | Nexus Mods: *Thorgrim's Map Editor 0.9.0* | <https://www.nexusmods.com/mountandblade/mods/90?tab=description> | Canlı sayfa okundu | Özellik listesi: harita görüntüleme, yükseklik düzenleme, doku boyama (orman=ağaç), ayarlanabilir ışık, otomatik boş şablon, 30 fırça boyutu, mod desteği, kasaba/spawn düzenleme, 3 eksende vertex düzenleme, sınır gösterimi, oyundaki gibi blending, seviye tavanı, otomatik kıyı yumuşatma, otomatik dokulama. Sürüm geçmişi 0.7.0'a kadar: 0.7.1 heightmap içe alma; 0.7.2 heightmap/OBJ/renk haritası içe-dışa; 0.7.3 kıyı yumuşatma; 0.7.3b `Ctrl-Shift-Z` redo + heightmap 0=siyah, 38.25=beyaz; 0.7.4 inceletme; 0.7.5 mini harita (4 boy, 2 mod, boşluk tuşu, +/- köşe düğmeleri); 0.7.6 kasaba/spawn sol tık seç sağ tık taşı + Ctrl-V kaynak; 0.8.0 OBJ UV + palet; 0.8.1 gizli kasabalar gösterilir; 0.8.2 kayıt çökmesi/parties.txt düzeltmesi; 0.8.3 OBJ içe almada dokular korunur; 0.8.5 ikon döndürme; 0.9.0 yeni su türleri. |
| K8 | M&B Modding Wiki: *Making a Campaign map* | <https://mbmodwiki.github.io/Making_a_Campaign_map> | Canlı sayfa okundu | Topografik harita + GIMP ile heightmap BMP ve `-c.bmp` renk haritası hazırlama; TME'de önce renk sonra yükseklik haritası içe alma. |
| K9 | M&B Modding Wiki: *World map* | <https://mbmodwiki.github.io/World_map> | Canlı sayfa okundu | `map.txt` formatı: nokta sayısı + `x y z` satırları, yüz sayısı + `terrain_code, 0, nVerts, indeksler`; sert kodlu doku sınırı; arazı kodları 0–5, 7–13. |
| K10 | Swyter/cartographer (GitHub + Wiki) | <https://github.com/Swyter/cartographer> · <https://github.com/Swyter/cartographer/wiki> | Canlı README ve wiki okundu (wiki son düzenleme 2026-09-01) | LuaJIT/OpenGL 3B harita aracı; `module_parties.py` + `map.txt`; README: sol tık kamera döndür, sağ tık seçim, tekerlek yükseklik, `R` seçili yerleşimi döndür, `G` imlece taşı, `Tab` faceted/smooth, `F5` map.txt kaydet, `F6` yeniden yükle, `F7/F8` OBJ içe/dışa, `F9/F10` partileri kaydet/yükle; WSE2 `terrain + 256*variant` ve `map_<terrain>_<variant>`; wiki: geometri düzenleme Blender'a OBJ olarak devredilir (sculpt + material atama), sonra geri içe alınır. |
| K11 | Nexus: *Bloodpass Map Editor for Warband [pre-release]* | <https://www.nexusmods.com/mountandblade/mods/3051> | Canlı sayfa okundu | Alpha 5 (10 Eylül 2011), Warband uyumlu, "feature complete değil": harita + `module_parties` dosyaları içe/dışa; yerleşim konumu/yönü/adı/ikonu; **yalnız temel kara/su doku boyama**; yükseklik/irtifa ayarı **yok**; vertex düzenleme **yok**; M&B tarzı/blended/blended olmayan 3 render modu; gölge/yerleşim/tel kafes gizle-göster anahtarları. |
| K12 | Depo raporu: `docs/acikkaynakarastirma/repolar/cartographer.md` | Yerel | Okundu | Lisans yok/belirsiz (GitHub `license=null`, `LICENSE` yok); klon SHA'sı; `map.txt` yedeği `.OLD-YYYY.MM.DD-HH.MM.SS` ve `%d 0 3 ...` yazımı satır 17-22; OBJ/material ve WSE2 ayrıntısı satır 19-22; kodu kopyalanamaz. |

> **Doğrulanamayanlar:** (a) K1 canlı forum bağlantısı otomatik isteğe 403 verdi; içerik Wayback kopyasından okundu. (b) K2 canlı yardım sitesi kapalı/ulaşılamaz; arşiv kopyaları kullanıldı. (c) TME ikilisi indirilip çalıştırılmadı; davranışlar resmî yardım + resmî sürüm notları + arşiv/topluluk belgelerine dayanıyor. (d) TME statik su kısayolu K5'te F3, K6'daki eski ayar yorumunda F4 (K5 baskın kabul edildi, fark not edildi). (e) `map.txt` ikinci alanının anlamı ve WSE2 varyantlarının oyun içi davranışı bizim tarafımızdan oyun deneyiyle doğrulanmadı (`docs/bilgi/harita.md:4`; K12 satır 21,50). (f) Sahibinin iki ekran görüntüsü bu oturumda görülmedi.

---

## 2. Thorgrim's M&B Map Editor (ve diğer araçlar) ne yapıyor?

### 2.1 TME'nin yedi düzenleme modu [K3]

| Mod | Yaptığı | Kanıt |
|---|---|---|
| **Height** | Dağ/çukur yapma; 3 tip: (1) standart tıkla-sürükle yükselt, Shift+tıkla-sürükle alçalt, (2) dikey sürükle yalnız seçili alanı yükselt/alçalt, (3) yatay sürükle araziyi yatay kaydır (kıyı düzeltme). Su ayarı (F3): yalnız kara / yalnız su / ikisi. Seviye tavanı (F5 mod, F6/F7 değer). Fırça boyutu +/- veya alt çubuk sürgüsü; hassasiyet Shift+/- veya sürgü. Statik su açıkken su oynamaz. | K3; K5; K6 `WaterStatic`, `MaxUndos`; K7 "30 brush sizes", "level caps" |
| **Smooth** | Tıklayıp basılı tutarak civardaki yükseklikleri ortalama yüksekliğe yaklaştırma; büyük fırça önerilir. | K3 |
| **Terrain (doku boyama)** | 1–9 veya açılır listeden arazi türü seçip tıklayıp sürükleyerek doku boyama (Ocean, Mountain, Desert/Steppe, Plain, Snow, River, Forest, Steppe Forest, Snow Forest). Orman karolarında karo başına bir ağaç; motor ~5000 orman karosunda çökebilir; nehir yönü tek eksene hizalı tutulmalı. | K3; K6 `ForestWarning` (>4990) |
| **Terrain Fill** | Aynı türden bitişik karoları seçilen yeni dokuyla doldurma (tıklama). | K3 |
| **Selection (kasaba/spawn)** | Kasaba/spawn seç ve sürükleyerek taşı; `Enter` ile ad değiştir; `+/-` ile ikon değiştir; `TAB` seçimi bırak; kamera sınır düzlemlerini (kırmızı) sürükle; `Z` basılı tutunca imlecin konumu görünür, bırakınca panoya kopyalanır. Geçitsiz karoya yakın spawn kasaba çökertir. Sağ tıkla taşıma 0.7.6'da eklendi. | K3; K5; K7 (0.6.3, 0.7, 0.7.6); K1 |
| **Vertex** | 1–4 tuşuyla eksen seçip tek köşe veya çoklu seçim (Shift/tıkla-sürükle) taşıma; `TAB` bırak; `Ctrl+sürükle` veya `Ctrl-V` ile kaynak (weld; bir kenarda >2 yüz oyunu çökertir); `F8` göreli/mutlak ölçekleme. | K3; K5; K7 (0.7.6) |
| **Face Edit** | Yüz seçme, Shift ile çoklu seçim, çift tıkla aynı dokudan bitişik yüzleri "fill select", taşıma, `Delete` silme, `Ctrl+sürükle` klonlama; ayrıca yüz ölçekleme (0.7.4) ve inceletme (Ctrl-T). | K3; K4; K7 (0.7.4) |

### 2.2 TME'nin diğer yetenekleri

- **Görünüm/denetim:** 3B harita görüntüleme, ayarlanabilir güneş (Alt+sağ sürükle; K4) ve ışık, `W` tel kafes, `B` sınırlar, `F4` oyundaki gibi blending, `F12` ağaçlar, `P` gölgeleme, `T` kasaba/spawn gizle-göster, `F3` statik su, `Ctrl-A` otomatik güncelleme (K2, K5, K6, K7).
- **Mini harita (0.7.5):** 4 boy (küçük, büyük, tam ekran, küçültülmüş), 2 mod (dokulu/dokusuz), boşluk tuşuyla veya köşedeki +/- ile aç/kapat (K7).
- **Geri al/yinele:** `Ctrl-Z` / `Ctrl-Shift-Z`; `MaxUndos=10` (her adım ~1 MB RAM) (K2, K5, K6, K7 0.7.3b).
- **İçe/dışa aktarma:** Heightmap BMP içe alma (koyu = alçak; 0=siyah, 38.25=beyaz) ve dışa aktarma; renk haritası `-c.bmp` içe/dışa; OBJ dışa/içe (0.8.0'da UV + `Map_Pallet.png`, 0.8.3'te OBJ içe alırken dokular korunur); boş şablon üretimi (`MapWidth`, `MapHeight`, `MapDensity`) (K6, K7, K8).
- **Kolaylık araçları:** Ctrl-F otomatik kara/su; Ctrl-S kıyı yumuşatma; Ctrl-T inceletme (nehir/yol için); otomatik dokulama; harita sınırı/`BorderSize`; `Ctrl+harf` kısayol atama (0.7.3'ten itibaren çoğu tuş değiştirilebilir) (K4, K7, K1).
- **Kaydetme:** `map.txt`, `parties.txt`, `map_icons.txt` ve sınır ayarları için `module.ini` yazar; 0.8.2'ye kadar kayıt çökmesi `parties.txt`'i bozabiliyordu, 0.8.5'te `module.ini` kayıt hatası düzeltildi (K1, K7, K1 SSS). `map.txt`/`parties.txt`/`map_icons.txt` dosyalarını doğrudan yerinde günceller; TME'nin ayrı otomatik yedek/undo-dışı yedek belgesi bulunamadı (K1, K7).
- **Warband gerçeği:** TME orijinal Mount & Blade için yazılmıştır (Windows 2000/XP); Warband modülleriyle doğrudan çalışmaz. Topluluk yolu, Warband'ın `map.txt`, `map_icons.txt`, `parties.txt` dosyalarını orijinal M&B modül klasörüne kopyalamak, TME ile düzenlemek, geri kopyalamak ve `module.ini` harita sınırı (`map_size`) ayarlarını Warband'a yansıtmaktır (K1 SSS; K8/K1 çevresi; ayrıca arama sonuçlarındaki tutorial 158656 ve 380147 başlıkları bunu anlatır). Bu yüzden TME doğrudan bir Warband çözümü değil, işlev/UX referansıdır.

### 2.3 Diğer harita araçları (kısa)

- **Swyter/cartographer [K10, K12]:** Warband'ın `map.txt`'sini ve `module_parties.py`'sini 3B görüntüler; partileri sağ tıkla seçip `G` ile taşı, `R` ile döndür, `F9` ile `module_parties.py`'ye kaydet. Arazi düzenlemeyi Blender'a devreder: `F8` OBJ + MTL dışa aktar, Blender'da sculpt + 14 sabit malzeme, `F7` ile OBJ içe al, `F5` ile `map.txt` kaydet (rapora göre önce `.OLD-YYYY.MM.DD-HH.MM.SS` yedeği alır). WSE2 doku varyantlarını (`terrain + 256*variant`, `map_<terrain>_<variant>`) destekler. Lisansı yoktur; davranış/format referansıdır.
- **Bloodpass Map Editor for Warband (Alpha 5, 2011) [K11]:** Warband uyumlu kısmi araç: harita ve `module_parties` içe/dışa, yerleşim konumu/yönü/adı/ikonu, yalnız kara/su doku boyama; yükseklik ayarı ve vertex düzenleme yok; M&B tarzı/blended/blended olmayan render modları, gölge/yerleşim/tel kafes gizle-göster. "Feature complete değil" olarak kalmıştır.

---

## 3. Bizde: Studio harita paneli gerçekte ne yapıyor?

### 3.1 Kayıtlı komutlar ve backend

| Komut | Dosya:satır | Gerçek iş |
|---|---|---|
| `read_map_terrain` | `studio/src-tauri/src/lib.rs:101`; `map_terrain.rs:553-567` | `find_map_txt` ile bulunan `map.txt`'yi okur; 1400 px genişliğinde hillshade + kıyı çizgili biyo-renkli PNG'yi base64 data URL olarak döner (`map_terrain.rs:138-363`). |
| `read_map_terrain_mesh` | `lib.rs:102`; `map_terrain.rs:537-551` | Aynı dosyadan üçgen başına 3 köşe pozisyon + renk (base64), 64×64 yükseklik ızgarası, `min/max` ve `sourcePath` döner (`map_terrain.rs:368-535`). Su köşeleri z=0'a çekilir (`:508-510`). |
| `map_zones_load` / `map_zones_save` | `map_zones.rs:641-653` | `.uw-studio/map_zones.json` okur/yazar; kaydetmede `validate_doc` + atomik yazma (`:312-336`). |
| `map_zones_export_uw` | `map_zones.rs:655-666` | JSON'u kaydeder, deterministik saf UW modülü (`import std.geo`) üretip atomik yazar; elle yazılmış `.uw`'nin üzerine yazmayı başlık kontrolüyle reddeder (`:445-484,340-440`). |
| `map_sync_main_imports` | `map_zones.rs:634-639` | Projede bulunan `map_icons/scenes/parties/overrides/locations/zones.uw` için `main.uw`'ya eksik `import` satırlarını ekler (`:611-632`). |
| `map_upsert_party_uw` | `map_zones.rs:1194-1217` | `mode="new"` → `map_parties.uw`'ya `new party.id like ...`; `mode="override"` → `map_overrides.uw`'ya `override party.id { initial_coordinates = (...) }` ekler (`:970-1100`). |
| `map_delete_party_uw` | `map_zones.rs:1180-1192` | `new party` veya `override party` bildirimini AST span'ıyla dosyadan siler (`:1104-1178`). |
| `map_scaffold_location_asset` | `map_zones.rs:1650-1660` | `map_icon` → `map_icons.uw`, `scene` → `map_scenes.uw`, `menu` → `map_locations.uw` iskeleti ekler; isteğe bağlı `on game.start { party.X.icon = ... }` veya `on game.event_party_encounter` bağlar (`:1298-1648`). |

**`map.txt` yazımı:** `studio/src-tauri/src` ve `crates/uw_cli/src` içindeki `map.txt` aramasında yalnız okuma, testlerin geçici dizine yazdığı sentetik dosyalar (`map_terrain.rs:586,611`) ve derleyicinin "preset" kopyası vardır. `core_build_map_preset.rs:3-5` açıkça "kit asla `map.txt` yazmaz" der; `apply_map_preset` yalnız staging `out/map.txt` yoksa proje kökündeki geçerli dosyayı kopyalar ya da Native/tek-düğüm ön ayarını `create_new` + `sync_all` ile yazar, mevcut geçerli çıktıyı asla ezmez (`:258-292,326-339`). Studio'da `map.txt`/arazi düzenleme komutu yoktur.

### 3.2 Ön yüz: ne var, ne yok

- **2B tuval (`studio/src/panels/map/index.tsx`):** `map.txt` raster görüntüsünü dünya koordinat sınırlarıyla çizer (`:843-848`), koordinat ızgarası (`:850-877`), bölgeler/rotalar (`:882-1016`), Native yerleşim noktaları (şehir/kale/köy; `{!}`/`pf_disabled` dummy'leri backend'den filtrelenmiş gelir; `:1084-1138`), proje partileri (`:1161-1196`), çizim önizlemesi (`:1018-1075`).
- **Araçlar (`index.tsx:46`):** `select` (V), `place` (N), `polygon` (P), `circle` (C), `route` (R); `Enter` çizimi bitirir, `Esc` iptal, `Backspace` son noktayı siler (`:652-751`). Seçili partiyi sürükleme 2B'de vardır; sürükleme yalnız `drafts` sözlüğünü günceller (`:1393-1415,1462-1465`), "Kaydet" ile `tableSaveRecordFields` üzerinden `initial_coordinates` yazılır (`:1503-1535,1523-1528`). Decompile projelerde sürükleme/puanlama/silme kapalıdır (`:1401,1516-1519,1705`).
- **Yeni yerleşim/ezme/silme:** `N` ile haritaya tıklanır, açılan karttan ad, UW kimliği, `like` şablonu (veya "Sıfırdan") seçilip `map_upsert_party_uw` çağrılır (`:1659-1702,2161-2283`); Native seçiliyken "Projede Ez" `override party` üretir (`:1633-1657`; `MapLayersPanel.tsx:810-848`); proje kaydı onayla silinir (`:1704-1729`; `MapLayersPanel.tsx:487-512,762-789`).
- **3B (`MapTerrain3D.tsx`):** Three.js OrbitControls ile döndür/kaydır/yakınlaştır (`:119-171`), sabit ışıklı düz renkli `MeshBasicMaterial({vertexColors, wireframe})` (`:193-197`), yükseklik abartma sürgüsü 0.5–4.0× (`:533-547`; yalnız `scale.y`, veri değil `:352-355`), "Tel Kafes" anahtarı (`:548-556`), kamerayı sıfırlama (`:557-564`), fare altında üçgen `(x,y,z)` HUD'u (`:229-264,565-569`), Native/proje iğneleri (koni/küp/küre/silindir; `:378-436`), bölge/rota çizgileri (`:439-475`), iğneye tıklayınca seçim (`:266-283`). **3B'de taşıma, çizme, arazi düzenleme yoktur;** araç seçmek görünümü 2B'ye döndürür (`index.tsx:1782-1787`).
- **Sağ panel (`MapLayersPanel.tsx`):** "Katmanlar" (Proje Mekânları, Bölgeler ve Rotalar, Kalradya/Native → Şehirler/Kaleler/Köyleri/Sistem Noktaları göz anahtarları, Harita Tabanı → Arazi (`map.txt`) ve Koordinat Izgarası; `:432-708`), arama/filtre (`index.tsx:1825-1849`; `:879-888,1095-1112,1168-1171`), katman bazlı gizleme (`MapLayersPanel.tsx:559-562,638-665`), seçili bölge için alan/uzunluk/içindeki yerleşimler analitiği (`index.tsx:568-612`; `MapLayersPanel.tsx:951-998`), UW kullanım örneği kopyalama (`MapLayersPanel.tsx:83-101,1000-1041`).
- **Yerleşim denetçisi (`PartyInspectorCard.tsx`):** 4 sekme "Genel / İkon / Menü / Sahne" (`:599-604`). Genel: ad, krallık, X/Y; kaydet `name`, `faction`, `initial_coordinates` alanlarını `tableSaveRecordFields` ile yazar (`:417-478`, özellikle `:422-445,452-459`). İkon: Atlas/proje `map_icon` listesi + özel `new map_icon` üretici (mesh, ölçek, `on game.start` bağı; `:480-517,804-911`), `icon = map_icon...` yazar (`:428-430,822`). Menü: `menu` seçimi/kaydı + görsel menü iskeleti (`:556-597,943,1198`). Sahne: `new scene` iskeleti (`:519-554,1323`).
- **Bölgeler:** poligon/daire/devriye rotası 2B'de çizilir; seçili bölgede köşe/yarıçap sürüklenir (`index.tsx:1322-1391,1466-1484`); JSON'a kaydedilir; "UW Üret" `map_zones.uw` üretir (`import std.geo`, `in_<id>`, `<id>_center`, rota için `_point/_nearest/_next`; `map_zones.rs:340-440`), `main.uw` import'u eklenir; elle yazılmış `.uw` başlıksızsa ret (`:461-468`).
- **Kayıt/guard:** "Kaydet (N)" yalnız kirli parti taslaklarını + `zonesDirty` ise JSON'u seri yazar (`index.tsx:1503-1574`); 2B'de yeni yerleşim kartı `map_parties.uw`'ya yazar; `map_zones.json` dışında arazi/parti dosyasına başka yazma yoktur. Sekme kapanışı/pencere kapanışı için kayıtlı `registerGuard` onayı vardır (`:636-650`); yenilemede bölge taslağı varsa onay istenir (`:460-469`).

---

## 4. Özellik matrisi

Durum: **Var** = ölçüyü karşılıyor; **Yarım** = kısmi/görsel ya da veri modeli eksik; **Yok** = kodda yok. Kaynak kısaltmaları §1'dedir. "TME/olgun araç" sütunu ilgili satırda kaynağı gösterir.

| # | Özellik | Thorgrim / olgun araç | Bizde | Kanıt (dosya:satır) | Not |
|---|---|---|---|---|---|
| 1 | Harita görüntüleme (2B/3B) | TME 3B + ayarlanabilir ışık [K2,K7]; cartographer 3B [K10] | **Var** | `map_terrain.rs:138-363,368-535`; `index.tsx:843-848`; `MapTerrain3D.tsx:119-207` | 2B hillshade PNG + 3B düz renkli mesh; gerçek arazi dokusu/oyun karışımı yok. |
| 2 | 3B kamera (döndür/kaydır/zoom) | TME [K2]; cartographer [K10] | **Var** | `MapTerrain3D.tsx:163-171,572`; `index.tsx:1491-1500` | 2B'de tekerlek imleç merkezli yakınlaştırır, orta/Alt+sol kaydırır (`index.tsx:1297-1308`). |
| 3 | Parti/yerleşim seçme | TME sol tık [K3]; cartographer sağ tık [K10] | **Var** | `index.tsx:1393-1435`; `MapTerrain3D.tsx:266-283`; `MapLayersPanel.tsx:444-515` | Native + proje partileri 2B ve 3B iğneden seçilir; katman listesinden de seçilir. |
| 4 | Parti taşıma | TME sürükle/sağ tık [K3,K7]; cartographer `G` [K10]; Bloodpass konum [K11] | **Var (yalnız 2B, proje)** | `index.tsx:1393-1415,1462-1465,1523-1528`; `MapLayersPanel.tsx:837-848,1633-1657` | 3B'de taşıma yok (`MapTerrain3D.tsx` yalnız seçim). Native'i taşımak için önce "Projede Ez" (`override`). Sürükleme taslaktır, "Kaydet" gerekir; geri al yok. |
| 5 | Parti döndürme | TME ikon döndürme 0.8.5 [K7,K1]; cartographer `R` [K10]; Bloodpass yön [K11] | **Yok** | Kit: `kit-meta/records/parties.toml:135-138` (`direction`, `number_milli`, opsiyonel); Studio harita kodunda `direction` geçmez (`rg` yalnız yorumdaki "directional") | Şema `direction` alanını zaten tanıyor; Studio yerleşim denetçisi/upsert/override bu alanı okumuyor-yazmıyor. Ölçünün açık eksiği. |
| 6 | İkon değiştirme | TME `+/-` ikon [K3,K5]; Bloodpass ikon türü [K11] | **Yarım** | `PartyInspectorCard.tsx:428-430,480-517,804-911`; `map_zones.rs:1303-1350`; pin çizimi `index.tsx:1100-1104`; `MapTerrain3D.tsx:378-435` | `icon` alanı ve özel `new map_icon` kaydedilir/üretilir; ancak haritada yerleşimler türden bağımsız nokta/koni/silindir çizilir, BRF `map_icon` modeli görünmez. Görsel geri bildirim yok. |
| 7 | Ad değiştirme | TME `Enter` [K3,K5]; cartographer `module_parties.py` [K10] | **Var** | `PartyInspectorCard.tsx:422-424,735,791`; `map_zones.rs:990-1009` | `name` alanı güncellenir; 2B/3B etiket ve katman listesi yansıtır. Yeni partide ad oluşturma formundadır. |
| 8 | Yükseklik fırçası boyut/hassasiyet | TME `+/-` boyut, `Shift+/-` hassasiyet, 30 boy [K3,K5,K7] | **Yok** | `map_terrain.rs:138,368` yalnız okuma; `MapTerrain3D.tsx:533-547` yalnız görüntü abartma sürgüsü | Fırça, boyut, hassasiyet, güç kavramı yok; arazi verisi hiç değişmez. |
| 9 | Arazi yükselt/alçalt | TME Height modu (3 tip), Smooth, seviye tavanı [K3,K7] | **Yok** | `map_terrain.rs:138-363`; `core_build_map_preset.rs:3-5,258-293` | `map.txt` salt okunur; "Yükseklik" sürgüsü yalnız görüntü ölçeğidir (`MapTerrain3D.tsx:352-355`). |
| 10 | Doku boyama | TME Terrain + Fill + otomatik dokulama [K3,K7]; Bloodpass yalnız kara/su temel boyama [K11] | **Yok** | `map_terrain.rs:93-131,273-276` sabit `biome_rgb` | Renkler sabit tablodan gelir; kullanıcı doku seçemez/boyayamaz. TME'nin 9 dokulu paleti yerine bizde 14 sabit renk. |
| 11 | Tel kafes (wireframe) | TME `W` + vertex/face düzenleme [K2,K3]; Bloodpass tel kafes gizle-göster [K11] | **Yarım** | `MapTerrain3D.tsx:78,193-197,548-556` | Yalnız 3B görüntüleme anahtarı (`material.wireframe`); 2B'de tel kafes/vertex ağı yok, düzenleme yok. |
| 12 | Karışım (blending) | TME `F4`, "blending like seen in game" [K2,K7]; Bloodpass 3 render modu + blended [K11]; cartographer `Tab` faceted/smooth [K10] | **Yok** | `MapTerrain3D.tsx:193-197`; `map_terrain.rs:93-131` | Düz tepe rengi (`vertexColors`); komşu doku geçişi/karışımı, harmanlama anahtarı yok. |
| 13 | Kasabaları gizle | TME `T` town/spawn gizle [K5]; Bloodpass yerleşim gizle [K11] | **Var** | `index.tsx:266-271,320-330`; `MapLayersPanel.tsx:630-666`; 3B `index.tsx:2136,2137` | Kalradya (Native) grubu ve Şehirler/Kaleler/Köyler/Sistem Noktaları göz anahtarları; ayrıca proje partileri ve bölgeler tek tek gizlenebilir. 3B'de de uygulanır. |
| 14 | Geri al / yinele | TME `Ctrl-Z`/`Ctrl-Shift-Z`, `MaxUndos=10` [K2,K5,K6]; cartographer yedek/`F10` yeniden yükle [K10] | **Yok** | `studio/src/panels/map` içinde `undo/redo/history` yok (`rg`); taslaklar yalnız `drafts`/`zones` state'inde; onaylar `index.tsx:462-469,640-649,1706-1709` | Yalnız kaydetmeden vazgeçince (yenile/sekme kapatma onayı veya silme öncesi onay) değişiklik gider; işlem geçmişi, geri alma adımı, dosya eski sürümüne dönüş yok. |
| 15 | Mini harita | TME 0.7.5: 4 boy, 2 mod, boşluk tuşu, +/- [K7] | **Yok** | `index.tsx:753-784` (fitAll), `:2044-2107` (zoom düğmeleri) | Yalnız "ekrana sığdır" ve +/- yakınlaştırma var; mini harita katmanı/boyut/mod yok. |
| 16 | Statik su | TME F3/F4 su ayarı: yalnız kara/su/ikisi + statik su [K3,K5,K6] | **Yok** | `map_terrain.rs:84-90,249,508-510` (`is_water` yalnız renk/3B z=0); editörde su kilidi yok | Araçta "statik su" ayarı/kilidi yok; su verisi değiştirilemediği için kavram hiç yok. |
| 17 | Heightmap BMP içe/dışa | TME 0.7.1–0.7.3b; 0=siyah…38.25=beyaz [K7,K6] | **Yok** | `studio/src-tauri/src` ve panellerde heightmap/import yok | Studio'da yalnız `map.txt` okuma. |
| 18 | Renk haritası `-c.bmp` içe/dışa + palet | TME 0.7.2/0.8.0; `Map_Pallet.png` [K7,K8] | **Yok** | Panellerde içe/dışa aktarma yok | — |
| 19 | OBJ/MTL içe/dışa | TME 0.7.2/0.8.0/0.8.3 [K7]; cartographer `F7/F8` + Blender akışı [K10] | **Yok** | `MapTerrain3D.tsx` yalnız görüntüleme; OBJ kodu yok | 3B görüntüleme var, geometri alışverişi yok. |
| 20 | Vertex/face düzenleme, weld, klon, sil, inceletme, face scale | TME Vertex + Face Edit + Thin [K3,K4,K7]; Bloodpass'ta yok [K11] | **Yok** | `map_terrain.rs` salt okuma; panelde yalnız bölge köşesi/parti sürükleme var | — |
| 21 | Otomatik kara/su, kıyı yumuşatma, otomatik dokulama, seviye tavanı | TME Ctrl-F, Ctrl-S, Ctrl-T, F5–F7 [K3,K4,K7] | **Yok** | `studio/src-tauri/src/map_terrain.rs` yalnız görüntü; düzenleme komutu yok | — |
| 22 | Boş şablon / harita boyut & yoğunluk | TME `MapWidth/Height/Density`, "Automatic blank template generation" [K6,K7] | **Yok** | `core_build_map_preset.rs:258-292` yalnız derleme staging'ine kopya/ön ayar; harita panelinde yok | Studio'dan yeni harita/şablon üretilemez. |
| 23 | Bölge (poligon/daire/rota) çizme ve düzenleme | TME'de yok (farklı kavram); cartographer'da yok [K3,K10] | **Var** | `index.tsx:652-694,1322-1391,1466-1484,1608-1631`; `map_zones.rs:91-107,325-440` | Studio'nun özgün güçlü yanı: JSON + saf UW (`import std.geo`) çıktısı; 2B'de çizim/sürükleme, 3B'de çizgi olarak görünür. |
| 24 | Bölge analitiği (alan, uzunluk, içindeki yerleşimler) | TME'de yok; yeni fikir | **Var** | `index.tsx:568-612`; `MapLayersPanel.tsx:951-998` | Seçili bölgede canlı alan/uzunluk ve Native+proje yerleşim listesi. |
| 25 | Yeni yerleşim ekleme | TME `+` yeni kasaba + spawn [K3,K7 0.6.3]; Bloodpass'ta yok (dosya içe/dışa) [K11] | **Var** | `index.tsx:1659-1702,2161-2283`; `map_zones.rs:970-1012` | `new party` (şablon `like` veya sıfırdan) `map_parties.uw`'ya; `main.uw` import'u eklenir. Menü/sahne bağlama ayrı iskeletlerle yapılır. |
| 26 | Native yerleşimi ezme | TME doğrudan `parties.txt` düzenler [K1]; bizde UW override | **Var** | `index.tsx:1633-1657`; `MapLayersPanel.tsx:810-848`; `map_zones.rs:1013-1020` | `override party.id { initial_coordinates = (...) }` → `map_overrides.uw`. |
| 27 | Yerleşim silme | TME belgesinde açıkça yok; Bloodpass'ta yok | **Var** | `index.tsx:1704-1729`; `map_zones.rs:1104-1178`; `MapLayersPanel.tsx:487-512` | Yalnız proje `new`/`override` kayıtları; onay diyaloğu var; decompile/elle yazılmışta ret. |
| 28 | Özel ikon/menü/sahne üretici | TME'de yok (ikonlar BRF'den); "unofficial editor" menü/sahne için gerekli [K1] | **Var** | `map_zones.rs:1298-1648`; `PartyInspectorCard.tsx:480-597` | Saf UW iskeletleri (`new map_icon`, `menu`, `new scene`), `on game.start`/encounter bağı; Atlas/proje listeleriyle. |
| 29 | WSE2 doku varyantları | cartographer: `terrain + 256*variant`, OBJ materyal adı `plain_2` [K10,K12] | **Yok** | `map_terrain.rs:224,455` `t_raw & 0x0F`; ikinci alan `_unused` | Okuyucu üst bitleri (varyantı) atar; yazıcı hiç yok. |
| 30 | Parti yönü/rotasyonu (şema) | TME 0.8.5 ikon döndürme [K7]; cartographer `R` [K10] | **Yok** | `kit-meta/records/parties.toml:135-138`; `PartyInspectorCard.tsx:408-446` yalnız ad/krallık/ikon/menü/koordinat | `direction` alanı mevcut şemada opsiyonel; Studio haritası göstermiyor, sürükleyip döndürmüyor, kaydetmiyor. |
| 31 | Gerçek BRF ikonu/doku ve oyun görünümü | TME BRF ikon + sabit dokular + blending [K7,K1]; Bloodpass M&B tarzı render [K11]; cartographer WSE2 renk tonu [K10] | **Yok** | `MapTerrain3D.tsx:193-197` düz renk; `index.tsx:1077-1104` nokta çemberleri | İğneler türden türetilmiş geometri; haritada `map_icon` mesh'i veya doku atlası yüklenmez. |
| 32 | Ayarlanabilir ışık/gölgeleme | TME Alt+sağ güneş, `P` shading [K4,K5]; Bloodpass gölge gizle [K11] | **Yok** | `map_terrain.rs:210-212,438-440` sabit kuzeybatı ışığı | Işık yönü/şiddeti kullanıcı ayarı değil; yalnız yükseklik abartma sürgüsü var. |
| 33 | Kısayol özelleştirme | TME `Ctrl+harf` atama + menü [K1,K7]; cartographer sabit F5–F10 [K10] | **Yok** | `index.tsx:697-751` sabit tuşlar | Sabit V/P/C/R/N, Enter/Esc/Backspace; ayar ekranı yok. |
| 34 | Oturum güvenliği/kaydetme onayı | TME kayıt öncesi geçitsiz kasaba uyarısı [K1]; cartographer `.OLD-…` yedeği [K12] | **Yarım** | `index.tsx:1503-1574,460-469,636-650`; `map_zones.rs:325-335`; `table_records.rs:1322-1403` | Kaydetmeden çıkışta onay ve partide TOCTOU/Atlas doğrulaması var; ancak yedek, geri yükleme, harita öncesi özet/uyarı diyaloğu ve bölgelerde TOCTOU yok (§6). |

---

## 5. İş akışı farkı

### 5.1 TME iş akışı (orijinal M&B; Warband'da dosya kopyalama geçici yolu)

1. `editorData/settings.cfg` içinde `mbPath`/`Mod` ve yeni harita için `MapWidth/Height/Density` ayarlanır (K6).
2. Araç açılır; mevcut harita 3B görünümde yüklenir. Yeni harita için boş şablon (veya dışarıda GIMP ile hazırlanmış heightmap BMP + `-c.bmp` renk haritası) içe alınır (K7, K8).
3. Düzenleme tek 3B sahnede döngüsel yürür: **Height** fırçasıyla dağ/çukur → **Terrain** boyama → gerekirse **Fill / Smooth / kıyı yumuşatma / inceletme** → gerekirse **Vertex / Face Edit** ile elle onarım → **Selection** modunda kasaba/spawn seç, sürükle/taşı, `Enter` ad, `+/-` ikon (0.8.5'ten sonra ikon döndürme) → `Ctrl-Z/Ctrl-Shift-Z`, `W` tel kafes, `F4` blending, mini harita ve `T`/`F12` ile önizleme (K3–K7).
4. Kaydet: `map.txt`, `parties.txt`, `map_icons.txt` ve `module.ini` sınır ayarları doğrudan modüle yazılır (K1, K7). Warband için dosyalar orijinal M&B modülüne kopyalanıp TME ile düzenlenir, sonra Warband modülüne geri kopyalanır; `module.ini` harita sınırı ayarları elle eşlenir (K1 SSS; tutorial 158656/380147).
5. İstenirse geometri dış 3B programda (ör. 3ds Max/Blender) işlenip OBJ içe alınır; OBJ içe alma tüm mesh'i değiştirir, 0.8.3'ten sonra dokular korunur (K7).

### 5.2 Cartographer / Bloodpass iş akışı

- **cartographer:** `module_parties.py` yolunu `cartographer.conf.ini` içinde göster → 3B sahnede partileri sağ tıkla seç, `G` taşı, `R` döndür, `F9` ile `module_parties.py`'ye kaydet. Arazi için Blender'a `F8` OBJ dışa aktar → Blender sculpt + 14 sabit materyal → `F7` OBJ içe al → `F5` `map.txt` kaydet; `F10` partileri yeniden yükle, `Tab` faceted/smooth, WSE2 materyal adları (K10, K12).
- **Bloodpass (alpha):** harita + `module_parties` içe/dışa, yerleşim yönü/konumu/adı/ikonu, sınırlı kara/su boyama, 3 render modu; yükseklik ve vertex yok (K11).

### 5.3 Studio iş akışı (bugün)

1. Studio (Tauri masaüstü) içinde bir UW çalışma klasörü açılır; Harita paneli açılır.
2. Panel açılışı: `tableProjectRecords("parties")` (proje partileri) + `nativeParties` (Native katman) + `mapZonesLoad` + `readMapTerrain` (workspace `map.txt` → `build/map.txt` → `Modules/Native/map.txt` → kardeş Native → Steam/GOG yolları, `map_terrain.rs:17-82`) okunur (`index.tsx:359-503`). **Aynı anda `mapSyncMainImports(workspace)` çağrılır ve `main.uw`'ya eksik harita import satırları yazılır** (`index.tsx:419-427`).
3. 2B tuvalde (varsayılan `viewMode "2d"`, `index.tsx:289`) arazi yalnız arka plan raster'ıdır. Kullanıcı: proje partisini sürükler (taslak), yeni yerleşim ekler (kart formu → `map_parties.uw`), Native seçip "Projede Ez" der (`map_overrides.uw`), seçili partide ad/ikon/menü/krallık/X-Y düzenler (`tableSaveRecordFields`), poligon/daire/rota çizer (JSON state).
4. 3B sekmesi salt görüntüleme + iğne seçimidir; araç seçimi 2B'ye geri döner.
5. "Kaydet (N)": kirli partiler için `tableSaveRecordFields(initial_coordinates)`; bölge değiştiyse `map_zones_save` (`.uw-studio/map_zones.json`). "UW Üret": bölgeleri `map_zones.uw`'ya saf UW olarak yazar ve `main.uw` import'unu ekler (`index.tsx:1576-1606`; `map_zones.rs:445-484`). Arazi ile ilgili hiçbir dosya yazılmaz; yedek/undo yoktur.
6. Sonuç: TME tek pencerede 3B araziyi boyayıp kaydederken Studio'da araziyi değiştirmenin yolu yoktur; modcu arazi için dışarıya (Blender/GIMP/TME/cartographer) çıkmak zorundadır. Studio'nun güçlü tarafı UW kaynak koduyla entegre yerleşim/bölge/ikon/menü/sahne üretimidir.

---

## 6. `map.txt` yazma güvenliği

### 6.1 Mevcut kod ne yapıyor?

**`map.txt`:** Studio'da yalnız okunur (`map_terrain.rs:138-363,368-535`); testler geçici sentetik dosya yazar (`:586,611`). CLI `apply_map_preset` yalnız staging çıktısına kopyalar/doğrular; çıktıda geçerli `map.txt` varsa dokunmaz, `write_new_map` `create_new(true)` + `sync_all()` kullanır, hata olursa yarım dosyayı siler (`core_build_map_preset.rs:258-292,326-339`). Yani bugün **`map.txt` veri kaybı riski yoktur; bunun bedeli arazi düzenlemenin hiç olmamasıdır.**

**Studio'nun gerçekten yazdığı harita dosyaları:**

| İşlem | Hedef | Doğrulama | Atomik? | Yedek? | TOCTOU? | Risk / not |
|---|---|---|---|---|---|---|
| Konum/ad/krallık/ikon/menü kaydı (`tableSaveRecordFields`) | Parti kaydının bulunduğu `.uw` (`map_parties.uw`, `map_overrides.uw`, kullanıcı dosyası) | Atlas + kayıt katmanı (`patch_new_record/patch_record_entry`), aday yeniden ayrıştırılır (`table_records.rs:972-1004,1322-1388`) | Evet: `write_text_atomically` → `platform::write_file_atomically` (geçici dosya `create_new`, `write_all`, `sync_all`, `rename`; `table_records.rs:1402`; `commands.rs:3041-3042`; `platform.rs:181-235`) | Yok | Var: yeniden okuma + kaynakla karşılaştırma (`table_records.rs:1390-1401`) | En güvenli yazma yolu; yine de eski sürüme dönüş/yedek UI'da yok. |
| Yeni/override parti ekleme (`map_upsert_party_uw_inner`) | `map_parties.uw` / `map_overrides.uw` (`map_zones.rs:1024-1026`) | Yalnız `uw_core::parse` (`:1082-1088`); Atlas kayıt katmanı doğrulaması yok | Evet (`:1090`) | Yok | Yok: mevcut dosya okunur (`:1027-1032`), sonra yazılır; arada dış değişiklik kaybolur | Ayrıştırma hatası varsa yine de eklemeyi dener; son ayrıştırma reddeder (`:1035-1058`). |
| Parti silme (`map_delete_party_uw_inner`) | `file` parametresi (`resolve_safe_rel`) | `uw_core::parse` + span bulma (`:1125-1176`) | Evet (`:1176`) | Yok | Yok | Silme sonrası **tüm dosyada** `\n\n\n` → `\n\n` sadeleştirir (`:1165-1168`); kullanıcının ilgisiz üçlü boş satırları da değişir. Onay UI'da (`index.tsx:1706-1709`). |
| Özel ikon/sahne/menü iskeleti (`map_scaffold_location_asset_inner`) | `map_icons.uw` / `map_scenes.uw` / `map_locations.uw` (`:1581-1583`) | `uw_core::parse` (`:1629-1635`); mevcut dosya ayrıştırılabiliyorsa yinelenen kimlik reddi (`:1596-1614`) | Evet (`:1637`) | Yok | Yok | Elle yazılmış dosyaya eklenir; mevcut dosya ayrıştırılamıyorsa yinelenen kimlik kontrolü atlanır (son ayrıştırma yine kırıksa reddeder). |
| Bölge JSON kaydı (`save_map_zones_inner`) | `.uw-studio/map_zones.json` | `validate_doc`: ≤256 bölge, ≤256 nokta, sonlu koordinatlar, kimlik biçimi, üretilen sembol çakışması (`map_zones.rs:187-250,325-336`) | Evet (`:334`; `platform.rs:181-235`) | Yok | Yok | `load_map_zones_inner` `version` alanını kontrol etmez (`:312-322`); JSON bozuksa yükleme hata verir, UI yalnız `saveError` gösterir, `zones` boş kalır (`index.tsx:444-455`); kullanıcı yeni bölge çizip kaydederse bozuk dosya ezilir. Kayıt `version=1`'e normalize eder (`:328-331`). |
| Bölge UW dışa aktarımı (`export_map_zones_uw_inner`) | Önce `map_zones.json`, sonra `map_zones.uw` (`:470-473`) | Hedef `.uw` `GENERATED_HEADER_PREFIX` ile başlamıyorsa ret (`:459-468`); `generate_uw_zones` yeniden doğrular | Evet (iki ayrı yazma) | Yok | Yok | JSON önce yazılır; `.uw` yazımı başarısız olursa JSON güncel kalır, UI hâlâ kirli görünür (`index.tsx:1588` yalnız başarıda güncellenir). `main.uw` import hatası sessizce yutulur (`let _ = ensure_main_import_inner`, `:476`). |
| `main.uw` import ekleme (`ensure_main_import_inner`) | Proje kökü `main.uw` | Önce ve sonra `uw_core::parse` (`:526-535,598-604`); mevcut `import` varsa no-op; `mod ` eski sözdiziminde no-op | Evet (`:605`) | Yok | Var (`:517-518` okur, `:605` yazar) | Panel açılışında **otomatik** çağrılır (`index.tsx:419-427`); ayrıca upsert (`map_zones.rs:1091-1093`) ve iskelet (`:1638-1640`) sonrası `let _ =` ile, hata sessiz. Yorum/sıra/satır sonu korunur (test `:833-848`). |

**Okuyucunun yazıcı için tehlikeli gevşeklikleri (`map_terrain.rs`):**

- Köşe satırında sayı ayrıştırılamazsa sessizce `0.0` alınır (`:162-165` ve `:394-397`).
- Yüz satırında bozuk alanlar `continue` ile atlanır; yüz sayısı başlıkla tutmasa da döngü EOF'ta kırılır (`:219-241,450-472`); `parsed_faces`/`vertices` yalnız raporlanır, hata verilmez.
- `n_verts` yalnız `<3` diye bakılır; her zaman ilk 3 indeks okunur (`:226-241,457-472`). K9'da dosya biçimi `nVerts` alanını taşır (üçgen dışı çokgen satırı teorik olarak ayrıştırılamaz).
- Yüzün ikinci alanı `_unused` olarak okunur (`:225,456`), arazi türü `t_raw & 0x0F` ile maskelenir (`:224,455`): WSE2 varyant bitleri (üst baytlar) kaybolur; ham sayı korunmaz.
- Su yüzlerinde 3B için köşe z'si 0'a çekilir (`:508-510`) ve 2B'de su gölgesiz düz renktir (`:249-251`); bu görüntü kararıdır, veri modeli değildir.
- `find_map_txt` kaynak sırası: `workspace/map.txt` → `workspace/build/map.txt` → `workspace/Modules/Native/map.txt` → kardeş `Modules/Native/map.txt` → sabit Steam/GOG kurulum yolları + `libraryfolders.vdf` (`:17-82`). DTO'da `source_path` döner (`dto.rs:398,481`; `api.ts:772,871`) ama harita panelleri bunu ekranda göstermez (`rg sourcePath` panellerde yok); kullanıcı hangi dosyanın okunduğunu/gösterildiğini göremez.

### 6.2 Veri kaybı riskleri (bugün ve yazıcı eklenince)

1. **`map.txt` yazıcısı yok (bugün):** Arazi düzenleme isteği karşılanamıyor; kullanıcı dış araçta ürettiği dosyayı elle kopyalamak zorunda; Studio bunu doğrulamıyor/uygulamıyor.
2. **Naif yazıcı riski (gelecek):** Mevcut gevşek okuyucu yazıcıda kullanılırsa `0.0`'a düşen köşeler, atlanan yüzler, `& 0x0F` ile silinen WSE2 varyantları, atılan ikinci alan ve yuvarlama nedeniyle sessiz bozulma/veri kaybı olur. Native `map.txt` ~1,6 MB / 20.791 köşe / 41.387 yüz (`docs/bilgi/harita.md:4`); yarım kalan yazma tüm haritayı bozar.
3. **Yanlış hedef riski (gelecek):** `find_map_txt` proje dışına (Native, kardeş Native, Steam/GOG kurulumu, `build/map.txt` kopyası) düşebilir; bugün `source_path` UI'da gösterilmediği için kullanıcı farkında olmaz. Yazıcı bu kaynağı geri yazarsa oyun kurulumu veya `Module_system 1.171` dışındaki bir Native dosyası bozulabilir; `platform::ensure_write_allowed` yalnız kit klasörünü engeller (`platform.rs:133-172`), proje dışı yazmayı engellemez.
4. **Yedek ve geri alma yok:** `map_zones.json`, `map_parties.uw`, `map_overrides.uw`, `map_icons.uw`, `map_scenes.uw`, `map_locations.uw`, `main.uw` yazımlarının hiçbirinde eski sürüm saklanmaz (`.OLD-…`/`.bak` yok); UI'da "önceki kayda dön" yoktur. TME `MaxUndos`, cartographer `.OLD-…` yedeği sunar (K6, K12); bizde geri alma yalnız kullanıcının Git/VCS'sine bağlıdır.
5. **TOCTOU ve eşzamanlılık:** `tableSaveRecordFields` dışındaki `map_upsert`, `map_delete`, `map_scaffold`, `map_zones_save` ve `ensure_main_import_inner` okuma-sonra-yazma arasında dosyanın değişmediğini kontrol etmez; dış düzenleyici (VS Code, başka panel) aynı anda yazarsa son yazan diğerinin değişikliğini ezer.
6. **Sessiz otomatik değişiklik:** Harita panelini açmak `main.uw`'ya import satırı ekleyebilir (`index.tsx:419-427`); `main.uw` ayrıştırılamıyorsa hata sessizce yutulur (`catch(() => {})`, `:427`), upsert/iskelet/export sonrası import hataları da `let _ =` ile yutulur (`map_zones.rs:476,1092,1639`). Kullanıcı yalnız gezmek için açtığı projede beklenmedik dosya değişikliği görebilir.
7. **Bölge JSON'u bozulursa ezilme:** Bozuk JSON yüklemede boş listeye düşer, yalnız hata bandı çıkar (`index.tsx:444-455`); kullanıcı yeni çizim yapıp "Kaydet" derse `map_zones_save` bozuk dosyayı doğrudan ezer. Ayrıca `version` denetlenmediği için ileride şema değişirse eski/yeni sürüm sessizce `1`'e döner (`map_zones.rs:312-331`).
8. **Silmede geniş biçim etkisi:** Parti silme tüm dosyada üçlü boş satırları sadeleştirir (`map_zones.rs:1165-1168`); ilgisiz kullanıcı biçimlendirmesi değişir. Veri kaybı değil ama gereksiz fark/diff gürültüsü ve beklenmeyen değişikliktir.
9. **Kısmi dışa aktarım:** `export_map_zones_uw_inner` önce JSON'u, sonra `.uw`'yu yazar (`:470-473`); `.uw` yazımı başarısız olursa iki kaynak farklı sürümde kalır.
10. **Ölçek/performans değil ama yanlış güven:** UI'da "Kaydet (N)" yalnız parti+bölge sayısını gösterir; araziye dokunulmadığına dair uyarı, "bu harita Native'den ödünç" göstergesi veya `map.txt` özeti yoktur.

### 6.3 `map.txt` yazıcısı için zorunlu güvenlik sözleşmesi (uygulanacak tasarım)

1. **Kayıpsız model + sıkı ayrıştırıcı:** `MapVertex { x, y, z, raw? }`, `MapFace { terrain_raw, second_raw, nverts_raw, indices, raw? }`; sayılar özgün metin/lexeme korunarak okunur, değişmeyen satırlar birebir geri yazılır. İkinci alan, WSE2 üst baytları (`terrain + 256*variant` — ham tam sayı), çokgen `nverts` (destekleniyorsa) korunur; satır sonları (CRLF/LF), BOM, sondaki boş satır korunur. Ayrıştırma hatası `0.0`/atla değil **sert hata**dır; değişiklik yoksa `write(parse(x))` bayt-bayt `x`'e eşit olmalıdır.
2. **Hedef kuralı:** Varsayılan hedef yalnız çalışma klasörü kökündeki `map.txt`'dir (veya kullanıcının açıkça seçtiği "Farklı Kaydet" yolu). Canonicalize edilir; proje dışı, `Module_system 1.171`, salt okunur kurulum ve sembolik bağlantı dışarısı reddedilir (`resolve_safe_rel` benzeri). Kaynak `find_map_txt` proje dışından geldiyse üstte "Native'den ödünç — düzenlemek için Projeme Kopyala" bandı çıkar; yazma yapılmaz. `build/map.txt` derleme çıktısıysa `build/` içine değil proje köküne yazılır veya açık uyarı verilir; `find_map_txt` sırası yazma hedefiyle karıştırılmaz.
3. **TOCTOU + kilit:** Dosya açılışta okunurken SHA-256 ve boyut/mtime saklanır; kaydetme öncesi yeniden okunup karşılaştırılır, farklıysa yazma iptal + "yeniden yükle" önerilir. Panel başına tek yazma kilidi; arka plandaki derleme/kopyalama algılanırsa uyarı.
4. **Yedek:** Yazmadan önce mevcut dosya aynı klasöre `map.txt.OLD-YYYY.MM.DD-HH.MM.SS` (cartographer davranışı, K12 satır 19) veya dönen `.bak.1..N` olarak kopyalanır, `sync_all` ile doğrulanır ve bayt-bayt eşitliği kontrol edilir. Son N yedek saklanır; UI'da "Yedekler / Geri Yükle" listesi (boyut, tarih, köşe/yüz sayısı) ve tek tıkla atomik geri yükleme vardır. Bölge JSON'u ve `.uw` yazımları için de aynı yedek/geri yükleme mekanizması kullanılır.
5. **Atomik yazma:** Aynı klasörde geçici dosya (`create_new`, eşzamanlı özürsüz ad), `write_all`, `sync_all`, `rename` hedefin üzerine (`platform.rs:198-235` kalıbı); hata olursa geçici silinir, özgün dosya el değmeden kalır; hedef asla yerinde kısaltılmaz.
6. **Kaydetme öncesi doğrulama ve özet:** Aday metin yazılmadan önce sıkı ayrıştırıcıyla tekrar okunur; köşe/yüz sayıları başlıkla eşit, tüm indeksler `0 <= i < vertex_count`, tüm koordinatlar sonlu (NaN/Sonsuz yok), arazi kodları kitin kümesinden (`core_build_map_preset.rs:45-55`: 0–5, 7–13) veya bilinen WSE2 varyantından, yüz başına `nverts >= 3`. Anlamsal karşılaştırma (eski/yeni model) + özet diyalog: "X köşe, Y yüz değişecek; 3 köşe yükseltildi, 120 yüz boyandı; en düşük/en yüksek z; arazi dağılımı". Uyarılar: aynı kenara 3'ten fazla yüz (K3/K7: oyunda çökme), orman karosu >4990 (K6), sıfır alanlı üçgen, kapsam dışı indeks. Sert hata kaydetmeyi engeller; uyarılar kullanıcı onayıyla geçer.
7. **İlişkili dosyalar:** Harita sınırları değiştiyse `module.ini` (`map_min_x/map_max_x/map_min_y/map_max_y` — K1/tutorial 380147) farkı gösterilir; yazma ayrı ve açık onaylıdır (asla sessiz değil). `main.uw` otomatik import değişikliği panel açılışından çıkarılıp açık "Importları Eşitle" eylemine bağlanır veya geri alınabilir kayıtlı olur; import hataları sessizce yutulmaz.
8. **Test ve kanıt:** Sentetik iki üçgenli `map.txt` + garip durumlar (CRLF, BOM, bilimsel gösterim, ikinci alan ≠ 0, WSE2 varyantı, 4 köşeli çokgen satırı, bozuk satır, eksik yüz, indeks taşması) için birim/round-trip golden testleri; kesinti benzetiminde (rename öncesi hata) özgün dosyanın bayt-bayt aynı kaldığı; izin hatasında geçici dosyanın silindiği; yedek içeriğinin eşit olduğu; TOCTOU iptali. Motor davranışı (oyunda açılış, kenar >2 yüz, WSE2 varyant görünümü) `docs/CHECKUP.md` oyun deneyiyle ayrıca kanıtlanır (AGENTS.md kural 5).

---

## 7. Tam kapsam tasarım önerisi

İlke: Studio Map Editor 2.0, TME + cartographer + Bloodpass'ın bütün harita yeteneklerini tek pencerede, **kayıpsız `map.txt` yazıcısı** ve **geri alınabilir** işlemlerle sunar; harita verisi motor verisi olarak kalır, derleyiciye mekanik kelimesi eklenmez; bölge/parti/ikon/menü/sahne çıktıları bugünkü gibi saf UW dosyalarıdır. 3B ve 2B aynı belgeyi düzenler.

### 7.1 Yerleşim krokisi (ASCII)

```text
+------------------------------------------------------------------------------------------------------+
| [Kalradya > map.txt]  [Ara: sehir, parti, bolge...]   48 Native · 12 proje · 3 bolge   [2B | 3B]      |
|                              [Ice Al v] [Disa Ver v] [UW Uret] [Kaydet (3) Ctrl+S] [Geri Al] [Yinele] |
+--------+-----------------------------------------------------------------------------+---------------+
| ARAÇ   |  Gorunum seridi: [Tel kafes W] [Karisim F4] [Su kilidi F3] [Agaclar F12]    | KATMANLAR|OZELLIK|
| cubugu |  [Sinirlar B] [Golgeleme P] [Gunes] [Kamerayi Sifirla]                     |---------------+-------+
|  V Sec |  +-------------------------------------------------------------------------+ | v Arazi       |
|  H Yuk |  |                                                                         | |   Yükseklik    |
|  T Doku|  |                     3B / 2B ANA SAHNE                                   | |   Doku + Varyant|
|  F Dold|  |        Orbit / pan / zoom · surukleyerek firca · secim                 | |   [x] Statik su|
|  S Yum |  |                                        +---------------------+        | | v Su / Deniz  |
|  N Yer |  |                                        | MINI HARITA [Space] |        | | v Bolge/Rotalar|
|  P Pol |  |                                        |  dokulu / dokusuz   |        | | v Proje Yerlesim|
|  C Dair|  |                                        |  kucuk/buyuk/tam    |        | | v Kalradya (Native)|
|  R Rota|  |                                        +---------------------+        | |   [x] Sehirler |
|        |  |                                                                         | |   [x] Kaleler |
| [snap] |  +-------------------------------------------------------------------------+ |   [x] Koyler  |
| [yedek]|                                                                             | v Izgara/Sinir |
+--------+-----------------------------------------------------------------------------+---------------+
| FIRÇA: Boyut [-------o-----] 45   Hassasiyet [---o--------] 0.35   Mod: [Yukselt/Incel ▼]  Kap: [Yok ▼] |
| X 12.40  Y -45.60  Z 3.82  |  Yuzey: Cayir (3) · Varyant 0  |  Hedef: proje/map.txt · 20.791 kose · 41.387 ucgen |
+------------------------------------------------------------------------------------------------------+
```

- Üst çubuk: proje dosyası + "Native'den ödünç" / "değişti ●" rozeti, arama, 2B/3B, İçe/Dışa Al, UW Üret, Kaydet, Geri Al/Yinele.
- Sol dikey araç çubuğu (40–44 px): V/H/T/F/S/N/P/C/R + "Yedekler" ve "Snap/Ayarlar".
- Orta sahne: 3B (OrbitControls + fırça imleci) veya 2B (dokulu/hillshade raster + düzenlenebilir yükseklik gölgesi); sağ üstte katlanabilir mini harita.
- Sağ panel: "Katmanlar" (göz anahtarları, sürükleyerek sıralama değil en azından aç/kapat) ve "Özellikler" (seçili yerleşim/bölge/araç seçenekleri).
- Alt durum çubuğu: fırça boyut/hassasiyet/güç, seviye tavanı, canlı X/Y/Z, yüzey türü + varyant, hedef dosya ve köşe/yüz sayacı.

### 7.2 Modlar ve araç çubuğu

| Mod | Kısayol | Sol tık | Shift+Sol / sağ | Seçenekler |
|---|---|---|---|---|
| Seç | `V` | Yerleşim/bölge seç; proje partisini sürükle (3B/2B); boş alanda kaydır | Shift+tık: çoklu seçim; Alt+sürükle: kamera kaydır | Seçili partide `[` / `]` 15° döndür + tutamaç; `G` imlece taşı; `Enter` ad; `+/-` ikon; `Z` konum kopyala; `TAB` bırak; Native için "Ez ve taşı" (`override`) |
| Yükseklik | `H` | Fırçayla yükselt (yumuşak düşüş) | Shift+Sol ile alçalt | Alt mod: standart / dikey sürükle / yatay kaydır (TME K3); seviye tavanı (üst/alt/sabit/yok); statik su açıkken suya dokunma; fırça boyut/hassasiyet/güç |
| Doku Boya | `T` | Seçili arazi türünü fırçayla boya | Shift+Sol ile sil/önceki tür? veya seçili türü uygula | 1–9 hızlı tür + açılır listeden 14 tür; WSE2 varyant seçici (0–127); orman sayacı ve >4990 uyarısı; fırça boyut |
| Doku Doldur | `F` | Bitişik aynı türü seçili türle doldur | — | Recursion/alan sınırı ayarı; önizleme |
| Yumuşat | `S` | Civardaki yükseklikleri ortalamaya çek | Shift+Sol ters etki | Fırça boyut/hassasiyet; kıyı yumuşatma düğmesi (Ctrl-S) |
| Vertex (ileri) | `B` | Köşe seç/taşı (eksen 1–3) | Shift çoklu seçim; Ctrl+sürükle kaynak | F8 göreli/mutlak ölçek; Ctrl-V yakın köşeleri kaynak; TAB bırak |
| Face (ileri) | `E` | Yüz seç/taşı; çift tık aynı dokudan bitişikleri seç | Shift çoklu; Ctrl+sürükle klonla; Delete sil | Yüz ölçekle, inceletme (Ctrl-T) |
| Yerleşim | `N` | Yeni yerleşim noktası seç, kart aç | — | Ad, UW kimliği, `like` şablonu veya sıfırdan; Esc iptal |
| Poligon / Daire / Rota | `P` / `C` / `R` | Sırayla köşe / merkez+yarıçap / durak ekle; çift tık veya Enter bitir | Alt+sürükle kaydır; Backspace son noktayı sil | Mevcut Studio davranışı korunur; `[`/`]` döndürme Rota kısayolunu ezmez |

> Not: Studio'da `R` zaten Rota aracıdır. Cartographer'ın `R` ile döndürme alışkanlığı seçili partide `[` / `]` + döndürme tutamağı + Özellikler'de `direction` sayısal alanıyla karşılanır; böylece mevcut kullanıcı alışkanlığı bozulmaz.

### 7.3 Kısayol önerisi (TME/cartographer alışkanlıklarıyla uyumlu)

| Kısayol | İş | Dayanak |
|---|---|---|
| `V`, `H`, `T`, `F`, `S`, `N`, `P`, `C`, `R` | Araçlar (Seç, Yükseklik, Doku, Doldur, Yumuşat, Yerleşim, Poligon, Daire, Rota) | Mevcut Studio V/N/P/C/R (`index.tsx:697-751`) + yeni H/T/F/S/B/E |
| `1–9` (Doku modunda) | Arazi türü seç (tam liste 14 tür açılır listede) | TME K3/K5 |
| `+` / `-` | Fırça boyutu; Seç modunda seçili yerleşimin ikonu | TME K5 |
| `Shift` + `+`/`-` | Fırça hassasiyeti | TME K5 |
| `Ctrl+Z` / `Ctrl+Shift+Z` | Geri al / yinele (tüm harita işlemleri) | TME K5/K6 |
| `Ctrl+S` / `F5` | Kaydet (parti/bölge/arazi) / yalnız `map.txt` kaydet | cartographer F5 [K10] |
| `F6` | `map.txt` yeniden yükle | cartographer [K10] |
| `F7` / `F8` | OBJ içe al / dışa ver | cartographer K10, TME K7 |
| `F9` / `F10` | Parti/bölge değişikliklerini kaydet / yeniden yükle | cartographer K10 |
| `W`, `B`, `F4`, `F12`, `P`, `F3`, `T` | Tel kafes, sınırlar, karışım, ağaçlar, gölgeleme, statik su, kasaba/spawn gizle | TME K2/K5 |
| `Space` | Mini haritayı büyüt/küçült (küçük → büyük → tam ekran → kapalı) | TME K7 0.7.5 |
| `Z` (basılı) | İmlecin dünya konumunu göster; bırakınca panoya kopyala | TME K5; heightmap dışa aktarma araç çubuğu/Dışa Ver menüsünde kalır (`X` eski TME tuşu; bizde çakışma olmasın diye ayrı kısayol verilmez) |
| `Enter` / `Esc` / `Backspace` / `TAB` | Onayla/bitir / iptal / son noktayı geri sil / seçimi bırak | TME K3 + mevcut Studio |
| `[` / `]` | Seçili partiyi 15° döndür (Shift ile 1°) | Yeni; R çakışması nedeniyle (cartographer `R` K10) |
| `G` | Seçili partiyi imlecin dünyadaki yerine taşı (zemine oturt) | cartographer K10 |
| `Ctrl+S` ile diyalog | Kaydet öncesi özet + değişen dosyalar + yedek bilgisi | §6.3 |

### 7.4 Katmanlar

1. **Arazi — Yükseklik** (düzenlenebilir; fırça önizleme katmanı).
2. **Arazi — Doku** (14 tür; WSE2 varyantı isteğe bağlı ek katman; boyama maskeleri).
3. **Su / Statik Su** (su yüzeyi; statik su kilidi görünür rozet; su seviyesi/sınır yardımcısı).
4. **Bölgeler ve Rotalar** (mevcut poligon/daire/rota; tek tek göz + kilit; analitiği).
5. **Proje Mekânları** (mevcut; ad, tür, ikon, yön; kaydedilmemiş ●).
6. **Kalradya (Native)** (Şehirler / Kaleler / Köyler / Sistem Noktaları ayrı göz; "Projede Ez" aksiyonu).
7. **Izgara ve Sınırlar** (koordinat ızgarası; kamera sınırı düzlemleri; `BorderSize`).
8. **İçe Aktarılan Referanslar** (heightmap/OBJ önizleme, opaklık).

### 7.5 Teknik mimari (Rust + mevcut Three.js/Canvas)

- **Ortak model (`uw_map` veya Studio `map_doc`):** Kayıpsız `MapDocument` (§6.3 madde 1), sıkı ayrıştırıcı, yazıcı, anlamsal fark, doğrulayıcı; 2B/3B aynı belgeyi kullanır. Okuma/yazma komutları `map_doc_open/save/reload`, `map_doc_apply_edits`, `map_doc_undo/redo`, `map_doc_backups/restore`; komutlar `spawn_blocking` + yazma kilidi.
- **Düzenleme çekirdeği:** Fırça etkisi için uzamsal indeks (ızgara/BVH); yükseklik fırçası köşe z'lerine düşüş çekirdeğiyle (standart/dikey/yatay/smooth), seviye tavanı ve statik su maskesiyle; doku boyama ışın-üçgen kesişimi + barycentric ile yüz türü/varyant ataması; doldur BFS; inceletme/vertex/face komutları; her işlem `EditDelta` üretip undo yığınına iter (bellek sınırlı; büyük işlemlerde disk spill).
- **Görselleştirme:** Three.js `BufferGeometry` + normaller + 14 arazi dokusu için splat/karışım shader'ı (doku yoksa §7.2'deki sabit palet), `wireframe`, ışık yönü; BRF `map_icon` meshleri veya önbellek sprite'ları ile gerçek ikonlar; 3B raycast ile fırça ve sürükleme; 2B canvas'ta doku/yükseklik raster'ı, mini harita offscreen canvas (dokulu/dokusuz, 4 boy); kare bütçesi için yalnız kirli tampon güncelleme (Native ~20,8k köşe/41,4k yüz, `docs/bilgi/harita.md:4` — yönetilebilir boyut).
- **Partiler/rotasyon:** `kit-meta/records/parties.toml:135-138` `direction` alanını yerleşim modeline ekle; 2B/3B döndürme tutamağı, `[`/`]`, `R`-benzeri akış; `new`/`override` yazımına `direction` ekle; kaydetme `tableSaveRecordFields` alanı üzerinden (Atlas doğrulaması + TOCTOU) veya upsert'in aynı doğrulamayı yapması; 3B'de zemine oturtarak sürükleme (cartographer `G` + arazi yüksekliğinden z).
- **İçe/dışa aktarma:** Heightmap BMP (koyu=alçak, 0=siyah, 38.25=beyaz; K7/K6) içe/dışa; `-c.bmp` renk haritası palet eşlemesi; OBJ/MTL dışa (grup/materyal `plain_2` gibi tür+varyant adları) ve içe (materyalden tür çıkarımı, sonek temizliği, dokuların korunması); Blender akışı için 1:1 ölçek, üçgenleme, kaynak sırası korunur (cartographer wiki K10). Yeni boş şablon: `MapWidth/MapHeight/MapDensity/BorderSize` (K6) ile sentetik ızgara üretimi.
- **UW sınırı:** Harita yazıcı motor verisi üretir; bölge/parti/ikon/menü/sahne çıktıları bugünkü gibi saf UW kalır; `uw_core::parse`/kayıt katmanı doğrulaması korunur; yeni derleyici kelimesi eklenmez.

---

## 8. Eksik listesi (öncelikli)

### P0 — Harita editörü denebilmesi ve güvenli kayıt için zorunlu

1. **P0.1 Kayıpsız `map.txt` oku/yaz + güvenli kaydetme altyapısı.** Sıkı model, ham ikinci alan/WSE2 baytları/çokgen `nverts`/satır sonu koruma, hedef kuralı (proje kökü, Native ödünç bandı, `source_path` gösterimi), SHA-256 TOCTOU, `.OLD-<zaman>` yedeği + UI geri yükleme, atomik temp+fsync+rename, kaydet öncesi doğrulama/özet, sentetik golden + kesinti/TOCTOU testleri (`map_terrain.rs:224,455,163-165,219-241`; `core_build_map_preset.rs:3-5,258-293`). **Neden:** Bugün hiç yazıcı yok; naif yazıcı 1,6 MB'lık haritayı sessizce bozar. En ağır hata veri kaybıdır (AGENTS.md kural 1).
2. **P0.2 Arazi yüksekliği düzenleme (3B + 2B):** Yükseklik fırçası boyut/hassasiyet/güç, yükselt/alçalt (Shift), standart/dikey/yatay modlar, yumuşatma, seviye tavanları (üst/alt/sabit/yok), statik su açıkken suya dokunmama, geri al/yinele (`MapTerrain3D.tsx:352-355` yalnız görüntü; `map_terrain.rs` salt okuma; TME K3/K7). **Neden:** Ölçünün iki açık maddesi (fırça + yükselt/alçalt) ve TME'nin ana modu hiç yok.
3. **P0.3 Doku boyama + doldurma + 14 tür + WSE2 varyantı + statik su + karışım görünümü:** Boyama fırçası, bitişik doldurma, orman sayacı/uyarısı (>4990, K6), static water kilidi, `F4` blending/gerçek doku veya oyuna yakın karışım; okuyucunun `& 0x0F` maskesini kaldırıp varyantı koruma (`map_terrain.rs:93-131,224,455`; TME K3/K5/K7; cartographer K10). **Neden:** Ölçünün doku boyama/karışım/statik su maddeleri yok; bugünkü sabit biyo renkleri oyun görünümünü göstermiyor.
4. **P0.4 Parti döndürme + 3B'de taşıma + gerçek ikon görünümü:** `direction` alanını oku/yaz/göster (`kit-meta/records/parties.toml:135-138`), seçili partide `[`/`]` + tutamaç, 3B sürükleme, `map_icon` BRF mesh/sprite gerçek görünümü, `new`/`override` upsert'ine `direction` (`index.tsx:1393-1415`; `MapTerrain3D.tsx:378-435`; TME K7 0.8.5; cartographer K10). **Neden:** Ölçüde açıkça "parti seç/taşı/döndür, ikon değiştir" var; ikon değişimi şu anda haritada görünmüyor, döndürme tamamen yok.
5. **P0.5 Mini harita + tam tel kafes/katman deneyimi:** Mini harita (dokulu/dokusuz, küçük/büyük/tam ekran/kapalı, `Space` + +/- köşe; K7 0.7.5); 3B tel kafes zaten var, 2B tel kafes/vertex ağı görünümü ve katman gözleri; `source_path`/dosya durumu göstergesi (`MapTerrain3D.tsx:548-556`; `index.tsx:753-784`). **Neden:** Ölçüde mini harita açık madde; kullanıcı büyük haritada kayboluyor ve hangi dosyayı gördüğünü bilmiyor.
6. **P0.6 Tüm harita yazımlarında güvenlik ve geri alma:** `map_zones.json`/`.uw`/parti/ikon/sahne/menü yazımlarına yedek + geri yükleme + TOCTOU; bozuk JSON'u ezmeden önce kurtarma/uyarı; `version` denetimi; silmede global boş satır sadeleştirmesini kaldırma; `main.uw` otomatik değişikliğini açık eyleme alma ve `let _ =` hatalarını gösterme; tüm işlemlere undo (`map_zones.rs:312-335,476,1091-1093,1165-1168,1638-1640`; `index.tsx:419-427,444-455`; `table_records.rs:1390-1401` sadece bir yolda TOCTOU). **Neden:** Bugün bölge/parti/ikon dosyalarında geri dönüşsüz ezilme ve sessiz `main.uw` değişikliği var; maksimum kapsam güvenli veri olmadan kabul edilemez.

### P1 — TME/cartographer ustalık seviyesi ve iş akışı tamamlanması

1. **P1.1 Vertex / Face Edit / ileri onarım araçları:** Vertex eksen taşıma, çoklu seçim, weld (`Ctrl-V`/Ctrl+sürükle), ölçekleme (`F8`), Face seçim/doldur-seç/klonla/sil/ölçekle/incelet (`Ctrl-T`), kıyı yumuşatma (`Ctrl-S`), otomatik kara/su (`Ctrl-F`), otomatik dokulama; kenar >2 yüz uyarısı (K3, K4, K7; `docs/bilgi/harita.md`). **Neden:** TME'nin 7 modundan 4'ü (Vertex, Face Edit, Fill, Smooth/otomatik araçlar) P0 sonrası hâlâ yok; elle onarım olmadan büyük haritalar zor.
2. **P1.2 Heightmap BMP + `-c.bmp` renk haritası içe/dışa + yeni boş şablon:** 0=siyah…38.25=beyaz ölçek, `MapWidth/Height/Density/BorderSize`, palet eşlemesi (K6, K7 0.7.1–0.7.3b, K8). **Neden:** GIMP/topografik harita akışı TME'nin en yaygın giriş yoludur; Studio'da yeni harita başlatma bile yok.
3. **P1.3 OBJ/MTL içe/dışa + WSE2 varyant materyalleri + Blender akışı:** `v/g/usemtl/f`, tür+varyant materyal adları, OBJ içe alırken dokuları koruma, 1:1 ölçek/üçgenleme, `Tab` faceted/smooth (K7 0.7.2/0.8.0/0.8.3; K10, K12). **Neden:** cartographer'ın en güçlü yanı Blender'la gidiş-dönüş; `terrain + 256*variant` şu an okunurken siliniyor (`map_terrain.rs:224,455`).
4. **P1.4 Oyun görünümü ve ışık:** Gerçek 14 arazi dokusu + oyundaki gibi karışım/geçiş (F4), ağaç gösterimi (F12), ayarlanabilir güneş/ışık (Alt+sağ), gölgeleme (P), BRF ikon ışığı; doku yoksa sabit palet yedeği (K4, K5, K7; Bloodpass 3 render modu K11). **Neden:** P0'daki karışım/basit doku yeterli değilse TME "blending like seen in game" ve "Adjustable lighting" seviyesine ulaşmak için.
5. **P1.5 Sınır/`module.ini` eşleme ve `build/map.txt` bilinci:** Kamera sınırı düzlemlerini sürükleme, `map_min_x/max_x/min_y/max_y` farkını önizleyip açık onayla yazma (K1 SSS/tutorial 380147); `find_map_txt` sırasını yazma hedefinden ayırma (`map_terrain.rs:17-82`). **Neden:** TME sınırları `module.ini`'ye yazar; bizde bu ayar olmadan yeni harita oyunda doğru alanı göstermez.
6. **P1.6 Kısayol özelleştirme + mod yardımı:** Kullanıcı tuş atama (`Ctrl+harf` TME gibi), araç ipuçları, "bu modda ne yapar" yardımı (K1, K7 0.7.3). **Neden:** Maksimum kapsam ergonomi; sabit kısayollar (`index.tsx:697-751`) yeterli değil.

### P2 — TME ötesi / büyük yatırım

1. **P2.1 Prosedürel dünya üretimi ile birleşme:** Gürültü/erozyon heightmap'i, nehir/orman/biyom ve yerleşim önerisi üretip `MapDocument`'e düzenlenebilir ön ayar olarak yazma (Worldgen arka uçları; `docs/acikkaynakarastirma/notlar/03-map.md` mapgen2/4, symbios-ground, Azgaar/Filroden). **Neden:** TME'de yok; UW'yi TME'nin ötesine taşır, ancak P0/P1 temeli olmadan anlamsız.
2. **P2.2 Gelişmiş 3B sculpt / büyük harita performansı:** Fırça maskeleri, simetri, disk tabanlı undo spill, LOD/chunk'lı render, çok iş parçacıklı yeniden örgü (remesh) yardımcıları. **Neden:** Rekabetçi üst seviye deneyim; TME'nin ötesinde.
3. **P2.3 Eğitim/tur ve hazır örnek harita şablonları + topluluk paletleri:** Adım adım "ilk harita" rehberi, hata mesajı kılavuzu, örnek `map.txt` fixture'larıyla test. **Neden:** `docs/bilgi/harita.md` ve arşiv raporları TME/help belge yokluğunun en büyük kullanım engeli olduğunu gösteriyor; kod değil deneyim tamamlaması.

---

## 9. Hızlı kanıt özeti (dosya:satır)

- `map.txt` yalnız okuma: `studio/src-tauri/src/map_terrain.rs:138-363,368-535,553-567`; `crates/uw_cli/src/core_build_map_preset.rs:3-5,258-292,326-339`.
- `map.txt` kaynak sırası ve `sourcePath` kullanılmaması: `map_terrain.rs:17-82`; `dto.rs:398,481`; `api.ts:772,871`; panellerde yok.
- 2B/3B görünüm, sürükleme, bölgeler, yerleşim denetçisi: `studio/src/panels/map/index.tsx:46,568-612,652-751,843-1196,1292-1500,1503-1606,1633-1729,1782-1787,1825-2340`; `MapTerrain3D.tsx:78,119-207,229-283,352-476,533-569`; `MapLayersPanel.tsx:432-708,810-1050`; `PartyInspectorCard.tsx:417-597`.
- Bölge JSON/UW ve parti/ikon/sahne iskeletleri: `studio/src-tauri/src/map_zones.rs:91-107,187-250,312-336,340-440,445-484,512-607,970-1178,1298-1648`.
- Atomik yazma ve doğrulama: `studio/src-tauri/src/platform.rs:181-235`; `studio/src-tauri/src/table_records.rs:953-1004,1322-1403`; `studio/src-tauri/src/commands.rs:3041-3042`; `studio/src-tauri/src/map_zones.rs:325-335,445-484,970-1100,1104-1178,1298-1648`.
- Parti `direction` şema alanı: `kit-meta/records/parties.toml:135-138`; Studio harita kodunda okunmuyor/yazılmıyor.
